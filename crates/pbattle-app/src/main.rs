//! Pbattle: çevrimdışı bölge savaşı. Slint pencereyi ve arayüzü yönetir;
//! harita aynı wgpu cihazında ekran dışı dokuya çizilip arayüzün altına konur.

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::{Duration, Instant};

use glam::Vec2;
use pbattle_core::{
    ActionError, Buildable, Difficulty, Game, GamePhase, PlayerId, Rules, Ship, SiteKind, UnitKind,
};
use pbattle_map::{Map, Terrain};
use pbattle_render::{Camera, MapRenderer};
use slint::wgpu_30::wgpu;
use slint::{Color, ComponentHandle, Image, ModelRc, SharedString, VecModel};

slint::include_modules!();

const MENU_PANEL: f32 = 400.0;
const MAP_SIZES: [(u32, u32); 3] = [(512, 320), (1024, 640), (2048, 1280)];

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tool {
    City,
    DefensePost,
    Port,
    Warship,
    Transport,
}

#[derive(Default)]
struct Pointer {
    pos: Vec2,
    down: Option<(i32, Vec2)>,
    dragged: bool,
}

struct Label {
    player: PlayerId,
    world: Vec2,
    tiles: u32,
}

struct State {
    game: Option<Game>,
    /// Menüde gösterilen, oyun başlayınca kullanılacak harita.
    preview: Option<Map>,
    /// `--map` ile verilen sabit harita.
    custom_map: bool,
    seed: u64,
    renderer: Option<MapRenderer>,
    map_dirty: bool,
    owners_dirty: bool,
    camera: Camera,
    pointer: Pointer,
    paused: bool,
    speed: u32,
    tool: Option<Tool>,
    selected_ship: Option<u32>,
    acc: Duration,
    last: Instant,
    toast: Option<(String, Instant)>,
    labels: Vec<Label>,
    labels_at: Instant,
    minimap_at: Instant,
    outcome_shown: bool,
    scale: f32,
    /// Arka plan müziği; ses aygıtı yoksa `None`.
    music: Option<pbattle_audio::Music>,
}

impl State {
    fn new() -> Self {
        Self {
            game: None,
            preview: None,
            custom_map: false,
            seed: 2026,
            renderer: None,
            map_dirty: true,
            owners_dirty: true,
            camera: Camera::new(Vec2::new(1024.0, 640.0), Vec2::new(1280.0, 720.0)),
            pointer: Pointer::default(),
            paused: false,
            speed: 1,
            tool: None,
            selected_ship: None,
            acc: Duration::ZERO,
            last: Instant::now(),
            toast: None,
            labels: Vec::new(),
            labels_at: Instant::now(),
            minimap_at: Instant::now(),
            outcome_shown: false,
            scale: 1.0,
            music: None,
        }
    }

    fn toast(&mut self, msg: impl Into<String>) {
        self.toast = Some((msg.into(), Instant::now()));
    }

    fn map(&self) -> Option<&Map> {
        self.game.as_ref().map(|g| &g.map).or(self.preview.as_ref())
    }

    fn regenerate_preview(&mut self, size: usize) {
        if self.custom_map {
            return;
        }
        let (w, h) = MAP_SIZES[size.min(2)];
        self.preview = Some(Map::generate(self.seed, w, h, 0.42).expect("harita üretilemedi"));
        self.map_dirty = true;
        self.fit_menu_camera();
    }

    /// Menüde harita, sol panelin sağında kalan alana sığar.
    fn fit_menu_camera(&mut self) {
        let Some(map) = self.map() else { return };
        let size = Vec2::new(map.width() as f32, map.height() as f32);
        let mut cam = Camera::new(size, self.camera.viewport);
        let panel = MENU_PANEL * self.scale; // panel mantıksal, görünüm fiziksel piksel
        let area = cam.viewport - Vec2::new(panel, 0.0);
        cam.pixels_per_tile = (area / size).min_element() * 0.88;
        cam.center = size * 0.5 - Vec2::new(panel * 0.5 / cam.pixels_per_tile, 0.0);
        self.camera = cam;
    }

    fn start(&mut self, ui: &AppWindow) {
        let hud = ui.global::<Hud>();
        let Some(map) = self.preview.clone() else {
            return;
        };
        let rules = Rules {
            difficulty: [Difficulty::Easy, Difficulty::Normal, Difficulty::Hard]
                [hud.get_difficulty().clamp(0, 2) as usize],
            ..Rules::default()
        };
        let name = hud.get_name().trim().to_string();
        let name = if name.is_empty() {
            "Komutan".into()
        } else {
            name
        };
        let game = Game::new(
            map,
            name,
            hud.get_nations().clamp(1, 23) as u32,
            hud.get_bots().clamp(0, 8) as u32,
            rules,
            self.seed,
        );
        self.enter(game, ui);
    }

    fn enter(&mut self, game: Game, ui: &AppWindow) {
        let size = Vec2::new(game.map.width() as f32, game.map.height() as f32);
        self.camera = Camera::new(size, self.camera.viewport);
        if game.phase != GamePhase::Spawn {
            self.focus_empire(&game);
        }
        self.game = Some(game);
        self.map_dirty = true;
        self.paused = false;
        self.speed = 1;
        self.tool = None;
        self.selected_ship = None;
        self.acc = Duration::ZERO;
        self.labels.clear();
        self.labels_at = Instant::now() - Duration::from_secs(1);
        self.minimap_at = self.labels_at;
        self.outcome_shown = false;
        let hud = ui.global::<Hud>();
        hud.set_outcome(0);
        hud.set_outcome_dismissed(false);
        hud.set_pause_menu(false);
        hud.set_help(false);
        hud.set_screen(1);
    }

    fn return_to_menu(&mut self, ui: &AppWindow) {
        if let Some(game) = self.game.take() {
            self.preview = Some(game.map);
        }
        self.tool = None;
        self.selected_ship = None;
        self.map_dirty = true;
        self.fit_menu_camera();
        let hud = ui.global::<Hud>();
        hud.set_screen(0);
        hud.set_pause_menu(false);
        hud.set_help(false);
        hud.set_save_exists(save_path().exists());
    }

    fn focus_tile(&mut self, map: &Map, tile: u32) {
        self.camera.center = Vec2::new(map.x(tile) as f32, map.y(tile) as f32);
        self.camera.pixels_per_tile = self.camera.viewport.y / 110.0;
        self.camera.clamp();
    }

