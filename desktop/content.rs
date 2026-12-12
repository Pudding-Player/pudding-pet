pub const MODEL: &[u8] = include_bytes!("../assets/models/sandrone/avatar.p2lrt");
pub const AVATAR: &[u8] = include_bytes!("../assets/ui/avatar.png");
pub const MANIFEST: &str = include_str!("../assets/models/sandrone/pet.json");
pub const INTERACTIONS: &str = include_str!("../plugins/interactions.json");
pub const IDLE: &str = include_str!("../plugins/idle.json");
pub const METADATA: &str = include_str!("../assets/models/sandrone/metadata.json");

pub fn asset(path: &str) -> Option<(&'static [u8], &'static str)> {
    Some(match path {
        "/" | "/settings.html" => (
            include_bytes!("../web/settings.html"),
            "text/html; charset=utf-8",
        ),
        "/settings.css" => (include_bytes!("../web/settings.css"), "text/css"),
        "/viewer.css" => (include_bytes!("../web/viewer.css"), "text/css"),
        "/settings.js" => (include_bytes!("../web/settings.js"), "text/javascript"),
        "/menu.html" => (
            include_bytes!("../web/menu.html"),
            "text/html; charset=utf-8",
        ),
        "/menu.css" => (include_bytes!("../web/menu.css"), "text/css"),
        "/menu.js" => (include_bytes!("../web/menu.js"), "text/javascript"),
        "/config.js" => (include_bytes!("../web/config.js"), "text/javascript"),
        "/motion.js" => (include_bytes!("../web/motion.js"), "text/javascript"),
        "/interactions.js" => (include_bytes!("../web/interactions.js"), "text/javascript"),
        "/assets/avatar.png" => (AVATAR, "image/png"),
        "/assets/pet.json" => (MANIFEST.as_bytes(), "application/json"),
        "/assets/metadata.json" => (METADATA.as_bytes(), "application/json"),
        "/plugins/interactions.json" => (INTERACTIONS.as_bytes(), "application/json"),
        "/plugins/idle.json" => (IDLE.as_bytes(), "application/json"),
        _ => return None,
    })
}
