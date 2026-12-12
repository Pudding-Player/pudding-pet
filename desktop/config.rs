use crate::content;
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, fs, path::PathBuf, sync::OnceLock};

pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Config {
    pub scale: f64,
    pub topmost: bool,
    pub click_through: bool,
    pub snap: bool,
    pub follow: bool,
    pub shadow_opacity: f64,
    pub shadow_width: f64,
    pub shadow_blur: f64,
    pub idle_seconds: f64,
    pub left: Option<f64>,
    pub top: Option<f64>,
    pub plugins: BTreeMap<String, bool>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            scale: 100.,
            topmost: true,
            click_through: false,
            snap: true,
            follow: false,
            shadow_opacity: 0.22,
            shadow_width: 0.24,
            shadow_blur: 10.,
            idle_seconds: 35.,
            left: None,
            top: None,
            plugins: BTreeMap::new(),
        }
    }
}

impl Config {
    pub fn normalize(mut self) -> Self {
        for (value, min, max, fallback) in [
            (&mut self.scale, 60., 160., 100.),
            (&mut self.shadow_opacity, 0., 0.5, 0.22),
            (&mut self.shadow_width, 0.12, 0.5, 0.24),
            (&mut self.shadow_blur, 2., 24., 10.),
            (&mut self.idle_seconds, 15., 120., 35.),
        ] {
            *value = if value.is_finite() {
                value.clamp(min, max)
            } else {
                fallback
            };
        }
        self.left = self.left.filter(|n| n.is_finite());
        self.top = self.top.filter(|n| n.is_finite());
        self.plugins.retain(|id, _| valid_id(id));
        self
    }
}

pub const MOTIONS: [&str; 16] = [
    "PetIdle",
    "Greeting",
    "Curious",
    "Cheer",
    "Bow",
    "Doze",
    "Nod",
    "ShakeHead",
    "Think",
    "Listen",
    "Surprised",
    "Stretch",
    "Dragged",
    "Land",
    "SipTea",
    "ReadBook",
];
pub const EXPRESSIONS: [&str; 4] = ["smile", "sad", "angry", "surprised"];
#[derive(Deserialize)]
pub struct MotionDefinition {
    id: String,
    pub duration: f64,
    #[serde(rename = "loop")]
    pub looping: bool,
    #[serde(default, rename = "returnViaEndpoint")]
    pub return_via_endpoint: bool,
}

pub fn motion_definition(id: &str) -> Option<&'static MotionDefinition> {
    #[derive(Deserialize)]
    struct Metadata {
        motions: Vec<MotionDefinition>,
    }
    static METADATA: OnceLock<Metadata> = OnceLock::new();
    METADATA
        .get_or_init(|| {
            serde_json::from_str(content::METADATA).expect("invalid embedded motion metadata")
        })
        .motions
        .iter()
        .find(|motion| motion.id == id)
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Plugin {
    pub schema_version: u32,
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    pub rules: Vec<Rule>,
}
#[derive(Clone, Serialize, Deserialize)]
pub struct Rule {
    pub event: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub region: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub motion: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub motions: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub expression: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub seconds: Option<f64>,
}
fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id.as_bytes()[0].is_ascii_alphanumeric()
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'.' || b == b'-')
}
impl Plugin {
    pub fn validate(&self, imported: bool) -> Result<()> {
        if self.schema_version != 1
            || !valid_id(&self.id)
            || (imported && self.id.starts_with("pudding."))
            || self.name.trim().is_empty()
            || self.rules.len() > 64
        {
            return Err("插件标识、名称或规则无效。".into());
        }
        for rule in &self.rules {
            if !["click", "doubleClick", "idle", "dragStart", "dragEnd"]
                .contains(&rule.event.as_str())
                || rule
                    .region
                    .as_ref()
                    .is_some_and(|r| !["head", "body", "feet"].contains(&r.as_str()))
                || rule
                    .motion
                    .as_ref()
                    .is_some_and(|m| !MOTIONS.contains(&m.as_str()))
                || rule.motions.iter().any(|m| !MOTIONS.contains(&m.as_str()))
                || rule
                    .expression
                    .as_ref()
                    .is_some_and(|e| !EXPRESSIONS.contains(&e.as_str()))
                || rule
                    .seconds
                    .is_some_and(|seconds| !(0.5..=15.).contains(&seconds))
            {
                return Err("插件包含无效的事件、动作、表情或时长。".into());
            }
        }
        Ok(())
    }
}

pub struct Store {
    pub directory: PathBuf,
    pub current: Config,
    pub imported: Vec<Plugin>,
}
impl Store {
    pub fn open(directory: PathBuf) -> Result<Self> {
        fs::create_dir_all(&directory)?;
        let current = match fs::read(directory.join("config.json")) {
            Ok(bytes) => serde_json::from_slice::<Config>(&bytes)?.normalize(),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Config::default(),
            Err(e) => return Err(e.into()),
        };
        let mut imported = Vec::new();
        if let Ok(files) = fs::read_dir(directory.join("plugins")) {
            let mut paths = files
                .flatten()
                .map(|f| f.path())
                .filter(|p| p.extension().is_some_and(|e| e == "json"))
                .collect::<Vec<_>>();
            paths.sort();
            for path in paths.into_iter().take(64) {
                if fs::metadata(&path)?.len() > 262144 {
                    continue;
                }
                if let Ok(p) = serde_json::from_slice::<Plugin>(&fs::read(path)?) {
                    if p.validate(true).is_ok() {
                        imported.push(p);
                    }
                }
            }
        }
        Ok(Self {
            directory,
            current,
            imported,
        })
    }
    pub fn save(&mut self, config: Config) -> Result<()> {
        let config = config.normalize();
        fs::write(
            self.directory.join("config.json"),
            serde_json::to_vec_pretty(&config)?,
        )?;
        self.current = config;
        Ok(())
    }
    pub fn import(&mut self, plugin: Plugin) -> Result<()> {
        plugin.validate(true)?;
        let bytes = serde_json::to_vec_pretty(&plugin)?;
        if bytes.len() > 262144 {
            return Err("插件文件不能超过 256 KB。".into());
        }
        fs::create_dir_all(self.directory.join("plugins"))?;
        fs::write(
            self.directory
                .join("plugins")
                .join(format!("{}.json", plugin.id)),
            bytes,
        )?;
        self.current.plugins.insert(plugin.id.clone(), true);
        self.imported.retain(|p| p.id != plugin.id);
        self.imported.push(plugin);
        self.save(self.current.clone())
    }
    pub fn plugins(&self) -> Vec<Plugin> {
        let mut plugins = vec![
            serde_json::from_str(content::INTERACTIONS).unwrap(),
            serde_json::from_str(content::IDLE).unwrap(),
        ];
        plugins.extend(self.imported.clone());
        plugins
    }
}