    fn focus_empire(&mut self, game: &Game) {
        let Some(spawn) = game.human().spawn_tile else {
            return;
        };
        let tiles = game.human().tiles.max(100) as f32;
        let span = (tiles.sqrt() * 4.5).clamp(110.0, game.map.height() as f32 * 0.95);
        self.camera.center = Vec2::new(game.map.x(spawn) as f32, game.map.y(spawn) as f32);
        self.camera.pixels_per_tile = self.camera.viewport.y / span;
        self.camera.clamp();
    }

    fn tile_at(&self, px: Vec2) -> Option<u32> {
        let map = self.map()?;
        let w = self.camera.screen_to_world(px);
        if w.x < 0.0 || w.y < 0.0 || w.x >= map.width() as f32 || w.y >= map.height() as f32 {
            return None;
        }
        Some(map.idx(w.x as u32, w.y as u32))
    }

    fn ship_at(&self, px: Vec2) -> Option<u32> {
        let game = self.game.as_ref()?;
        let ppt = self.camera.pixels_per_tile / self.scale.max(0.5);
        let base_r = (ppt * 2.2).clamp(11.0, 24.0) * self.scale;
        let hit_r = base_r.max(15.0 * self.scale);
        let mut best: Option<(f32, u32)> = None;
        for s in game.ships() {
            let sp = self.camera.world_to_screen(Vec2::new(s.x, s.y));
            let d = sp.distance(px);
            if d <= hit_r && best.is_none_or(|(bd, _)| d < bd) {
                best = Some((d, s.id));
            }
        }
        best.map(|(_, id)| id)
    }

    fn click(&mut self, px: Vec2, ratio: f64) {
        let Some(tile) = self.tile_at(px) else { return };
        let phase = match self.game.as_ref() {
            Some(g) => g.phase,
            None => return,
        };
        if phase == GamePhase::Playing && self.tool.is_none() {
            if let Some(ship_id) = self.ship_at(px) {
                self.selected_ship = Some(ship_id);
                return;
            }
            self.selected_ship = None;
        }
        let Some(game) = self.game.as_mut() else {
            return;
        };
        let result = match game.phase {
            GamePhase::Over => return,
            GamePhase::Spawn => {
                let r = game.spawn_human(tile);
                if r.is_ok() {
                    let map = game.map.clone();
                    self.focus_tile(&map, tile);
                }
                r
            }
            GamePhase::Playing => match self.tool {
                Some(Tool::City) => {
                    let r = game.build_at(game.human, Buildable::City, tile);
                    if r.is_ok() {
                        self.tool = None;
                    }
                    r
                }
                Some(Tool::DefensePost) => {
                    let r = game.build_at(game.human, Buildable::DefensePost, tile);
                    if r.is_ok() {
                        self.tool = None;
                    }
                    r
                }
                Some(Tool::Port) => {
                    let r = game.build_at(game.human, Buildable::Port, tile);
                    if r.is_ok() {
                        self.tool = None;
                    }
                    r
                }
                Some(Tool::Warship) => match game.build_warship(game.human, tile) {
                    Ok(id) => {
                        self.tool = None;
                        self.selected_ship = Some(id);
                        Ok(())
                    }
                    Err(e) => Err(e),
                },
                Some(Tool::Transport) => match game.launch_transport(game.human, tile, ratio) {
                    Ok(id) => {
                        self.tool = None;
                        self.selected_ship = Some(id);
                        Ok(())
                    }
                    Err(e) => Err(e),
                },
                None => {
                    if !game.is_conquerable(tile) {
                        return;
                    }
                    let owner = game.owner_at(tile);
                    if owner == Some(game.human) {
                        return;
                    }
                    // Tıklanan kare saldırının odağı olur: cephe oraya doğru ilerler.
                    match game.attack_toward(game.human, owner, ratio, Some(tile)) {
                        Err(ActionError::NoBorder) => {
                            game.launch_transport(game.human, tile, ratio).map(|id| {
                                self.selected_ship = Some(id);
                            })
                        }
                        other => other,
                    }
                }
            },
        };
        if let Err(e) = result {
            self.toast(capitalize(&e.to_string()));
        }
    }

    fn retreat_selected_ship(&mut self) {
        let Some(ship_id) = self.selected_ship else {
            return;
        };
        let Some(game) = self.game.as_mut() else {
            return;
        };
        match game.retreat_ship(game.human, ship_id) {
            Ok(()) => self.toast("Taşıma gemisi geri çekiliyor"),
            Err(e) => self.toast(capitalize(&e.to_string())),
        }
    }

    fn save(&mut self) {
        let Some(game) = &self.game else { return };
        let path = save_path();
        let res = (|| -> anyhow::Result<()> {
            if let Some(dir) = path.parent() {
                std::fs::create_dir_all(dir)?;
            }
            std::fs::write(&path, ron::ser::to_string(game)?)?;
            Ok(())
        })();
        match res {
            Ok(()) => self.toast("Oyun kaydedildi"),
            Err(e) => self.toast(format!("Kayıt başarısız: {e}")),
        }
    }

    fn load(&mut self, ui: &AppWindow) {
        let Ok(text) = std::fs::read_to_string(save_path()) else {
            self.toast("Kayıt bulunamadı");
            return;
        };
        match ron::from_str::<Game>(&text) {
            Ok(game) => {
                self.enter(game, ui);
                self.toast("Kayıt yüklendi");
            }
            Err(e) => self.toast(format!("Kayıt okunamadı: {e}")),
        }
    }

    /// Simülasyonu gerçek zamana göre ilerletir.
    fn step(&mut self, ui: &AppWindow) {
        if let Some(m) = self.music.as_mut() {
            m.poll();
        }
        let now = Instant::now();
        let dt = (now - self.last).min(Duration::from_millis(250));
        self.last = now;
        let hud = ui.global::<Hud>();
        let blocked = self.paused || hud.get_pause_menu() || hud.get_help();
        let Some(game) = self.game.as_mut() else {
            return;
        };
        if blocked || game.phase == GamePhase::Over {
            return;
        }
        self.acc += dt * self.speed;
        let step = Duration::from_millis(game.rules.ms_per_tick());
        let mut n = 0;
        while self.acc >= step && n < 8 {
            self.acc -= step;
            n += 1;
            let report = game.tick();
            pbattle_ai::think(game);
            if let Some(id) = report.eliminated
                && id != game.human
                && let Some(p) = game.player(id)
            {
                self.toast = Some((format!("{} haritadan silindi", p.name), Instant::now()));
            }
        }
        if n == 8 {
            self.acc = Duration::ZERO;
        }
        if n > 0 {
            self.owners_dirty = true;
        }
    }

