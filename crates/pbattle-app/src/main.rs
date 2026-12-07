//! Pbattle: çevrimdışı, yerel Linux bölge savaşı oyunu.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use glam::Vec2;
use pbattle_ai::Ai;
use pbattle_core::{Buildable, Game, GamePhase, Rules};
use pbattle_map::Map;
use pbattle_render::{Camera, Gfx};
use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::{Fullscreen, Window, WindowId, WindowLevel};

mod ui;

#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
enum Screen {
    Menu,
    Playing,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum MapPreset {
    Kucuk,
    Orta,
    Buyuk,
}

impl MapPreset {
    fn size(self) -> (u32, u32) {
        match self {
            Self::Kucuk => (512, 320),
            Self::Orta => (1024, 640),
            Self::Buyuk => (2048, 1280),
        }
    }
    fn label(self) -> &'static str {
        match self {
            Self::Kucuk => "Küçük · 512×320",
            Self::Orta => "Orta · 1024×640",
            Self::Buyuk => "Büyük · 2048×1280",
        }
    }
}

struct App {
    window: Arc<Window>,
    gfx: Gfx,
    egui_ctx: egui::Context,
    egui_state: egui_winit::State,
    egui_renderer: egui_wgpu::Renderer,
    screen: Screen,
    game: Option<Game>,
    ai: Ai,
    camera: Camera,
    paused: bool,
    speed: u32,
    build_mode: Option<Buildable>,
    attack_ratio: f64,
    cursor: Vec2,
    last_frame: Instant,
    acc: Duration,
    dirty_owners: bool,
    toast: Option<(String, Instant)>,
    scoreboard: bool,
    help: bool,
    minimap: Option<egui::TextureHandle>,
    minimap_age: Instant,
    menu_name: String,
    menu_seed: u64,
    menu_nations: u32,
    menu_bots: u32,
    menu_preset: MapPreset,
    menu_error: Option<String>,
    started_once: bool,
    save_exists: bool,
    frame: u64,
}

impl App {
    fn frame(&mut self, event_loop: &ActiveEventLoop) {
        let now = Instant::now();
        let dt = (now - self.last_frame).min(Duration::from_millis(100));
        self.last_frame = now;
        self.frame += 1;

        self.camera.viewport = Vec2::new(self.gfx.size.0 as f32, self.gfx.size.1 as f32);
        self.camera.clamp();

        self.step_sim(dt);
        if self.frame % 60 == 0 {
            log::info!("oran={} durum={}", self.attack_ratio, self.screen as u8);
        }

        let egui_frame = self.build_ui();
        let Some(frame) = self.render_scene() else {
            return;
        };
        self.render_ui(frame, egui_frame);

        if self.started_once {
            self.window.request_redraw();
        }
        let _ = event_loop;
    }

    fn step_sim(&mut self, dt: Duration) {
        let Some(game) = &self.game else { return };
        if self.paused || game.phase == GamePhase::Over || self.screen != Screen::Playing {
            return;
        }
        self.acc += dt.mul_f64(self.speed as f64);
        let step = Duration::from_millis(game.rules.ms_per_tick());
        let mut steps = 0;
        while self.acc >= step && steps < 8 {
            self.acc -= step;
            steps += 1;
            self.tick_once();
        }
        self.dirty_owners = true;
    }

    fn tick_once(&mut self) {
        let Some(game) = &mut self.game else { return };
        let report = game.tick();
        self.ai.think(game);
        if let Some(id) = report.winner {
            let name = game.player(id).map(|p| p.name.clone()).unwrap_or_default();
            self.toast = Some((format!("{name} kazandı"), Instant::now()));
            self.paused = true;
        }
        if let Some(id) = report.eliminated
            && let Some(p) = game.player(id)
        {
            self.toast = Some((format!("{} elendi", p.name), Instant::now()));
        }
    }

    fn build_ui(&mut self) -> egui::FullOutput {
        let raw = self.egui_state.take_egui_input(&self.window);
        let ctx = self.egui_ctx.clone();
        let c = ctx.clone();
        ctx.run_ui(raw, |root| {
            if self.screen == Screen::Menu {
                ui::menu(self, root, &c);
            } else {
                ui::game(self, root, &c);
            }
            if let Some((msg, at)) = &self.toast {
                if at.elapsed() > Duration::from_secs(3) {
                    self.toast = None;
                } else {
                    ui::toast(&c, msg);
                }
            }
        })
    }

