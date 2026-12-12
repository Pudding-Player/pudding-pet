#![windows_subsystem = "windows"]
mod config;
mod content;
mod native;
mod renderer;

use config::{Config, Result, Store};
use native::{PetWindow, Surface};
use renderer::Renderer;
use serde_json::{json, Value};
use std::{
    path::PathBuf,
    time::{Duration, Instant},
};
use tao::{
    dpi::{LogicalSize, PhysicalPosition},
    event::{Event, WindowEvent},
    event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy, EventLoopWindowTarget},
    platform::windows::{WindowBuilderExtWindows, WindowExtWindows},
    window::{Icon, Window, WindowBuilder},
};
use wry::{WebContext, WebView, WebViewBuilder, WebViewBuilderExtWindows, WebViewExtWindows};

#[derive(Debug)]
enum UserEvent {
    Frame,
    Press(i32, i32, bool),
    Move(i32, i32),
    Release { cancelled: bool },
    Menu,
    Recover,
    RestoreTray,
    Quit,
    Ipc(String),
    Diagnostic(u32),
}
struct Settings {
    view: WebView,
    window: Window,
    _context: WebContext,
}
struct Press {
    cursor: (i32, i32),
    location: (i32, i32),
    region: Option<String>,
    double: bool,
}
struct App {
    window: PetWindow,
    surface: Surface,
    renderer: Renderer,
    store: Store,
    settings: Option<Settings>,
    menu: Option<Settings>,
    menu_open: bool,
    clock: Instant,
    previous: Instant,
    frames: u64,
    pressed: Option<Press>,
    dragging: bool,
    drag_sample: Option<(i32, Instant)>,
    drag_roll: f32,
    drag_target_roll: f32,
    pending: Option<(Instant, Option<String>)>,
    last_input: f64,
    last_idle_motion: Option<String>,
    action_remaining: f64,
    closing: Option<Instant>,
    verify: Option<PathBuf>,
    proxy: EventLoopProxy<UserEvent>,
}
impl App {
    fn new(
        window: PetWindow,
        store: Store,
        verify: Option<PathBuf>,
        proxy: EventLoopProxy<UserEvent>,
    ) -> Result<Self> {
        let mut app = Self {
            window,
            surface: Surface::new(360, 540)?,
            renderer: Renderer::new()?,
            store,
            settings: None,
            menu: None,
            menu_open: false,
            clock: Instant::now(),
            previous: Instant::now(),
            frames: 0,
            pressed: None,
            dragging: false,
            drag_sample: None,
            drag_roll: 0.,
            drag_target_roll: 0.,
            pending: None,
            last_input: 0.,
            last_idle_motion: None,
            action_remaining: 0.,
            closing: None,
            verify,
            proxy,
        };
        app.place(true)?;
        app.renderer.behaviors(app.store.current.follow);
        Ok(app)
    }
    fn place(&mut self, initial: bool) -> Result<()> {
        let c = &self.store.current;
        let area = self.window.area();
        let old = self.window.rect();
        let factor = self.window.dpi() * c.scale / 100.;
        let (w, h) = (
            (360. * factor).round() as i32,
            (540. * factor).round() as i32,
        );
        let (x, y) = if initial {
            (
                c.left.map_or(area.right - w - 32, |x| x as i32),
                c.top.map_or(area.bottom - h, |y| y as i32),
            )
        } else {
            (
                old.left + (old.right - old.left - w) / 2,
                old.top
                    + ((old.bottom - old.top - h) as f64 * f64::from(self.renderer.ground_height()))
                        .round() as i32,
            )
        };
        self.window.place(
            x.clamp(area.left, (area.right - w).max(area.left)),
            y.clamp(area.top, (area.bottom - h).max(area.top)),
            w,
            h,
            c.topmost,
            c.click_through,
        );
        if self.surface.width != w as usize || self.surface.height != h as usize {
            self.surface = Surface::new(w as usize, h as usize)?;
        }
        Ok(())
    }
    fn save(&mut self, c: Config) -> Result<()> {
        self.store.current = c.normalize();
        self.place(false)?;
        self.persist()?;
        self.renderer.behaviors(self.store.current.follow);
        self.send(json!({"type":"config-changed","config":self.store.current,"plugins":self.store.imported}));
        Ok(())
    }
    fn persist(&mut self) -> Result<()> {
        let r = self.window.rect();
        let mut c = self.store.current.clone();
        c.left = Some(r.left as f64);
        c.top = Some(r.top as f64);
        self.store.save(c)
    }
    fn region(&self, x: i32, y: i32) -> Option<String> {
        let (x, y) = self.renderer.point(x as f32, y as f32);
        let (x, y) = (x / self.renderer.width, y / self.renderer.height);
        let manifest: Value = serde_json::from_str(content::MANIFEST).unwrap();
        manifest["regions"]
            .as_array()?
            .iter()
            .find(|r| {
                let a = &r["rect"];
                x >= a[0].as_f64().unwrap() as f32
                    && y >= a[1].as_f64().unwrap() as f32
                    && x <= a[2].as_f64().unwrap() as f32
                    && y <= a[3].as_f64().unwrap() as f32
            })
            .and_then(|r| r["id"].as_str().map(str::to_owned))
    }
    fn trigger(&mut self, event: &str, region: Option<&str>) {
        let now = self.clock.elapsed().as_secs_f64();
        if event != "idle" {
            self.last_input = now;
        }
        for p in self.store.plugins().iter().rev() {
            if self.store.current.plugins.get(&p.id) == Some(&false) {
                continue;
            }
            if let Some(rule) = p
                .rules
                .iter()
                .find(|r| r.event == event && (r.region.is_none() || r.region.as_deref() == region))
            {
                let mut options: Vec<_> = rule
                    .motions
                    .iter()
                    .filter(|motion| {
                        event != "idle"
                            || rule.motions.len() == 1
                            || self.last_idle_motion.as_ref() != Some(*motion)
                    })
                    .collect();
                if options.is_empty() {
                    options.extend(&rule.motions);
                }
                let motion = rule.motion.as_deref().or_else(|| {
                    (!options.is_empty()).then(|| {
                        options[(self.clock.elapsed().as_nanos() as usize) % options.len()].as_str()
                    })
                });
                if let Some(motion) = motion {
                    self.renderer.play(motion);
                    if event == "idle" {
                        self.last_idle_motion = Some(motion.to_owned());
                    }
                }
                self.renderer.expression(rule.expression.as_deref());
                let clip = motion.and_then(config::motion_definition);
                let requested = rule
                    .seconds
                    .or_else(|| clip.map(|clip| clip.duration))
                    .unwrap_or(3.2);
                let duration = clip
                    .filter(|clip| !clip.looping)
                    .map_or(requested, |clip| requested.min(clip.duration));
                self.action_remaining = duration;
                break;
            }
        }
    }
    fn frame(&mut self) -> Result<bool> {
        let time = Instant::now();
        let dt = (time - self.previous).as_secs_f32();
        self.previous = time;
        let now = self.clock.elapsed().as_secs_f64();
        if let Some((when, _)) = &self.pending {
            if time >= *when {
                let (_, region) = self.pending.take().unwrap();
                self.trigger("click", region.as_deref());
            }
        }
        if self.action_remaining == 0.
            && !self.dragging
            && now - self.last_input >= self.store.current.idle_seconds
        {
            self.last_input = now;
            self.trigger("idle", None);
        }
        if self.store.current.follow {
            let p = self.window.cursor();
            let r = self.window.rect();
            self.renderer
                .look((p.x - r.left) as f32, (p.y - r.top) as f32);
        }
        let drag_recent = self.dragging
            && self.drag_sample.is_some_and(|(_, when)| {
                time.saturating_duration_since(when) < Duration::from_millis(120)
            });
        let drag_target = if drag_recent {
            self.drag_target_roll
        } else {
            0.
        };
        self.drag_roll += (drag_target - self.drag_roll) * (1. - (-dt.clamp(0., 0.1) * 14.).exp());
        self.renderer.drag_sway(self.drag_roll);
        let advanced = self.renderer.render(
            &mut self.surface.pixels,
            self.surface.width,
            self.surface.height,
            dt,
            &self.store.current,
            self.dragging,
        );
        if self.action_remaining > 0. && !self.dragging {
            self.action_remaining -= f64::from(advanced);
            if self.action_remaining <= 0. {
                self.action_remaining = 0.;
                self.renderer.play("PetIdle");
                self.renderer.expression(None);
            }
        }
        native::hitmap(
            &self.surface.pixels,
            self.surface.width as i32,
            self.surface.height as i32,
            self.store.current.click_through,
        );
        let opacity = self
            .closing
            .map_or((now / 0.18).min(1.), |t| {
                1. - t.elapsed().as_secs_f64() / 0.19
            })
            .clamp(0., 1.);
        self.surface
            .present(self.window.hwnd, (opacity * 255.) as u8)?;
        self.frames += 1;
        if let Some(dir) = &self.verify {
            if self.frames == 50 {
                self.surface.save(&dir.join("native-pet.png"))?;
            }
            if self.frames % 60 == 0 {
                self.report()?;
            }
            if now > 120. {
                self.closing.get_or_insert(time);
            }
        }
        Ok(self
            .closing
            .is_some_and(|t| t.elapsed() >= Duration::from_millis(190)))
    }
    fn report(&self) -> Result<()> {
        if let Some(dir) = &self.verify {
            std::fs::write(
                dir.join("native-review.json"),
                serde_json::to_vec_pretty(&json!({
                    "processId":std::process::id(),"backend":"Rust / static P2L / Win32 per-pixel alpha",
                    "frames":self.frames,"renderFps":self.frames as f64/self.clock.elapsed().as_secs_f64(),
                    "meshes":self.renderer.mesh_count(),"motion":self.renderer.motion,"config":self.store.current,
                    "plugins":self.store.imported,"settingsOpen":self.settings.is_some(),"window":[self.window.rect().left,self.window.rect().top,self.surface.width as i32,self.surface.height as i32],
                    "menuOpen":self.menu_open,
                    "transparentPixels":self.surface.pixels.chunks_exact(4).filter(|p|p[3]==0).count(),
                }))?,
            )?;
        }
        Ok(())
    }
    fn recover(&mut self) -> Result<()> {
        let mut c = self.store.current.clone();
        c.click_through = false;
        self.save(c)
    }
    fn reset(&mut self) -> Result<()> {
        let a = self.window.area();
        self.window.place(
            a.right - self.surface.width as i32 - 32,
            a.bottom - self.surface.height as i32,
            self.surface.width as i32,
            self.surface.height as i32,
            self.store.current.topmost,
            self.store.current.click_through,
        );
        self.persist()
    }
    fn send(&self, value: Value) {
        if let Some(settings) = &self.settings {
            let _ = settings
                .view
                .evaluate_script(&format!("window.__petHostReceive?.({value})"));
        }
    }
    fn open_menu(&mut self, target: &EventLoopWindowTarget<UserEvent>) -> Result<()> {
        if self.menu.is_none() {
            let window = WindowBuilder::new()
                .with_title("Pudding Pet 菜单")
                .with_inner_size(LogicalSize::new(220., 228.))
                .with_decorations(false)
                .with_resizable(false)
                .with_always_on_top(true)
                .with_skip_taskbar(true)
                .with_visible(false)
                .with_owner_window(self.window.hwnd as isize)
                .build(target)?;
            native::popup_window(
                window.hwnd() as _,
                (220. * window.scale_factor()) as i32,
                (228. * window.scale_factor()) as i32,
            );
            let proxy = self.proxy.clone();
            let mut context = WebContext::new(Some(self.store.directory.join("browser")));
            let view = WebViewBuilder::new_with_web_context(&mut context)
                .with_initialization_script(
                    "document.addEventListener('contextmenu', event => event.preventDefault());",
                )
                .with_custom_protocol("pet".into(), |_, req| {
                    let item = content::asset(req.uri().path());
                    let (bytes, mime) = item.unwrap_or((b"Not Found", "text/plain"));
                    wry::http::Response::builder()
                        .status(if item.is_some() { 200 } else { 404 })
                        .header("Content-Type", mime)
                        .header("Cache-Control", "no-store")
                        .body(bytes.to_vec().into())
                        .unwrap()
                })
                .with_ipc_handler(move |req| {
                    let _ = proxy.send_event(UserEvent::Ipc(req.body().clone()));
                })
                .with_navigation_handler(|url| {
                    url.starts_with("http://pet.localhost/") || url.starts_with("pet://localhost/")
                })
                .with_new_window_req_handler(|_, _| wry::NewWindowResponse::Deny)
                .with_background_color((255, 252, 247, 255))
                .with_devtools(self.verify.is_some())
                .with_additional_browser_args(if self.verify.is_some() {
                    "--remote-debugging-port=9339 --disable-crash-reporter --no-first-run"
                } else {
                    "--disable-crash-reporter --no-first-run"
                })
                .with_url("pet://localhost/menu.html")
                .build(&window)?;
            unsafe {
                view.controller()
                    .CoreWebView2()?
                    .Settings()?
                    .SetAreDefaultContextMenusEnabled(false)?;
            }
            self.menu = Some(Settings {
                view,
                window,
                _context: context,
            });
        } else if let Some(menu) = &self.menu {
            menu.view.evaluate_script("window.__openPetMenu?.()")?;
        }
        let menu = self.menu.as_ref().unwrap();
        let p = self.window.cursor();
        let area = native::area_at(p.x, p.y);
        let size = menu.window.outer_size();
        menu.window.set_outer_position(PhysicalPosition::new(
            p.x.clamp(area.left, (area.right - size.width as i32).max(area.left)),
            p.y.clamp(area.top, (area.bottom - size.height as i32).max(area.top)),
        ));
        native::round_window(
            menu.window.hwnd() as _,
            size.width as i32,
            size.height as i32,
            (12. * menu.window.scale_factor()) as i32,
        );
        Ok(())
    }
    fn open_settings(
        &mut self,
        target: &EventLoopWindowTarget<UserEvent>,
        motions: bool,
    ) -> Result<()> {
        if let Some(s) = &self.settings {
            s.window.set_focus();
            if motions {
                s.view.evaluate_script("document.getElementById('motionSection')?.scrollIntoView({behavior:'smooth',block:'start'})")?;
            }
            return Ok(());
        }
        let image = image::load_from_memory(content::AVATAR)?.into_rgba8();
        let icon = Icon::from_rgba(image.to_vec(), image.width(), image.height())?;
        let window = WindowBuilder::new()
            .with_title("Pudding Pet 设置")
            .with_inner_size(LogicalSize::new(440., 700.))
            .with_min_inner_size(LogicalSize::new(400., 480.))
            .with_window_icon(Some(icon))
            .build(target)?;
        let proxy = self.proxy.clone();
        let mut context = WebContext::new(Some(self.store.directory.join("browser")));
        let builder = WebViewBuilder::new_with_web_context(&mut context)
            .with_initialization_script(
                "document.addEventListener('contextmenu', event => event.preventDefault());",
            )
            .with_custom_protocol("pet".into(), |_, req| {
                let item = content::asset(req.uri().path());
                let (bytes, mime) = item.unwrap_or((b"Not Found", "text/plain"));
                wry::http::Response::builder()
                    .status(if item.is_some() { 200 } else { 404 })
                    .header("Content-Type", mime)
                    .header("Cache-Control", "no-store")
                    .body(bytes.to_vec().into())
                    .unwrap()
            })
            .with_ipc_handler(move |req| {
                let _ = proxy.send_event(UserEvent::Ipc(req.body().clone()));
            })
            .with_navigation_handler(|url| {
                url.starts_with("http://pet.localhost/") || url.starts_with("pet://localhost/")
            })
            .with_new_window_req_handler(|_, _| wry::NewWindowResponse::Deny)
            .with_background_color((255, 252, 247, 255))
            .with_devtools(self.verify.is_some())
            .with_additional_browser_args(if self.verify.is_some() {
                "--remote-debugging-port=9339 --disable-crash-reporter --no-first-run"
            } else {
                "--disable-crash-reporter --no-first-run"
            })
            .with_url(if motions {
                "pet://localhost/settings.html#motions"
            } else {
                "pet://localhost/settings.html"
            });
        let view = builder.build(&window)?;
        unsafe {
            view.controller()
                .CoreWebView2()?
                .Settings()?
                .SetAreDefaultContextMenusEnabled(false)?;
        }
        self.settings = Some(Settings {
            view,
            window,
            _context: context,
        });
        Ok(())
    }
    fn ipc(&mut self, text: &str, target: &EventLoopWindowTarget<UserEvent>) -> Result<()> {
        let msg: Value = serde_json::from_str(text)?;
        let id = msg["id"].clone();
        if msg["type"] == "menu-ready" {
            if let Some(menu) = &self.menu {
                self.menu_open = true;
                menu.window.set_visible(true);
                menu.window.set_focus();
            }
            return Ok(());
        }
        if msg["type"] == "menu-action" {
            self.menu_open = false;
            if let Some(menu) = &self.menu {
                menu.window.set_visible(false);
            }
            match msg["action"].as_str() {
                Some("greet") => self.trigger("click", Some("body")),
                Some("settings") => self.open_settings(target, false)?,
                Some("actions") => self.open_settings(target, true)?,
                Some("recover") => self.recover()?,
                Some("reset") => self.reset()?,
                Some("quit") => {
                    self.closing.get_or_insert(Instant::now());
                }
                _ => (),
            }
            return Ok(());
        }
        let result = (|| -> Result<Value> {
            match msg["type"].as_str() {
                Some("get-config") => {
                    Ok(json!({"config":self.store.current,"plugins":self.store.imported}))
                }
                Some("play-motion") => {
                    let motion = msg["motion"].as_str().ok_or("缺少动作标识。")?;
                    if !config::MOTIONS.contains(&motion) {
                        return Err("不支持这个动作。".into());
                    }
                    let duration = config::motion_definition(motion)
                        .map(|clip| clip.duration)
                        .ok_or("动作资料不完整。")?;
                    self.renderer.play(motion);
                    self.renderer.expression(None);
                    self.last_input = self.clock.elapsed().as_secs_f64();
                    self.action_remaining = duration;
                    Ok(json!({"accepted":true,"motion":motion}))
                }
                Some("save-config") => {
                    self.save(serde_json::from_value(msg["config"].clone())?)?;
                    Ok(json!({"config":self.store.current}))
                }
                Some("import-plugin") => {
                    self.store
                        .import(serde_json::from_value(msg["plugin"].clone())?)?;
                    self.send(json!({"type":"config-changed","config":self.store.current,"plugins":self.store.imported}));
                    Ok(json!({"config":self.store.current,"plugins":self.store.imported}))
                }
                Some("close-pet") => {
                    self.closing.get_or_insert(Instant::now());
                    Ok(Value::Null)
                }
                _ => Err("不支持的设置操作。".into()),
            }
        })();
        match result {
            Ok(data) => self.send(json!({"type":"response","id":id,"ok":true,"data":data})),
            Err(e) => {
                self.send(json!({"type":"response","id":id,"ok":false,"error":e.to_string()}))
            }
        }
        self.report()?;
        Ok(())
    }
    fn handle(
        &mut self,
        event: UserEvent,
        target: &EventLoopWindowTarget<UserEvent>,
    ) -> Result<bool> {
        match event {
            UserEvent::Frame => return self.frame(),
            UserEvent::Press(x, y, double) => {
                let r = self.window.rect();
                if double {
                    self.pending = None;
                }
                self.pressed = Some(Press {
                    cursor: (r.left + x, r.top + y),
                    location: (r.left, r.top),
                    region: self.region(x, y),
                    double,
                });
                self.drag_sample = Some((r.left + x, Instant::now()));
                self.drag_target_roll = 0.;
            }
            UserEvent::Move(x, y) => {
                if let Some(p) = &self.pressed {
                    let r = self.window.rect();
                    let (dx, dy) = (r.left + x - p.cursor.0, r.top + y - p.cursor.1);
                    let region = p.region.clone();
                    let location = p.location;
                    if !self.dragging && dx.abs() + dy.abs() > 5 {
                        self.dragging = true;
                        self.pending = None;
                        self.trigger("dragStart", region.as_deref());
                    }
                    if self.dragging {
                        let time = Instant::now();
                        let pointer_x = r.left + x;
                        if let Some((previous_x, previous_time)) = self.drag_sample {
                            let dt = time
                                .saturating_duration_since(previous_time)
                                .as_secs_f32()
                                .max(0.008);
                            self.drag_target_roll =
                                (-(pointer_x - previous_x) as f32 / dt / 145.).clamp(-5., 5.);
                        }
                        self.drag_sample = Some((pointer_x, time));
                        self.window.place(
                            location.0 + dx,
                            location.1 + dy,
                            self.surface.width as i32,
                            self.surface.height as i32,
                            self.store.current.topmost,
                            self.store.current.click_through,
                        );
                    }
                }
            }
            UserEvent::Release { cancelled } => {
                self.drag_sample = None;
                if let Some(p) = self.pressed.take() {
                    if self.dragging {
                        self.dragging = false;
                        self.trigger("dragEnd", p.region.as_deref());
                        let a = self.window.area();
                        let r = self.window.rect();
                        let (w, h) = (self.surface.width as i32, self.surface.height as i32);
                        let (mut x, mut y) = (
                            r.left.clamp(a.left, (a.right - w).max(a.left)),
                            r.top.clamp(a.top, (a.bottom - h).max(a.top)),
                        );
                        if self.store.current.snap {
                            if (x - a.left).abs() < 20 {
                                x = a.left;
                            }
                            if (x + w - a.right).abs() < 20 {
                                x = a.right - w;
                            }
                            if (y + h - a.bottom).abs() < 20 {
                                y = a.bottom - h;
                            }
                        }
                        self.window.place(
                            x,
                            y,
                            w,
                            h,
                            self.store.current.topmost,
                            self.store.current.click_through,
                        );
                        self.persist()?;
                    } else if cancelled {
                        self.pending = None;
                    } else if p.double {
                        self.trigger("doubleClick", p.region.as_deref());
                    } else {
                        self.pending = Some((Instant::now() + native::double_click_delay(), p.region));
                    }
                }
            }
            UserEvent::Recover => self.recover()?,
            UserEvent::RestoreTray => self.window.restore_tray(),
            UserEvent::Menu => self.open_menu(target)?,
            UserEvent::Quit => {
                self.closing.get_or_insert(Instant::now());
            }
            UserEvent::Ipc(text) => {
                if let Err(e) = self.ipc(&text, target) {
                    eprintln!("{e}");
                }
            }
            UserEvent::Diagnostic(code) => {
                if let Some(dir) = &self.verify {
                    match code {
                        1 => self.open_settings(target, false)?,
                        2 => {
                            self.closing = Some(Instant::now());
                        }
                        3 => self.surface.save(&dir.join("native-pet.png"))?,
                        4 => self.report()?,
                        5 => self.open_menu(target)?,
                        10..=25 => self.renderer.play(config::MOTIONS[(code - 10) as usize]),
                        _ => (),
                    }
                }
            }
        }
        Ok(false)
    }
}
fn run() -> Result<()> {
    let args = std::env::args().collect::<Vec<_>>();
    let value = |name: &str| {
        args.windows(2)
            .find(|a| a[0] == name)
            .map(|a| PathBuf::from(&a[1]))
    };
    let directory = value("--data-dir").unwrap_or_else(|| {
        PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_else(|| ".".into()))
            .join("PuddingPet")
    });
    let directory = std::path::absolute(directory)?;
    let verify = value("--verify");
    if let Some(dir) = &verify {
        std::fs::create_dir_all(dir)?;
    }
    let event_loop = EventLoopBuilder::<UserEvent>::with_user_event().build();
    let proxy = event_loop.create_proxy();
    let Some(window) = PetWindow::new(proxy.clone(), &directory)? else {
        return Ok(());
    };
    let mut app = App::new(window, Store::open(directory)?, verify, proxy)?;
    event_loop.run(move |event, target, control| {
        *control = ControlFlow::Wait;
        let result = match event {
            Event::UserEvent(event) => app.handle(event, target),
            Event::WindowEvent {
                window_id,
                event: WindowEvent::CloseRequested,
                ..
            } if app
                .settings
                .as_ref()
                .is_some_and(|s| s.window.id() == window_id) =>
            {
                app.settings = None;
                Ok(false)
            }
            Event::WindowEvent {
                window_id,
                event: WindowEvent::Focused(false),
                ..
            } if app.menu_open
                && app
                    .menu
                    .as_ref()
                    .is_some_and(|s| s.window.id() == window_id) =>
            {
                if let Some(m) = &app.menu {
                    if !native::has_focus(m.window.hwnd() as _) {
                        let _ = m.view.evaluate_script("window.__closePetMenu?.()");
                    }
                }
                Ok(false)
            }
            Event::LoopDestroyed => {
                let _ = app.persist();
                let _ = app.report();
                Ok(false)
            }
            _ => Ok(false),
        };
        match result {
            Ok(true) => *control = ControlFlow::Exit,
            Err(e) => {
                if let Some(dir) = &app.verify {
                    let _ = std::fs::write(dir.join("error.txt"), e.to_string());
                } else {
                    native::error(&e.to_string());
                }
                *control = ControlFlow::ExitWithCode(1);
            }
            _ => (),
        }
    });
}
fn main() {
    if let Err(e) = run() {
        native::error(&e.to_string());
        std::process::exit(1);
    }
}