    fn render(&mut self, ui: &AppWindow) {
        let size = ui.window().size();
        self.camera.viewport = Vec2::new(size.width as f32, size.height as f32);
        let Some(renderer) = self.renderer.as_mut() else {
            return;
        };
        let map = self.game.as_ref().map(|g| &g.map).or(self.preview.as_ref());
        let Some(map) = map else { return };
        if self.map_dirty {
            renderer.set_map(map);
            if let Some(g) = &self.game {
                let colors: Vec<u32> = g.players().iter().map(|p| p.color).collect();
                renderer.set_palette(&colors);
            }
            self.map_dirty = false;
            self.owners_dirty = true;
        }
        let (hover, me) = match &self.game {
            Some(g) => {
                if self.owners_dirty {
                    renderer.upload_owners(g.owner_list());
                    self.owners_dirty = false;
                }
                let hover = self.tile_at_static(g, self.pointer.pos);
                (hover, g.human)
            }
            None => (None, u16::MAX),
        };
        self.camera.clamp();
        if let Some(tex) = self.renderer.as_mut().unwrap().render(
            &self.camera,
            (size.width, size.height),
            hover,
            me,
        ) {
            match Image::try_from(tex) {
                Ok(img) => ui.global::<Hud>().set_map_image(img),
                Err(e) => eprintln!("harita dokusu arayüze verilemedi: {e:?}"),
            }
        }
    }

    fn tile_at_static(&self, g: &Game, px: Vec2) -> Option<PlayerId> {
        if self.pointer.dragged {
            return None;
        }
        let w = self.camera.screen_to_world(px);
        if w.x < 0.0 || w.y < 0.0 || w.x >= g.map.width() as f32 || w.y >= g.map.height() as f32 {
            return None;
        }
        g.owner_at(g.map.idx(w.x as u32, w.y as u32))
    }

    /// Her oyuncu için etiket noktası: toprağın ağırlık merkezine en yakın
    /// sahip olunan kare.
    fn refresh_labels(&mut self) {
        let Some(game) = &self.game else { return };
        let n = game.players().len();
        let w = game.map.width();
        let mut sum = vec![(0f64, 0f64, 0u32); n];
        let owners = game.owner_list();
        for (i, &o) in owners.iter().enumerate() {
            if let Some(s) = sum.get_mut(o as usize) {
                s.0 += (i as u32 % w) as f64;
                s.1 += (i as u32 / w) as f64;
                s.2 += 1;
            }
        }
        let centroid: Vec<Vec2> = sum
            .iter()
            .map(|&(x, y, c)| Vec2::new((x / c.max(1) as f64) as f32, (y / c.max(1) as f64) as f32))
            .collect();
        let mut best = vec![(f32::MAX, Vec2::ZERO); n];
        // Seyrek tarama yeterli: etiket konumu kare hassasiyeti istemez.
        for (i, &o) in owners.iter().enumerate().step_by(3) {
            if let Some(b) = best.get_mut(o as usize) {
                let p = Vec2::new((i as u32 % w) as f32, (i as u32 / w) as f32);
                let d = p.distance_squared(centroid[o as usize]);
                if d < b.0 {
                    *b = (d, p);
                }
            }
        }
        self.labels = game
            .players()
            .iter()
            .filter(|p| p.alive && p.tiles > 0)
            .map(|p| Label {
                player: p.id,
                world: best[p.id as usize].1 + Vec2::splat(0.5),
                tiles: p.tiles,
            })
            .collect();
    }