    fn render_scene(&mut self) -> Option<pbattle_render::Frame> {
        let frame = match self.gfx.begin_frame() {
            Ok(f) => f,
            Err(_) => return None,
        };
        let mut cmds = Vec::new();
        if let Some(game) = &self.game {
            if self.dirty_owners {
                self.gfx.upload_owners(game.owner_list());
                self.dirty_owners = false;
            }
            let time = self.frame as f32 / 60.0;
            cmds.push(self.gfx.map_commands(&frame, &self.camera, time));
        } else {
            cmds.push(self.gfx.map_commands(&frame, &self.camera, 0.0));
        }
        for c in cmds {
            self.gfx.queue().submit(Some(c));
        }
        Some(frame)
    }

    fn render_ui(&mut self, frame: pbattle_render::Frame, mut out: egui::FullOutput) {
        self.egui_state
            .handle_platform_output(&self.window, out.platform_output);
        let ppp = self.window.scale_factor() as f32;
        let jobs = self.egui_ctx.tessellate(out.shapes, ppp);
        let screen = egui_wgpu::ScreenDescriptor {
            size_in_pixels: [self.gfx.size.0, self.gfx.size.1],
            pixels_per_point: ppp,
        };
        for (id, deltas) in &out.textures_delta.set {
            for delta in deltas {
                self.egui_renderer
                    .update_texture(self.gfx.device(), self.gfx.queue(), *id, delta);
            }
        }
        let mut enc = self.gfx.ui_encoder();
        let extra = self.egui_renderer.update_buffers(
            self.gfx.device(),
            self.gfx.queue(),
            &mut enc,
            &jobs,
            &screen,
        );
        {
            let mut pass = enc
                .begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("egui"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &frame.view,
                        resolve_target: None,
                        depth_slice: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Load,
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    depth_stencil_attachment: None,
                    timestamp_writes: None,
                    occlusion_query_set: None,
                    multiview_mask: None,
                })
                .forget_lifetime();
            self.egui_renderer.render(&mut pass, &jobs, &screen);
        }
        self.gfx
            .queue()
            .submit(extra.into_iter().chain(Some(enc.finish())));
        for id in &out.textures_delta.free {
            self.egui_renderer.free_texture(id);
        }
        out.textures_delta.clear();
        self.gfx.present(frame);
    }

    fn start_game(&mut self) {
        let rules = Rules::default();
        let seed = self.menu_seed;
        let game = pbattle_core::new_game(
            seed,
            self.menu_name.clone(),
            self.menu_nations,
            self.menu_bots,
            self.menu_preset.size(),
            rules,
        );
        self.camera = Camera::new(Vec2::new(game.map.width() as f32, game.map.height() as f32));
        self.camera.pixels_per_tile = 1.2;
        self.camera.clamp();
        let colors: Vec<u32> = game.players().iter().map(|p| p.color).collect();
        self.gfx.set_palette(&colors);
        self.gfx.set_map(&game.map);
        self.game = Some(game);
        self.screen = Screen::Playing;
        self.paused = false;
        self.speed = 1;
        self.started_once = true;
        self.acc = Duration::ZERO;
        self.dirty_owners = true;
        self.minimap = None;
        self.build_mode = None;
    }

    fn start_with_map(&mut self, map: Map) {
        let game = Game::new(
            map,
            self.menu_name.clone(),
            self.menu_nations,
            self.menu_bots,
            Rules::default(),
            self.menu_seed,
        );
        self.camera = Camera::new(Vec2::new(game.map.width() as f32, game.map.height() as f32));
        self.camera.pixels_per_tile = 0.6;
        self.camera.clamp();
        let colors: Vec<u32> = game.players().iter().map(|p| p.color).collect();
        self.gfx.set_palette(&colors);
        self.gfx.set_map(&game.map);
        self.game = Some(game);
        self.screen = Screen::Playing;
        self.paused = false;
        self.speed = 1;
        self.started_once = true;
        self.acc = Duration::ZERO;
        self.dirty_owners = true;
        self.minimap = None;
        self.build_mode = None;
    }

    fn save(&mut self) {
        let Some(game) = &self.game else { return };
        let path = save_path();
        let res = (|| -> anyhow::Result<()> {
            if let Some(dir) = path.parent() {
                std::fs::create_dir_all(dir)?;
            }
            let text = ron::ser::to_string(game)?;
            std::fs::write(&path, text)?;
            Ok(())
        })();
        match res {
            Ok(()) => {
                self.save_exists = true;
                self.toast = Some(("Oyun kaydedildi".into(), Instant::now()));
            }
            Err(e) => self.toast = Some((format!("Kayıt başarısız: {e}"), Instant::now())),
        }
    }

    fn load(&mut self) {
        let path = save_path();
        let Ok(text) = std::fs::read_to_string(&path) else {
            self.toast = Some(("Kayıt yok".into(), Instant::now()));
            return;
        };
        match ron::from_str::<Game>(&text) {
            Ok(game) => {
                self.camera =
                    Camera::new(Vec2::new(game.map.width() as f32, game.map.height() as f32));
                self.camera.pixels_per_tile = 2.0;
                self.camera.clamp();
                let colors: Vec<u32> = game.players().iter().map(|p| p.color).collect();
                self.gfx.set_palette(&colors);
                self.gfx.set_map(&game.map);
                self.game = Some(game);
                self.screen = Screen::Playing;
                self.paused = false;
                self.speed = 1;
                self.started_once = true;
                self.dirty_owners = true;
                self.minimap = None;
            }
            Err(e) => self.toast = Some((format!("Kayıt okunamadı: {e}"), Instant::now())),
        }
    }

    fn click_world(&mut self, tile: u32) {
        let Some(game) = &mut self.game else { return };
        if game.phase == GamePhase::Spawn {
            if let Ok(()) = game.spawn_human(tile) {
                if let Some(spawn) = game.human().spawn_tile {
                    self.camera.center =
                        Vec2::new(game.map.x(spawn) as f32, game.map.y(spawn) as f32);
                    self.camera.pixels_per_tile = 10.0;
                    self.camera.clamp();
                }
                let colors: Vec<u32> = game.players().iter().map(|p| p.color).collect();
                self.gfx.set_palette(&colors);
                self.dirty_owners = true;
            }
            return;
        }
        if matches!(game.phase, GamePhase::Over) {
            return;
        }
        if let Some(what) = self.build_mode.take() {
            match game.build_at(game.human, what, tile) {
                Ok(()) => {}
                Err(e) => self.toast = Some((format!("{e}"), Instant::now())),
            }
            return;
        }
        let owner = game.owner_at(tile);
        if owner != Some(game.human) {
            let ratio = self.attack_ratio / 100.0;
            match game.attack_with_ratio(game.human, owner, None, ratio) {
                Ok(()) => {}
                Err(e) => self.toast = Some((format!("{e}"), Instant::now())),
            }
        }
    }

    fn world_tile(&self) -> Option<u32> {
        let game = self.game.as_ref()?;
        let w = self.camera.screen_to_world(self.cursor);
        if w.x < 0.0 || w.y < 0.0 {
            return None;
        }
        let x = w.x as u32;
        let y = w.y as u32;
        if x >= game.map.width() || y >= game.map.height() {
            return None;
        }
        Some(game.map.idx(x, y))
    }

    fn update_minimap(&mut self, ctx: &egui::Context) {
        let Some(game) = &self.game else { return };
        if self.minimap_age.elapsed() < Duration::from_millis(700) {
            return;
        }
        self.minimap_age = Instant::now();
        let (data, w, h) = pbattle_render::minimap_rgba(game, 320);
        let img = egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &data);
        match &mut self.minimap {
            Some(tex) => tex.set(img, egui::TextureOptions::NEAREST),
            None => {
                self.minimap =
                    Some(ctx.load_texture("minimap", img, egui::TextureOptions::NEAREST));
            }
        }
    }
}