    fn sync_hud(&mut self, ui: &AppWindow) {
        let hud = ui.global::<Hud>();
        let scale = ui.window().scale_factor();
        if let Some((_, at)) = &self.toast
            && at.elapsed() > Duration::from_millis(2600)
        {
            self.toast = None;
        }
        hud.set_toast_visible(self.toast.is_some());
        if let Some((msg, _)) = &self.toast {
            hud.set_toast(msg.into());
        }
        hud.set_panning(self.pointer.dragged);
        hud.set_paused(self.paused);
        hud.set_speed(self.speed as i32);
        hud.set_build_mode(match self.tool {
            None => 0,
            Some(Tool::City) => 1,
            Some(Tool::DefensePost) => 2,
            Some(Tool::Port) => 3,
            Some(Tool::Warship) => 4,
            Some(Tool::Transport) => 5,
        });

        if self.labels_at.elapsed() > Duration::from_millis(300) {
            self.labels_at = Instant::now();
            self.refresh_labels();
        }
        let Some(game) = &self.game else { return };
        let me = game.human();
        let stats = game.stats();
        let cap = game.max_troops(game.human);
        let land = stats.land_tiles.max(1) as f64;
        hud.set_me_name(me.name.as_str().into());
        hud.set_me_color(color(me.color));
        hud.set_troops(fmt(me.troops).into());
        hud.set_troops_cap(fmt(cap).into());
        hud.set_troops_frac((me.troops / cap.max(1.0)) as f32);
        hud.set_gold(fmt(me.gold).into());
        hud.set_share(pct(me.tiles as f64 / land).into());
        hud.set_win_frac((me.tiles as f64 / land / game.rules.win_land_ratio) as f32);
        hud.set_cities(game.city_count(game.human) as i32);
        hud.set_posts(game.defense_post_count(game.human) as i32);
        hud.set_ports(game.port_count(game.human) as i32);
        hud.set_warships(game.warship_count(game.human) as i32);
        hud.set_transports(game.transport_count(game.human) as i32);
        hud.set_attacks_in(
            game.attacks()
                .iter()
                .filter(|a| a.target == Some(game.human))
                .count() as i32,
        );
        hud.set_phase(match game.phase {
            GamePhase::Spawn => 0,
            GamePhase::Playing => 1,
            GamePhase::Over => 2,
        });
        hud.set_spawn_left((game.rules.spawn_ticks().saturating_sub(game.tick) / 10) as i32);
        let ratio = hud.get_attack_ratio() as f64;
        hud.set_attack_troops(fmt(me.troops * ratio).into());
        let playing = game.phase == GamePhase::Playing && me.alive;
        let city_cost = Buildable::City.gold_cost(me.built_cities);
        let post_cost = Buildable::DefensePost.gold_cost(me.built_defense_posts);
        let port_cost = Buildable::Port.gold_cost(me.built_ports);
        let warship_cost = game.warship_cost(game.human);
        let has_shore = game.shore_tiles_of(game.human).next().is_some();
        hud.set_city_cost(fmt(city_cost).into());
        hud.set_post_cost(fmt(post_cost).into());
        hud.set_port_cost(fmt(port_cost).into());
        hud.set_warship_cost(fmt(warship_cost).into());
        hud.set_city_ok(playing && me.gold >= city_cost && me.built_cities < game.rules.max_cities);
        hud.set_post_ok(
            playing
                && me.gold >= post_cost
                && me.built_defense_posts < game.rules.max_defense_posts,
        );
        hud.set_port_ok(
            playing && has_shore && me.gold >= port_cost && me.built_ports < game.rules.max_ports,
        );
        hud.set_warship_ok(
            playing
                && game.port_count(game.human) > 0
                && game.warship_count(game.human) < game.rules.max_warships
                && me.gold >= warship_cost,
        );
        hud.set_transport_ok(playing && has_shore && me.troops * ratio >= 100.0);

        // Liderler: ilk 8 ve oyuncu.
        let mut order: Vec<_> = game.players().iter().filter(|p| p.alive).collect();
        order.sort_by_key(|p| std::cmp::Reverse(p.tiles));
        let rows: Vec<BoardRow> = order
            .iter()
            .enumerate()
            .filter(|(i, p)| *i < 8 || p.id == game.human)
            .map(|(i, p)| BoardRow {
                rank: i as i32 + 1,
                name: p.name.as_str().into(),
                color: color(p.color),
                share: pct(p.tiles as f64 / land).into(),
                troops: fmt(p.troops).into(),
                me: p.id == game.human,
            })
            .collect();
        hud.set_board(ModelRc::new(VecModel::from(rows)));

        // Harita etiketleri ve yapılar (mantıksal piksel).
        let ppt = self.camera.pixels_per_tile / scale;
        let vp = self.camera.viewport / scale;
        let labels: Vec<MapLabel> = self
            .labels
            .iter()
            .filter_map(|l| {
                let p = game.player(l.player)?;
                let span = (l.tiles as f32).sqrt() * ppt;
                if span < 46.0 {
                    return None;
                }
                let at = self.camera.world_to_screen(l.world) / scale;
                if at.x < -100.0 || at.y < -50.0 || at.x > vp.x + 100.0 || at.y > vp.y + 50.0 {
                    return None;
                }
                Some(MapLabel {
                    x: at.x,
                    y: at.y,
                    name: p.name.as_str().into(),
                    troops: fmt(p.troops).into(),
                    size: (span * 0.13).clamp(11.0, 30.0),
                })
            })
            .collect();
        hud.set_labels(ModelRc::new(VecModel::from(labels)));

        let marker_size = (ppt * 2.5).clamp(7.0, 22.0);
        let markers: Vec<Marker> = game
            .units()
            .iter()
            .filter_map(|u| {
                let world = Vec2::new(game.map.x(u.tile) as f32, game.map.y(u.tile) as f32) + 0.5;
                let at = self.camera.world_to_screen(world) / scale;
                if at.x < -20.0 || at.y < -20.0 || at.x > vp.x + 20.0 || at.y > vp.y + 20.0 {
                    return None;
                }
                Some(Marker {
                    x: at.x,
                    y: at.y,
                    size: marker_size,
                    color: color(game.player(u.owner)?.color),
                    kind: match u.kind {
                        UnitKind::City => 0,
                        UnitKind::DefensePost => 1,
                        UnitKind::Port => 2,
                    },
                    building: u.is_under_construction(),
                })
            })
            .collect();
        hud.set_markers(ModelRc::new(VecModel::from(markers)));

        // Stratejik noktalar ve oyuncunun elindekiler.
        hud.set_site_mines(game.site_count(game.human, SiteKind::Mine) as i32);
        hud.set_site_forts(game.site_count(game.human, SiteKind::Fort) as i32);
        hud.set_site_towns(game.site_count(game.human, SiteKind::Town) as i32);
        let site_size = (ppt * 3.2).clamp(10.0, 26.0);
        let sites: Vec<SiteMarker> = game
            .sites()
            .iter()
            .filter_map(|st| {
                let world = Vec2::new(game.map.x(st.tile) as f32, game.map.y(st.tile) as f32) + 0.5;
                let at = self.camera.world_to_screen(world) / scale;
                if at.x < -30.0 || at.y < -30.0 || at.x > vp.x + 30.0 || at.y > vp.y + 30.0 {
                    return None;
                }
                let owner = game.owner_at(st.tile);
                Some(SiteMarker {
                    x: at.x,
                    y: at.y,
                    size: site_size,
                    kind: match st.kind {
                        SiteKind::Mine => 0,
                        SiteKind::Fort => 1,
                        SiteKind::Town => 2,
                    },
                    fill: owner
                        .and_then(|o| game.player(o))
                        .map_or(Color::from_rgb_u8(0xdd, 0xd5, 0xc1), |p| color(p.color)),
                    mine: owner == Some(game.human),
                })
            })
            .collect();
        hud.set_sites(ModelRc::new(VecModel::from(sites)));

        let focus_marks: Vec<Point> = game
            .attacks()
            .iter()
            .filter(|a| a.attacker == game.human)
            .filter_map(|a| a.focus)
            .map(|f| {
                let world = Vec2::new(game.map.x(f) as f32, game.map.y(f) as f32) + 0.5;
                let at = self.camera.world_to_screen(world) / scale;
                Point { x: at.x, y: at.y }
            })
            .collect();
        hud.set_focus_marks(ModelRc::new(VecModel::from(focus_marks)));

        // Seçili gemi hayatta değilse seçimi temizle.
        if let Some(sid) = self.selected_ship
            && game.ship(sid).is_none()
        {
            self.selected_ship = None;
        }

        // Deniz taşıtları ve savaş gemileri.
        let ship_base = (ppt * 2.4).clamp(11.0, 24.0);
        let ships: Vec<ShipMarker> = game
            .ships()
            .iter()
            .filter_map(|s| {
                let at = self.camera.world_to_screen(Vec2::new(s.x, s.y)) / scale;
                if at.x < -36.0 || at.y < -36.0 || at.x > vp.x + 36.0 || at.y > vp.y + 36.0 {
                    return None;
                }
                let selected = self.selected_ship == Some(s.id);
                let size = if s.is_warship() {
                    ship_base * 1.15
                } else {
                    ship_base * 0.92
                };
                let label = if s.is_transport() && (selected || ppt > 1.25) {
                    fmt(s.troops())
                } else {
                    String::new()
                };
                Some(ShipMarker {
                    id: s.id as i32,
                    x: at.x,
                    y: at.y,
                    size,
                    angle: s.heading.to_degrees(),
                    color: color(game.player(s.owner)?.color),
                    warship: s.is_warship(),
                    selected,
                    retreating: s.is_retreating(),
                    hp_frac: (s.hp / s.max_hp.max(1.0)).clamp(0.0, 1.0),
                    veterancy: s.veterancy() as i32,
                    label: label.into(),
                })
            })
            .collect();
        hud.set_ships(ModelRc::new(VecModel::from(ships)));

        // Topçu mermileri.
        let shells: Vec<ShellMarker> = game
            .shells()
            .iter()
            .filter_map(|sh| {
                let at = self.camera.world_to_screen(Vec2::new(sh.x, sh.y)) / scale;
                if at.x < -10.0 || at.y < -10.0 || at.x > vp.x + 10.0 || at.y > vp.y + 10.0 {
                    return None;
                }
                Some(ShellMarker {
                    x: at.x,
                    y: at.y,
                    color: color(game.player(sh.owner)?.color),
                })
            })
            .collect();
        hud.set_shells(ModelRc::new(VecModel::from(shells)));

        // Seçili gemi kartı, menzil halkası ve rota noktaları.
        let mut route_dots = Vec::new();
        if let Some(ship) = self.selected_ship.and_then(|id| game.ship(id)) {
            let owner_p = game.player(ship.owner);
            hud.set_ship_selected(true);
            hud.set_ship_mine(ship.owner == game.human);
            hud.set_ship_warship(ship.is_warship());
            hud.set_ship_retreating(ship.is_retreating());
            hud.set_ship_title(
                if ship.is_warship() {
                    "Savaş gemisi"
                } else {
                    "Taşıma gemisi"
                }
                .into(),
            );
            hud.set_ship_owner(owner_p.map_or("Bilinmiyor", |p| p.name.as_str()).into());
            hud.set_ship_color(color(owner_p.map_or(0xffffff, |p| p.color)));
            hud.set_ship_hp(format!("{:.0} / {:.0}", ship.hp.max(0.0), ship.max_hp).into());
            hud.set_ship_hp_frac((ship.hp / ship.max_hp.max(1.0)).clamp(0.0, 1.0));
            let meta = if ship.is_warship() {
                let vet = ship.veterancy();
                let stars = "★".repeat(vet as usize);
                format!(
                    "{}{} · {} batırma · Menzil {:.0} · Hasar {:.0}",
                    Ship::veterancy_title(vet),
                    if stars.is_empty() {
                        String::new()
                    } else {
                        format!(" {stars}")
                    },
                    ship.kills(),
                    ship.effective_range(&game.rules),
                    ship.effective_damage(&game.rules),
                )
            } else {
                let status = if ship.is_retreating() {
                    "Geri çekiliyor"
                } else {
                    "Çıkarma seferinde"
                };
                format!("{} asker · {status}", fmt(ship.troops()))
            };
            hud.set_ship_meta(meta.into());

            if ship.is_warship() {
                let center = self.camera.world_to_screen(Vec2::new(ship.x, ship.y)) / scale;
                hud.set_ship_range_visible(true);
                hud.set_ship_range_x(center.x);
                hud.set_ship_range_y(center.y);
                hud.set_ship_range_r(ship.effective_range(&game.rules) * ppt);
            } else {
                hud.set_ship_range_visible(false);
            }

            let target_tile = ship.patrol_center().or_else(|| ship.dest_shore());
            if let Some(tt) = target_tile {
                let tw = Vec2::new(game.map.x(tt) as f32 + 0.5, game.map.y(tt) as f32 + 0.5);
                let at = self.camera.world_to_screen(tw) / scale;
                hud.set_ship_dest_visible(true);
                hud.set_ship_dest_x(at.x);
                hud.set_ship_dest_y(at.y);
            } else {
                hud.set_ship_dest_visible(false);
            }

            // Kalan rota boyunca aralıklı nokta dizisi çiz.
            if ship.waypoint < ship.path.len() {
                let mut prev = Vec2::new(ship.x, ship.y);
                let step = (14.0 / ppt.max(0.25)).clamp(4.0, 24.0);
                for &wp in &ship.path[ship.waypoint..] {
                    let next = Vec2::new(game.map.x(wp) as f32 + 0.5, game.map.y(wp) as f32 + 0.5);
                    let seg = next - prev;
                    let len = seg.length();
                    if len > 1e-3 {
                        let count = (len / step).ceil() as usize;
                        for k in 1..=count {
                            let pt = prev + seg * (k as f32 / count as f32);
                            let sc = self.camera.world_to_screen(pt) / scale;
                            if sc.x >= -10.0
                                && sc.y >= -10.0
                                && sc.x <= vp.x + 10.0
                                && sc.y <= vp.y + 10.0
                            {
                                route_dots.push(RouteDot {
                                    x: sc.x,
                                    y: sc.y,
                                    retreating: ship.is_retreating(),
                                });
                            }
                            if route_dots.len() >= 96 {
                                break;
                            }
                        }
                    }
                    prev = next;
                    if route_dots.len() >= 96 {
                        break;
                    }
                }
            }
        } else {
            hud.set_ship_selected(false);
            hud.set_ship_range_visible(false);
            hud.set_ship_dest_visible(false);
        }
        hud.set_route_dots(ModelRc::new(VecModel::from(route_dots)));

        // İmleç bilgisi (önce gemi, sonra kara).
        let hovered_ship = (!self.pointer.dragged && !hud.get_pause_menu())
            .then(|| self.ship_at(self.pointer.pos))
            .flatten()
            .and_then(|id| game.ship(id));
        if let Some(s) = hovered_ship {
            let pos = self.pointer.pos / scale;
            let owner_p = game.player(s.owner);
            hud.set_hover_visible(true);
            hud.set_hover_x(pos.x);
            hud.set_hover_y(pos.y);
            hud.set_hover_color(color(owner_p.map_or(0xffffff, |p| p.color)));
            let title = if s.is_warship() {
                format!("Savaş gemisi · {}", owner_p.map_or("", |p| p.name.as_str()))
            } else {
                format!(
                    "Taşıma gemisi · {}",
                    owner_p.map_or("", |p| p.name.as_str())
                )
            };
            let detail = if s.is_warship() {
                format!(
                    "{:.0}/{:.0} can · {} · {} batırma",
                    s.hp.max(0.0),
                    s.max_hp,
                    Ship::veterancy_title(s.veterancy()),
                    s.kills()
                )
            } else {
                format!(
                    "{} asker · {:.0}/{:.0} can{}",
                    fmt(s.troops()),
                    s.hp.max(0.0),
                    s.max_hp,
                    if s.is_retreating() {
                        " · Geri çekiliyor"
                    } else {
                        ""
                    }
                )
            };
            hud.set_hover_title(title.into());
            hud.set_hover_detail(detail.into());
            hud.set_hover_note("".into());
        } else {
            let hover = (!self.pointer.dragged)
                .then(|| self.tile_at(self.pointer.pos))
                .flatten()
                .filter(|&t| game.map.is_land(t));
            hud.set_hover_visible(hover.is_some() && !hud.get_pause_menu());
            if let Some(t) = hover {
                let pos = self.pointer.pos / scale;
                hud.set_hover_x(pos.x);
                hud.set_hover_y(pos.y);
                let terrain_name = match game.map.terrain(t) {
                    Terrain::Highland => "Yayla",
                    Terrain::Mountain => "Dağ",
                    Terrain::Impassable => "Geçilmez zirve",
                    _ => "Ova",
                };
                let terrain = if game.map.is_impassable(t) {
                    terrain_name.to_string()
                } else {
                    format!("{terrain_name} {}", game.map.magnitude(t))
                };
                let structure = game.unit_at(t).map(|u| match u.kind {
                    UnitKind::City => " · Şehir",
                    UnitKind::DefensePost => " · Savunma noktası",
                    UnitKind::Port => " · Liman",
                });
                let site = game.site_at(t).map(|st| match st.kind {
                    SiteKind::Mine => format!(
                        " · Altın madeni (+{:.0} altın/sn)",
                        game.rules.mine_gold_per_tick * game.rules.tick_hz as f64
                    ),
                    SiteKind::Fort => format!(" · Kale ({} kare savunma)", game.rules.fort_range),
                    SiteKind::Town => format!(
                        " · Kasaba (+{} asker sınırı)",
                        fmt(game.rules.town_troop_cap)
                    ),
                });
                let terrain = format!("{terrain}{}", site.unwrap_or_default());

                // Bu kareye benim saldırım nasıl işler: eğim ve savunma çarpanı.
                let note = if game.phase == GamePhase::Playing
                    && game.is_conquerable(t)
                    && game.owner_at(t) != Some(game.human)
                {
                    let (slope, _) = game.slope_modifiers(game.human, t);
                    let (def, _) = game
                        .owner_at(t)
                        .map_or((1.0, 1.0), |o| game.defense_modifiers(t, o));
                    let mut parts = Vec::new();
                    if slope > 1.01 {
                        parts.push(format!("yokuş yukarı ×{slope:.1} kayıp"));
                    } else if slope < 0.99 {
                        parts.push(format!("yokuş aşağı ×{slope:.2} kayıp"));
                    }
                    if def > 1.01 {
                        parts.push(format!("tahkimat ×{def:.0} kayıp"));
                    }
                    if parts.is_empty() {
                        String::new()
                    } else {
                        format!("Saldırırsan: {}", parts.join(", "))
                    }
                } else {
                    String::new()
                };
                hud.set_hover_note(note.into());
                match game.owner_at(t).and_then(|o| game.player(o)) {
                    Some(p) => {
                        hud.set_hover_title(p.name.as_str().into());
                        hud.set_hover_color(color(p.color));
                        hud.set_hover_detail(
                            format!(
                                "{} asker · {} toprak · {}{}",
                                fmt(p.troops),
                                pct(p.tiles as f64 / land),
                                terrain,
                                structure.unwrap_or("")
                            )
                            .into(),
                        );
                    }
                    None => {
                        hud.set_hover_title("Tarafsız toprak".into());
                        hud.set_hover_color(Color::from_rgb_u8(0x8a, 0x8f, 0x70));
                        hud.set_hover_detail(terrain.into());
                    }
                }
            }
        }

        // Küçük harita ve görünüm çerçevesi.
        if self.minimap_at.elapsed() > Duration::from_millis(500) {
            self.minimap_at = Instant::now();
            let (px, w, h) = pbattle_render::minimap_rgba(game, 464);
            let buf = slint::SharedPixelBuffer::<slint::Rgba8Pixel>::clone_from_slice(&px, w, h);
            hud.set_minimap(Image::from_rgba8(buf));
        }
        let size = Vec2::new(game.map.width() as f32, game.map.height() as f32);
        let half = self.camera.viewport * 0.5 / self.camera.pixels_per_tile;
        let min = (self.camera.center - half) / size;
        let span = half * 2.0 / size;
        hud.set_view_x(min.x.max(0.0));
        hud.set_view_y(min.y.max(0.0));
        hud.set_view_w(span.x + min.x.min(0.0));
        hud.set_view_h(span.y + min.y.min(0.0));

        // Sonuç.
        if !self.outcome_shown {
            let outcome = if game.phase == GamePhase::Over {
                let winner = game.winner().and_then(|id| game.player(id));
                Some(match winner {
                    Some(w) if w.id == game.human => (
                        1,
                        format!(
                            "Kara karelerinin %{:.0}'ini {} içinde aldın.",
                            game.rules.win_land_ratio * 100.0,
                            clock(game.tick)
                        ),
                    ),
                    Some(w) => (2, format!("{} dünyayı ele geçirdi.", w.name)),
                    None => (2, "Oyun bitti.".into()),
                })
            } else if !me.alive {
                Some((
                    2,
                    format!(
                        "{} sonra son toprağın da düştü. Savaş sensiz sürüyor.",
                        clock(game.tick)
                    ),
                ))
            } else {
                None
            };
            if let Some((kind, detail)) = outcome {
                self.outcome_shown = true;
                self.tool = None;
                self.selected_ship = None;
                hud.set_outcome(kind);
                hud.set_outcome_detail(detail.into());
                hud.set_outcome_dismissed(false);
            }
        }
    }