fn save_path() -> PathBuf {
    let base = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("pbattle").join("save.ron")
}

impl ApplicationHandler for App {
    fn resumed(&mut self, _event_loop: &ActiveEventLoop) {}

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        let response = self.egui_state.on_window_event(&self.window, &event);
        if response.repaint {
            self.window.request_redraw();
        }
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(size) => {
                self.gfx.resize(size.width, size.height);
                self.window.request_redraw();
            }
            WindowEvent::RedrawRequested => self.frame(event_loop),
            WindowEvent::CursorMoved { position, .. } => {
                self.cursor = Vec2::new(position.x as f32, position.y as f32);
            }
            WindowEvent::MouseWheel { delta, .. } => {
                if response.consumed {
                    return;
                }
                let y = match delta {
                    MouseScrollDelta::LineDelta(_, y) => y,
                    MouseScrollDelta::PixelDelta(p) => p.y as f32 / 50.0,
                };
                self.camera.zoom_at(1.15f32.powf(-y), self.cursor);
            }
            WindowEvent::MouseInput { state, button, .. } => {
                if response.consumed {
                    return;
                }
                match (button, state) {
                    (MouseButton::Left, ElementState::Pressed) => {
                        if let Some(tile) = self.world_tile() {
                            self.click_world(tile);
                        }
                    }
                    (MouseButton::Right, ElementState::Pressed) => {
                        self.build_mode = None;
                    }
                    _ => {}
                }
            }
            WindowEvent::KeyboardInput { event, .. } => {
                if event.state != ElementState::Pressed || response.consumed {
                    return;
                }
                let PhysicalKey::Code(code) = event.physical_key else {
                    return;
                };
                match code {
                    KeyCode::Space => self.paused = !self.paused,
                    KeyCode::Escape => {
                        if self.screen == Screen::Playing {
                            self.screen = Screen::Menu;
                            self.save_exists = save_path().exists();
                        } else {
                            event_loop.exit();
                        }
                    }
                    KeyCode::KeyC => self.build_mode = Some(Buildable::City),
                    KeyCode::KeyD => self.build_mode = Some(Buildable::DefensePost),
                    KeyCode::Tab => self.scoreboard = !self.scoreboard,
                    KeyCode::F1 => self.help = !self.help,
                    KeyCode::F11 => {
                        let full = self.window.fullscreen().is_some();
                        self.window
                            .set_fullscreen((!full).then(|| Fullscreen::Borderless(None)));
                    }
                    KeyCode::F5 => self.save(),
                    KeyCode::F9 => self.load(),
                    KeyCode::Digit1 => self.speed = 1,
                    KeyCode::Digit2 => self.speed = 2,
                    KeyCode::Digit3 => self.speed = 3,
                    _ => {}
                }
            }
            _ => {}
        }
    }
}