    fn pointer(&mut self, kind: i32, button: i32, px: Vec2, ratio: f64) {
        let prev = self.pointer.pos;
        self.pointer.pos = px;
        match kind {
            0 => {
                if self.pointer.down.is_none() {
                    self.pointer.down = Some((button, px));
                    self.pointer.dragged = false;
                }
            }
            2 => {
                if let Some((_, start)) = self.pointer.down {
                    if !self.pointer.dragged && start.distance(px) > 5.0 {
                        self.pointer.dragged = true;
                    }
                    if self.pointer.dragged {
                        self.camera.pan(px - prev);
                    }
                }
            }
            _ => {
                let Some((b, _)) = self.pointer.down.take() else {
                    return;
                };
                let dragged = std::mem::take(&mut self.pointer.dragged);
                if dragged || b != button || self.game.is_none() {
                    return;
                }
                match button {
                    0 => self.click(px, ratio),
                    1 => {
                        if self.tool.is_some() {
                            self.tool = None;
                        } else if let Some(sid) = self.selected_ship
                            && let Some(tile) = self.tile_at(px)
                            && let Some(game) = self.game.as_mut()
                            && game
                                .ship(sid)
                                .is_some_and(|s| s.owner == game.human && s.is_warship())
                        {
                            match game.move_warship(game.human, sid, tile) {
                                Ok(()) => self.toast("Devriye noktası taşındı"),
                                Err(e) => self.toast(capitalize(&e.to_string())),
                            }
                        } else {
                            self.selected_ship = None;
                        }
                    }
                    _ => {}
                }
            }
        }
    }
}

fn color(c: u32) -> Color {
    Color::from_rgb_u8((c >> 16) as u8, (c >> 8) as u8, c as u8)
}

fn fmt(n: f64) -> String {
    let n = n.max(0.0);
    let s = if n >= 1_000_000.0 {
        format!("{:.1}M", n / 1_000_000.0)
    } else if n >= 10_000.0 {
        format!("{:.0}K", n / 1_000.0)
    } else if n >= 1_000.0 {
        format!("{:.1}K", n / 1_000.0)
    } else {
        format!("{n:.0}")
    };
    s.replace('.', ",")
}

fn pct(f: f64) -> String {
    format!("%{:.1}", f * 100.0).replace('.', ",")
}

fn clock(tick: u64) -> String {
    let s = tick / 10;
    format!("{}:{:02}", s / 60, s % 60)
}

fn capitalize(s: &str) -> String {
    let mut c = s.chars();
    c.next()
        .map(|f| f.to_uppercase().chain(c).collect())
        .unwrap_or_default()
}

fn save_path() -> PathBuf {
    std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))
        .unwrap_or_else(|| PathBuf::from("."))
        .join("pbattle")
        .join("save.ron")
}

fn key(state: &mut State, ui: &AppWindow, text: &str) -> bool {
    use slint::platform::Key;
    let is = |k: Key| text == SharedString::from(k).as_str();
    let hud = ui.global::<Hud>();
    let playing = hud.get_screen() == 1;

    if is(Key::F11) {
        let w = ui.window();
        w.set_fullscreen(!w.is_fullscreen());
        return true;
    }
    if is(Key::F9) {
        state.load(ui);
        return true;
    }
    if text.eq_ignore_ascii_case("m") {
        let msg = match state.music.as_mut().map(|m| m.toggle()) {
            Some(true) => "Müzik açık",
            Some(false) => "Müzik kapalı",
            None => "Ses aygıtı bulunamadı",
        };
        state.toast(msg);
        return true;
    }
    if !playing {
        return false;
    }
    if is(Key::Escape) {
        if hud.get_help() {
            hud.set_help(false);
        } else if state.tool.is_some() {
            state.tool = None;
        } else if state.selected_ship.is_some() {
            state.selected_ship = None;
        } else {
            hud.set_pause_menu(!hud.get_pause_menu());
        }
        return true;
    }
    if is(Key::F1) {
        hud.set_help(!hud.get_help());
        return true;
    }
    if is(Key::F5) {
        state.save();
        return true;
    }
    if is(Key::Tab) {
        hud.set_board_open(!hud.get_board_open());
        return true;
    }
    let ratio = hud.get_attack_ratio();
    match text.to_lowercase().as_str() {
        " " => state.paused = !state.paused,
        "1" | "2" | "3" => state.speed = text.parse().unwrap_or(1),
        "c" => {
            state.tool = if state.tool == Some(Tool::City) {
                None
            } else {
                Some(Tool::City)
            }
        }
        "d" => {
            state.tool = if state.tool == Some(Tool::DefensePost) {
                None
            } else {
                Some(Tool::DefensePost)
            }
        }
        "p" => {
            state.tool = if state.tool == Some(Tool::Port) {
                None
            } else {
                Some(Tool::Port)
            }
        }
        "w" => {
            state.tool = if state.tool == Some(Tool::Warship) {
                None
            } else {
                Some(Tool::Warship)
            }
        }
        "t" => {
            state.tool = if state.tool == Some(Tool::Transport) {
                None
            } else {
                Some(Tool::Transport)
            }
        }
        "r" => state.retreat_selected_ship(),
        "q" => hud.set_attack_ratio((ratio - 0.05).max(0.05)),
        "e" => hud.set_attack_ratio((ratio + 0.05).min(1.0)),
        "h" => {
            if let Some(g) = &state.game
                && let Some(t) = g.human().spawn_tile
            {
                let map = g.map.clone();
                state.focus_tile(&map, t);
            }
        }
        _ => return false,
    }
    true
}