#[allow(deprecated)] // winit 0.30: ActiveEventLoop yalnızca olay döngüsü içinde var.
fn main() -> anyhow::Result<()> {
    env_logger::init();
    let event_loop = EventLoop::new()?;
    event_loop.set_control_flow(ControlFlow::Poll);

    let attrs = Window::default_attributes()
        .with_title("Pbattle")
        .with_inner_size(LogicalSize::new(1280, 720));
    let window = Arc::new(event_loop.create_window(attrs)?);
    if std::env::args().any(|a| a == "--auto") {
        window.set_fullscreen(Some(Fullscreen::Borderless(None)));
        window.set_window_level(WindowLevel::AlwaysOnTop);
    }

    let gfx = pollster::block_on(Gfx::new(window.clone()))?;
    let egui_ctx = egui::Context::default();
    let egui_state = egui_winit::State::new(
        egui_ctx.clone(),
        egui::ViewportId::ROOT,
        window.as_ref(),
        Some(window.scale_factor() as f32),
        None,
        None,
    );
    let egui_renderer = egui_wgpu::Renderer::new(
        gfx.device(),
        gfx.format(),
        egui_wgpu::RendererOptions::default(),
    );

    let map_size = Vec2::new(1024.0, 640.0);
    let mut app = App {
        window: window.clone(),
        gfx,
        egui_ctx,
        egui_state,
        egui_renderer,
        screen: Screen::Menu,
        game: None,
        ai: Ai::new(0x1234_5678),
        camera: Camera::new(map_size),
        paused: false,
        speed: 1,
        build_mode: None,
        attack_ratio: 20.0,
        cursor: Vec2::ZERO,
        last_frame: Instant::now(),
        acc: Duration::ZERO,
        dirty_owners: true,
        toast: None,
        scoreboard: false,
        help: false,
        minimap: None,
        minimap_age: Instant::now(),
        menu_name: "Padros".into(),
        menu_seed: 2026,
        menu_nations: 6,
        menu_bots: 2,
        menu_preset: MapPreset::Orta,
        menu_error: None,
        started_once: true,
        save_exists: save_path().exists(),
        frame: 0,
    };
    let args: Vec<String> = std::env::args().collect();
    let map_arg = args
        .iter()
        .position(|a| a == "--map")
        .and_then(|i| args.get(i + 1));
    if let Some(dir) = map_arg {
        let map = Map::openfront(std::path::Path::new(dir))?;
        app.menu_nations = 8;
        app.start_with_map(map);
    }
    if args.iter().any(|a| a == "--auto") {
        if map_arg.is_none() {
            app.start_game();
        }
        if let Some(game) = app.game.as_mut() {
            if game.phase == GamePhase::Spawn {
                let t = game.random_land_tile();
                let _ = game.spawn_human(t);
                if let Some(spawn) = game.human().spawn_tile {
                    app.camera.center =
                        Vec2::new(game.map.x(spawn) as f32, game.map.y(spawn) as f32);
                    let fit = (app.gfx.size.0.min(1600) as f32)
                        .min(app.gfx.size.1.min(1000) as f32)
                        / 400.0;
                    app.camera.pixels_per_tile = fit.clamp(0.6, 6.0);
                    app.camera.clamp();
                }
            }
        }
        app.dirty_owners = true;
    }
    let _ = &mut app;
    event_loop.run_app(&mut app)?;
    Ok(())
}