fn main() -> anyhow::Result<()> {
    let settings = {
        let mut s = slint::wgpu_30::WGPUSettings::default();
        // Büyük haritalar 4096 kareye kadar doku ister.
        s.device_required_limits = wgpu::Limits::default();
        s
    };
    slint::BackendSelector::new()
        .require_wgpu_30(slint::wgpu_30::WGPUConfiguration::Automatic(settings))
        .select()?;

    let ui = AppWindow::new()?;
    let state = Rc::new(RefCell::new(State::new()));
    let hud = ui.global::<Hud>();
    // Müzik ayrı iş parçacığında sentezlenir; PBATTLE_MUTE=1 tamamen kapatır.
    if std::env::var_os("PBATTLE_MUTE").is_none_or(|v| v != "1") {
        state.borrow_mut().music = pbattle_audio::Music::start(true);
    }
    hud.set_save_exists(save_path().exists());

    let args: Vec<String> = std::env::args().collect();
    {
        let mut s = state.borrow_mut();
        if let Some(dir) = args
            .iter()
            .position(|a| a == "--map")
            .and_then(|i| args.get(i + 1))
        {
            s.preview = Some(Map::openfront(std::path::Path::new(dir))?);
            s.custom_map = true;
        }
        s.regenerate_preview(hud.get_map_size() as usize);
        hud.set_seed(s.seed.to_string().into());
        hud.set_preview_caption(preview_caption(&s).into());
    }

    ui.window().set_rendering_notifier({
        let state = state.clone();
        move |rs, api| {
            if let (
                slint::RenderingState::RenderingSetup,
                slint::GraphicsAPI::WGPU30 { device, queue, .. },
            ) = (rs, api)
            {
                let mut s = state.borrow_mut();
                s.renderer = Some(MapRenderer::new(device, queue));
                s.map_dirty = true;
            }
        }
    })?;

    let act = ui.global::<Act>();
    let weak = ui.as_weak();
    macro_rules! on {
        ($reg:ident, |$s:ident, $ui:ident $(, $arg:ident)*| $body:expr) => {{
            let state = state.clone();
            let weak = weak.clone();
            act.$reg(move |$($arg),*| {
                let $ui = weak.unwrap();
                let mut guard = state.borrow_mut();
                let $s = &mut *guard;
                $body
            });
        }};
    }

    on!(on_start, |s, ui| s.start(&ui));
    on!(on_resume_save, |s, ui| s.load(&ui));
    on!(on_quit, |_s, _ui| {
        let _ = slint::quit_event_loop();
    });
    on!(on_reroll, |s, ui| {
        s.seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(1, |d| d.as_micros() as u64 % 1_000_000);
        let hud = ui.global::<Hud>();
        hud.set_seed(s.seed.to_string().into());
        s.regenerate_preview(hud.get_map_size() as usize);
        hud.set_preview_caption(preview_caption(s).into());
    });
    on!(on_preview_changed, |s, ui| {
        let hud = ui.global::<Hud>();
        s.regenerate_preview(hud.get_map_size() as usize);
        hud.set_preview_caption(preview_caption(s).into());
    });
    on!(on_to_menu, |s, ui| s.return_to_menu(&ui));
    on!(on_save, |s, _ui| s.save());
    on!(on_set_speed, |s, _ui, v| s.speed = v.clamp(1, 3) as u32);
    on!(on_toggle_pause, |s, _ui| s.paused = !s.paused);
    on!(on_build, |s, _ui, what| {
        let t = match what {
            1 => Some(Tool::City),
            2 => Some(Tool::DefensePost),
            3 => Some(Tool::Port),
            4 => Some(Tool::Warship),
            5 => Some(Tool::Transport),
            _ => None,
        };
        s.tool = if s.tool == t { None } else { t };
    });
    on!(on_retreat_ship, |s, _ui| s.retreat_selected_ship());
    on!(on_clear_selection, |s, _ui| s.selected_ship = None);
    on!(on_pointer, |s, ui, kind, button, x, y| {
        let scale = ui.window().scale_factor();
        let ratio = ui.global::<Hud>().get_attack_ratio() as f64;
        s.pointer(kind, button, Vec2::new(x, y) * scale, ratio);
    });
    on!(on_scroll, |s, ui, dy, x, y| {
        let scale = ui.window().scale_factor();
        let steps = (dy / 40.0).clamp(-3.0, 3.0);
        s.camera
            .zoom_at(1.2f32.powf(steps), Vec2::new(x, y) * scale);
    });
    on!(on_minimap_jump, |s, _ui, fx, fy| {
        if let Some(map) = s.map() {
            let size = Vec2::new(map.width() as f32, map.height() as f32);
            s.camera.center = Vec2::new(fx.clamp(0.0, 1.0), fy.clamp(0.0, 1.0)) * size;
            s.camera.clamp();
        }
    });
    on!(on_key, |s, ui, text| key(s, &ui, text.as_str()));

    if let Some(path) = args
        .iter()
        .position(|a| a == "--load")
        .and_then(|i| args.get(i + 1))
    {
        let text = std::fs::read_to_string(path)?;
        let game: Game = ron::from_str(&text)?;
        let mut s = state.borrow_mut();
        let first_ship = game
            .ships()
            .iter()
            .find(|sh| sh.owner == game.human && sh.is_warship())
            .or_else(|| game.ships().iter().find(|sh| sh.owner == game.human))
            .map(|sh| sh.id);
        s.enter(game, &ui);
        if args.iter().any(|a| a == "--select-ship") {
            s.selected_ship = first_ship;
        }
    } else if args.iter().any(|a| a == "--auto") {
        let mut s = state.borrow_mut();
        s.start(&ui);
        if let Some(g) = s.game.as_mut() {
            let t = g.random_land_tile();
            let _ = g.spawn_human(t);
            let map = g.map.clone();
            s.focus_tile(&map, t);
        }
    }

    let timer = slint::Timer::default();
    timer.start(slint::TimerMode::Repeated, Duration::from_millis(16), {
        let state = state.clone();
        let weak = ui.as_weak();
        move || {
            let Some(ui) = weak.upgrade() else { return };
            let mut s = state.borrow_mut();
            let scale = ui.window().scale_factor();
            let size = ui.window().size();
            let viewport = Vec2::new(size.width as f32, size.height as f32);
            if s.game.is_none() && (s.camera.viewport != viewport || s.scale != scale) {
                s.scale = scale;
                s.camera.viewport = viewport;
                s.fit_menu_camera();
            }
            s.scale = scale;
            s.step(&ui);
            s.render(&ui);
            s.sync_hud(&ui);
            ui.window().request_redraw();
        }
    });

    ui.run()?;
    Ok(())
}

fn preview_caption(s: &State) -> String {
    match &s.preview {
        Some(m) => format!(
            "{} × {} · {} kara karesi · tohum {}",
            m.width(),
            m.height(),
            fmt(m.land_count() as f64),
            s.seed
        ),
        None => String::new(),
    }
}
