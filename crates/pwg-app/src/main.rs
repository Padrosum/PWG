// Windows'ta sürüm derlemesi konsol penceresi açmaz.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
//! PWG: çevrimdışı bölge savaşı. Slint pencereyi ve arayüzü yönetir;
//! harita aynı wgpu cihazında ekran dışı dokuya çizilip arayüzün altına konur.

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::{Duration, Instant};

use glam::Vec2;
use pwg_audio::Cue;
use pwg_core::{
    ActionError, Buildable, Command, Difficulty, DiploEvent, Game, GamePhase, NukeKind, Plan,
    PlanEstimate, PlayerId, Replay, ReplayCursor, Rules, Ship, SiteKind, UnitKind,
};
use pwg_map::{GenOptions, Map, Terrain};
use pwg_render::{Camera, MapRenderer};
use slint::wgpu_30::wgpu;
use slint::{Color, ComponentHandle, Image, ModelRc, SharedString, VecModel};

slint::include_modules!();

#[macro_use]
mod i18n;
mod diplo;
mod maps;
mod paths;
mod settings;
use settings::Settings;

const MENU_PANEL: f32 = 400.0;
const MAP_SIZES: [(u32, u32); 3] = [(512, 320), (1024, 640), (2048, 1280)];

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tool {
    City,
    DefensePost,
    Port,
    Warship,
    Transport,
    Silo,
    Sam,
    Nuke(NukeKind),
}

impl Tool {
    /// Arayüzdeki araç kodu (`Hud.build-mode`, `Act.build`).
    fn code(tool: Option<Tool>) -> i32 {
        match tool {
            None => 0,
            Some(Tool::City) => 1,
            Some(Tool::DefensePost) => 2,
            Some(Tool::Port) => 3,
            Some(Tool::Warship) => 4,
            Some(Tool::Transport) => 5,
            Some(Tool::Silo) => 6,
            Some(Tool::Sam) => 7,
            Some(Tool::Nuke(NukeKind::Atom)) => 8,
            Some(Tool::Nuke(NukeKind::Hydrogen)) => 9,
            Some(Tool::Nuke(_)) => 10,
        }
    }

    fn from_code(code: i32) -> Option<Tool> {
        Some(match code {
            1 => Tool::City,
            2 => Tool::DefensePost,
            3 => Tool::Port,
            4 => Tool::Warship,
            5 => Tool::Transport,
            6 => Tool::Silo,
            7 => Tool::Sam,
            8 => Tool::Nuke(NukeKind::Atom),
            9 => Tool::Nuke(NukeKind::Hydrogen),
            10 => Tool::Nuke(NukeKind::Mirv),
            _ => return None,
        })
    }
}

/// Sağ tık komuta halkası. Komut kodları arayüzdeki `Cmd` ile aynı: 1-10
/// araçlar (`Tool::code`), 100 diplomasi, 101 seçili planla saldırı.
struct Radial {
    /// Açıldığı nokta, fiziksel piksel.
    px: Vec2,
    owner: Option<PlayerId>,
    codes: Vec<i32>,
    title: String,
    color: Color,
}

const RADIAL_DIPLO: i32 = 100;
const RADIAL_ATTACK: i32 = 101;

/// Ekranda genişleyen patlama halkası.
struct Blast {
    tile: u32,
    kind: NukeKind,
    at: Instant,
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
    /// Bu oyunun tekrar kaydı: başlangıç ve oyuncunun komutları.
    replay: Option<Replay>,
    /// Tekrar izlenirken oynatma imleci; oyuncu girdisi oyunu değiştirmez.
    playback: Option<ReplayCursor>,
    /// Sistemin verdiği ölçek ve son uygulanan ölçek (arayüz ölçeği için).
    os_scale: f32,
    /// Dil en az bir kez seçildi mi (açılışta paket seçimi için).
    language_set: bool,
    set_scale: f32,
    /// Arka plan müziği; ses aygıtı yoksa `None`.
    music: Option<pwg_audio::Music>,
    /// Ses efektleri; müzikle aynı aygıta bağlı.
    sfx: Option<pwg_audio::Sfx>,
    /// Bu karede çalınacak efektler ve (varsa) haritadaki kareleri.
    cues: Vec<(Cue, Option<u32>)>,
    /// Son patlamalar (halka çizimi için).
    blasts: Vec<Blast>,
    /// Serpinti dokusunu yeniden yükle; son yüklemede serpinti var mıydı.
    fallout_dirty: bool,
    fallout_shown: bool,
    settings: Settings,
    autosave_at: Instant,
    /// Süzülen kamera hedefi: merkez ve kare başına piksel.
    cam_goal: Option<(Vec2, f32)>,
    /// Tekerlekle süzülen yakınlaştırma: hedef ölçek ve imleç (fiziksel px).
    zoom_goal: Option<(f32, Vec2)>,
    frame_at: Instant,
    /// Animasyon saati (deniz, saldırı okları).
    clock: Instant,
    /// Stratejik noktaların bir önceki sahipleri; el değişince halka çıkar.
    site_owners: Vec<Option<PlayerId>>,
    /// El değiştirme halkaları: kare, başlangıç, renk.
    rings: Vec<(u32, Instant, Color)>,
    /// Diplomasi kartı açık olan ulus.
    diplo_target: Option<PlayerId>,
    /// Sağ tık komuta halkası: açıldığı yer ve komutları.
    radial: Option<Radial>,
    /// Ülkeye odaklanma, pencere boyu belli olunca (ilk çizimde) yapılır;
    /// `--load` ile açılışta pencere henüz ölçülmemiştir.
    focus_pending: bool,
    /// Saldırı planı ve bölge boyu (0 küçük, 1 orta, 2 büyük).
    plan: Plan,
    zone_size: u8,
    /// Fare üstündeki kare için plan provası; fare duraksayınca hesaplanır.
    plan_preview: Option<PlanPreview>,
    /// İmlecin durduğu kare, plan ve boy; değişince prova yenilenir.
    hover_key: Option<(u32, Plan, u8)>,
    hover_since: Instant,
    /// Harita arşivi ve OpenFront kataloğu.
    lib: maps::Library,
    lib_page: usize,
    /// Menüde seçili arşiv haritasının kimliği ve görünen adı.
    custom_id: Option<(String, String)>,
    /// Küçük resimlerin arayüz görüntüleri, kimliğe göre.
    thumbs: std::collections::HashMap<String, Image>,
}

/// Plan provasının sonucu ve ne zaman hesaplandığı.
struct PlanPreview {
    key: (u32, Plan, u8),
    target: Option<PlayerId>,
    est: Option<PlanEstimate>,
    at: Instant,
}

/// Bölge planının yarıçapı (kare).
fn zone_radius(size: u8) -> u16 {
    [6, 11, 18][size.min(2) as usize]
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
            replay: None,
            playback: None,
            os_scale: 1.0,
            language_set: false,
            set_scale: 0.0,
            music: None,
            sfx: None,
            cues: Vec::new(),
            blasts: Vec::new(),
            fallout_dirty: true,
            fallout_shown: false,
            settings: Settings::load(),
            autosave_at: Instant::now(),
            cam_goal: None,
            zoom_goal: None,
            frame_at: Instant::now(),
            clock: Instant::now(),
            site_owners: Vec::new(),
            rings: Vec::new(),
            diplo_target: None,
            radial: None,
            focus_pending: false,
            plan: Plan::Spread,
            zone_size: 1,
            plan_preview: None,
            hover_key: None,
            hover_since: Instant::now(),
            lib: maps::Library::new(),
            lib_page: 0,
            custom_id: None,
            thumbs: std::collections::HashMap::new(),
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
        let opts = GenOptions {
            land_ratio: 0.42,
            rivers: self.settings.river_amount(),
        };
        self.preview =
            Some(Map::generate_with(self.seed, w, h, &opts).expect("harita üretilemedi"));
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
        let mut rules = Rules {
            difficulty: Difficulty::ALL[hud.get_difficulty().clamp(0, 3) as usize],
            ..Rules::default()
        };
        self.settings.apply_rules(&mut rules);
        let name = hud.get_name().trim().to_string();
        let name = if name.is_empty() {
            tr!("Komutan")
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
        self.replay = Some(Replay::new(game.clone()));
        self.playback = None;
        self.enter(game, ui);
    }

    /// Son oyunun tekrarını baştan oynatır.
    fn watch_replay(&mut self, ui: &AppWindow) {
        let replay = std::fs::read_to_string(replay_path())
            .map_err(anyhow::Error::from)
            .and_then(|t| Ok(ron::from_str::<Replay>(&t)?));
        match replay {
            Ok(r) => {
                self.write_replay();
                self.replay = None;
                self.playback = Some(r.cursor());
                self.enter(r.start, ui);
                ui.global::<Hud>().set_watching(true);
                self.toast(tr!("Tekrar: yapay zekâ aynı kararları yeniden veriyor"));
            }
            Err(e) => self.toast(tr!("Tekrar okunamadı: {}", e)),
        }
    }

    /// Kaydı sürmekte olan oyunun tekrarını diske yazar (son oyun).
    fn write_replay(&self) {
        let Some(r) = &self.replay else { return };
        if r.commands.is_empty() {
            return;
        }
        let res = (|| -> anyhow::Result<()> {
            let path = replay_path();
            if let Some(dir) = path.parent() {
                std::fs::create_dir_all(dir)?;
            }
            std::fs::write(path, ron::ser::to_string(r)?)?;
            Ok(())
        })();
        if let Err(e) = res {
            eprintln!("tekrar yazılamadı: {e}");
        }
    }

    fn enter(&mut self, game: Game, ui: &AppWindow) {
        let size = Vec2::new(game.map.width() as f32, game.map.height() as f32);
        self.camera = Camera::new(size, self.camera.viewport);
        self.cam_goal = None;
        self.zoom_goal = None;
        self.site_owners.clear();
        self.rings.clear();
        self.plan_preview = None;
        self.hover_key = None;
        self.focus_pending = game.phase != GamePhase::Spawn;
        ui.global::<Hud>().set_watching(false);
        let mut game = game;
        game.recolor(self.settings.colorblind);
        // Kayıttan yüklenen haritada deniz bilgisi henüz kurulmadı.
        let _ = game.map.sea_nav();
        self.game = Some(game);
        self.map_dirty = true;
        self.paused = false;
        self.speed = 1;
        self.tool = None;
        self.selected_ship = None;
        self.diplo_target = None;
        self.radial = None;
        self.acc = Duration::ZERO;
        self.labels.clear();
        self.labels_at = Instant::now() - Duration::from_secs(1);
        self.minimap_at = self.labels_at;
        self.outcome_shown = false;
        let hud = ui.global::<Hud>();
        hud.set_outcome(0);
        hud.set_outcome_dismissed(false);
        hud.set_attack_ratio(self.settings.start_ratio.clamp(0.05, 1.0));
        self.autosave_at = Instant::now();
        hud.set_pause_menu(false);
        hud.set_help(false);
        hud.set_screen(1);
    }

    /// Bekleyen efektleri çalar. Haritadaki olay ekranın hangi yanındaysa
    /// oradan duyulur; ekran dışındaysa uzaklıkla kısılır.
    fn flush_cues(&mut self) {
        let cues = std::mem::take(&mut self.cues);
        let Some(fx) = self.sfx.as_mut() else { return };
        for (cue, tile) in cues {
            let (pan, gain) = match (tile, self.game.as_ref()) {
                (Some(t), Some(g)) if (t as usize) < g.map.len() => {
                    let w = Vec2::new(g.map.x(t) as f32 + 0.5, g.map.y(t) as f32 + 0.5);
                    let vp = self.camera.viewport.max(Vec2::ONE);
                    let n = self.camera.world_to_screen(w) / vp * 2.0 - Vec2::ONE;
                    let out = (n.abs() - Vec2::ONE).max(Vec2::ZERO).length();
                    (
                        n.x.clamp(-1.0, 1.0) * 0.7,
                        (1.0 / (1.0 + out * 1.5)).max(0.2),
                    )
                }
                _ => (0.0, 1.0),
            };
            fx.play(cue, pan, gain);
        }
    }

    /// Harita arşivi penceresini açar; arşiv diskten yeniden taranır.
    fn lib_show(&mut self, ui: &AppWindow) {
        let hud = ui.global::<Hud>();
        if hud.get_screen() != 0 {
            return;
        }
        self.lib.rescan();
        if self.lib.local.is_empty() {
            hud.set_lib_tab(1);
        }
        self.lib_page = 0;
        hud.set_lib_sel(0);
        hud.set_lib_open(true);
        self.lib_refresh(ui);
    }

    fn thumb_image(&mut self, key: &str, thumb: Option<&maps::Thumb>) -> Option<Image> {
        if let Some(img) = self.thumbs.get(key) {
            return Some(img.clone());
        }
        let t = thumb?;
        let buf = slint::SharedPixelBuffer::<slint::Rgba8Pixel>::clone_from_slice(&t.px, t.w, t.h);
        let img = Image::from_rgba8(buf);
        self.thumbs.insert(key.to_string(), img.clone());
        Some(img)
    }

    /// Sekme, arama ve sayfaya göre kutucukları yeniler.
    fn lib_refresh(&mut self, ui: &AppWindow) {
        const PER_PAGE: usize = 12;
        let hud = ui.global::<Hud>();
        let tab = hud.get_lib_tab();
        let query = hud.get_lib_query().trim().to_lowercase();
        let hit = |id: &str, name: &str| {
            query.is_empty() || id.contains(&query) || name.to_lowercase().contains(&query)
        };
        let current = self.custom_id.as_ref().map(|(id, _)| id.clone());
        let mut entries: Vec<MapEntry> = Vec::new();
        let status = if tab == 0 {
            let local = self.lib.local.clone();
            let found: Vec<&maps::LocalMap> =
                local.iter().filter(|m| hit(&m.id, &m.name())).collect();
            let pages = found.len().div_ceil(PER_PAGE).max(1);
            self.lib_page = self.lib_page.min(pages - 1);
            for m in found.iter().skip(self.lib_page * PER_PAGE).take(PER_PAGE) {
                let thumb = self.thumb_image(&format!("yerel/{}", m.id), m.thumb.as_ref());
                entries.push(MapEntry {
                    id: m.id.clone().into(),
                    name: m.name().into(),
                    detail: map_detail(&m.info).into(),
                    has_thumb: thumb.is_some(),
                    thumb: thumb.unwrap_or_default(),
                    state: if m.thumb.is_some() { 2 } else { 3 },
                    current: current.as_deref() == Some(m.id.as_str()),
                });
            }
            hud.set_lib_pages(pages as i32);
            if self.lib.local.is_empty() {
                tr!(
                    "Arşivin boş. OpenFront sekmesinden harita indir ya da manifest.json ve map.bin \
                     içeren bir klasörü ekle. Arşiv: {}",
                    maps::maps_dir().display()
                )
            } else if found.is_empty() {
                tr!("Aramaya uyan harita yok.").to_string()
            } else {
                tr!("{} harita. Seçmek için tıkla.", self.lib.local.len())
            }
        } else {
            self.lib.request_catalog();
            // Kimliğe göre sabit sıra: önizlemeler geldikçe kutucuklar yer değiştirmesin.
            let found: Vec<usize> = (0..self.lib.catalog.len())
                .filter(|&i| {
                    let c = &self.lib.catalog[i];
                    let name = c.info.as_ref().map_or(String::new(), |i| i.name.clone());
                    hit(&c.id, &name)
                })
                .collect();
            let pages = found.len().div_ceil(PER_PAGE).max(1);
            self.lib_page = self.lib_page.min(pages - 1);
            let shown: Vec<usize> = found
                .iter()
                .copied()
                .skip(self.lib_page * PER_PAGE)
                .take(PER_PAGE)
                .collect();
            let ids: Vec<String> = shown
                .iter()
                .map(|&i| self.lib.catalog[i].id.clone())
                .collect();
            self.lib.request_previews(&ids);
            for i in shown {
                let c = self.lib.catalog[i].clone();
                let thumb = self.thumb_image(&format!("katalog/{}", c.id), c.thumb.as_ref());
                let info = c.info.clone().unwrap_or_default();
                let local = self.lib.find_local(&c.id).is_some();
                let too_big = c.info.as_ref().is_some_and(|i| !i.supported());
                let state = if self.lib.downloading.contains(&c.id) {
                    1
                } else if local {
                    2
                } else if too_big {
                    4
                } else if c.failed {
                    3
                } else {
                    0
                };
                entries.push(MapEntry {
                    id: c.id.clone().into(),
                    name: maps::display_name(&c.id, &info).into(),
                    detail: if too_big {
                        tr!(
                            "{} × {} kare, çok büyük (kenar en çok {})",
                            info.width,
                            info.height,
                            pwg_map::MAX_SIDE
                        )
                        .into()
                    } else if c.info.is_some() {
                        map_detail(&info).into()
                    } else {
                        SharedString::new()
                    },
                    has_thumb: thumb.is_some(),
                    thumb: thumb.unwrap_or_default(),
                    state,
                    current: current.as_deref() == Some(c.id.as_str()),
                });
            }
            hud.set_lib_pages(pages as i32);
            match &self.lib.catalog_state {
                maps::CatalogState::Loading | maps::CatalogState::Idle => {
                    tr!("OpenFront harita listesi alınıyor…").to_string()
                }
                maps::CatalogState::Failed(e) => {
                    tr!(
                        "Liste alınamadı: {}. Bağlantıyı denetleyip sekmeyi yeniden aç.",
                        e
                    )
                }
                maps::CatalogState::Ready if found.is_empty() => {
                    tr!("Aramaya uyan harita yok.").to_string()
                }
                maps::CatalogState::Ready => tr!(
                    "{} harita. Tıklayınca arşive iner. Haritalar OpenFront katkıcılarının, CC BY-SA 4.0.",
                    self.lib.catalog.len()
                ),
            }
        };
        hud.set_lib_page(self.lib_page as i32);
        hud.set_lib_busy(!self.lib.downloading.is_empty());
        hud.set_lib_status(status.into());
        hud.set_lib_sel(
            hud.get_lib_sel()
                .clamp(0, (entries.len() as i32 - 1).max(0)),
        );
        hud.set_lib_entries(ModelRc::new(VecModel::from(entries)));
    }

    fn lib_turn(&mut self, ui: &AppWindow, delta: i32) {
        let pages = ui.global::<Hud>().get_lib_pages().max(1) as usize;
        self.lib_page = (self.lib_page as i64 + delta as i64).clamp(0, pages as i64 - 1) as usize;
        self.lib_refresh(ui);
    }

    /// Kutucuk tıklandı: arşivdeki harita seçilir, katalogdaki iner.
    fn lib_pick(&mut self, ui: &AppWindow, id: &str) {
        if let Some(m) = self.lib.find_local(id).cloned() {
            self.select_local(ui, &m);
            return;
        }
        let hud = ui.global::<Hud>();
        if hud.get_lib_tab() != 1 {
            return;
        }
        let item = self.lib.catalog.iter().find(|c| c.id == id);
        if let Some(info) = item.and_then(|c| c.info.as_ref())
            && !info.supported()
        {
            hud.set_lib_status(
                tr!(
                    "{} açılamaz: {} × {} kare, PWG en çok {} karelik kenar açar.",
                    maps::display_name(id, info),
                    info.width,
                    info.height,
                    pwg_map::MAX_SIDE
                )
                .into(),
            );
            return;
        }
        self.lib.request_download(id);
        self.lib_refresh(ui);
    }

    fn select_local(&mut self, ui: &AppWindow, m: &maps::LocalMap) {
        let hud = ui.global::<Hud>();
        match m.load() {
            Ok(map) => {
                self.preview = Some(map);
                self.custom_map = true;
                self.custom_id = Some((m.id.clone(), m.name()));
                self.map_dirty = true;
                self.owners_dirty = true;
                self.fit_menu_camera();
                hud.set_map_name(m.name().into());
                hud.set_preview_caption(preview_caption(self).into());
                hud.set_lib_open(false);
            }
            Err(e) => {
                hud.set_lib_status(tr!("{} açılamadı: {}", m.name(), e).into());
            }
        }
    }

    fn lib_procedural(&mut self, ui: &AppWindow) {
        let hud = ui.global::<Hud>();
        self.custom_map = false;
        self.custom_id = None;
        hud.set_map_name(SharedString::new());
        self.regenerate_preview(hud.get_map_size() as usize);
        self.owners_dirty = true;
        hud.set_preview_caption(preview_caption(self).into());
    }

    /// Arka plandaki ağ ve dosya işlerinin sonuçları.
    fn poll_library(&mut self, ui: &AppWindow) {
        let msgs = self.lib.poll();
        if msgs.is_empty() {
            return;
        }
        let hud = ui.global::<Hud>();
        let mut note: Option<String> = None;
        for msg in msgs {
            match msg {
                maps::Msg::Picked(Some(dir)) => {
                    note = Some(tr!("{} ekleniyor…", dir.display()));
                    self.lib.request_import(dir);
                }
                maps::Msg::Imported(Ok(m)) => {
                    hud.set_lib_tab(0);
                    hud.set_lib_query(SharedString::new());
                    self.lib_page = self
                        .lib
                        .local
                        .iter()
                        .position(|l| l.id == m.id)
                        .unwrap_or(0)
                        / 12;
                    note = Some(tr!("{} arşive eklendi.", m.name()));
                }
                maps::Msg::Imported(Err(e)) => note = Some(tr!("Eklenemedi: {}", e)),
                maps::Msg::Downloaded(id, Err(e)) => {
                    note = Some(tr!("{} inemedi: {}", id, e));
                }
                maps::Msg::Downloaded(_, Ok(m)) => {
                    note = Some(tr!("{} arşive indi. Seçmek için yeniden tıkla.", m.name()));
                }
                _ => {}
            }
        }
        if hud.get_lib_open() {
            self.lib_refresh(ui);
            if let Some(n) = note {
                hud.set_lib_status(n.into());
            }
        }
    }

    fn return_to_menu(&mut self, ui: &AppWindow) {
        self.write_replay();
        self.replay = None;
        self.playback = None;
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
        hud.set_replay_exists(replay_path().exists());
        hud.set_watching(false);
    }

    fn focus_tile(&mut self, map: &Map, tile: u32) {
        let center = Vec2::new(map.x(tile) as f32, map.y(tile) as f32);
        self.glide_to(center, self.camera.viewport.y / 110.0);
    }

    /// Kamerayı hedefe götürür: hareket açıksa süzülerek, kapalıysa hemen.
    fn glide_to(&mut self, center: Vec2, ppt: f32) {
        self.zoom_goal = None;
        if self.settings.motion >= 2 {
            self.cam_goal = Some((center, ppt));
        } else {
            self.cam_goal = None;
            self.camera.center = center;
            self.camera.pixels_per_tile = ppt;
            self.camera.clamp();
        }
    }

    /// Tekerlek: hareket açıksa hedef ölçeğe süzülür.
    fn zoom(&mut self, factor: f32, cursor: Vec2) {
        if self.settings.motion < 2 {
            self.camera.zoom_at(factor, cursor);
            return;
        }
        self.cam_goal = None;
        let base = self
            .zoom_goal
            .map_or(self.camera.pixels_per_tile, |(z, _)| z);
        let target = (base * factor).clamp(self.camera.min_zoom(), 48.0);
        self.zoom_goal = Some((target, cursor));
    }

    /// Süzülen kamerayı bir kare ilerletir (üstel yaklaşma, ~0,25 sn).
    fn animate_camera(&mut self) {
        let now = Instant::now();
        let dt = (now - self.frame_at).as_secs_f32().min(0.1);
        self.frame_at = now;
        let k = 1.0 - (-dt * 12.0).exp();
        if let Some((target, anchor)) = self.zoom_goal {
            let ratio = target / self.camera.pixels_per_tile;
            if ratio.ln().abs() < 0.004 {
                self.camera.zoom_at(ratio, anchor);
                self.zoom_goal = None;
            } else {
                self.camera.zoom_at(ratio.powf(k), anchor);
            }
        }
        if let Some((center, ppt)) = self.cam_goal {
            let cam = &mut self.camera;
            let ratio = ppt / cam.pixels_per_tile;
            if cam.center.distance(center) * cam.pixels_per_tile < 0.5 && ratio.ln().abs() < 0.004 {
                cam.center = center;
                cam.pixels_per_tile = ppt;
                self.cam_goal = None;
            } else {
                cam.center += (center - cam.center) * k;
                cam.pixels_per_tile *= ratio.powf(k);
            }
            cam.clamp();
        }
    }

    fn focus_empire(&mut self, game: &Game) {
        let Some(spawn) = game.human().spawn_tile else {
            return;
        };
        // Ülkenin ağırlık merkezi: büyüyen ülke doğduğu kareden uzaklaşır.
        let (mut sum, mut n) = (Vec2::ZERO, 0u32);
        for t in game.tiles_of(game.human) {
            sum += Vec2::new(game.map.x(t) as f32, game.map.y(t) as f32);
            n += 1;
        }
        let center = if n > 0 {
            sum / n as f32
        } else {
            Vec2::new(game.map.x(spawn) as f32, game.map.y(spawn) as f32)
        };
        let tiles = game.human().tiles.max(100) as f32;
        let span = (tiles.sqrt() * 4.5).clamp(110.0, game.map.height() as f32 * 0.95);
        self.glide_to(center, self.camera.viewport.y / span);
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
        if self.playback.is_some() {
            return;
        }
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
                    rec(&mut self.replay, game.tick, Command::Spawn { tile });
                    self.cues.push((Cue::Spawn, None));
                    let map = game.map.clone();
                    self.focus_tile(&map, tile);
                }
                r
            }
            GamePhase::Playing => match self.tool {
                Some(Tool::City) => {
                    let r = game.build_at(game.human, Buildable::City, tile);
                    if r.is_ok() {
                        rec(
                            &mut self.replay,
                            game.tick,
                            Command::Build {
                                what: Buildable::City,
                                tile,
                            },
                        );
                        self.tool = None;
                        self.cues.push((Cue::Build, Some(tile)));
                    }
                    r
                }
                Some(Tool::DefensePost) => {
                    let r = game.build_at(game.human, Buildable::DefensePost, tile);
                    if r.is_ok() {
                        rec(
                            &mut self.replay,
                            game.tick,
                            Command::Build {
                                what: Buildable::DefensePost,
                                tile,
                            },
                        );
                        self.tool = None;
                        self.cues.push((Cue::Build, Some(tile)));
                    }
                    r
                }
                Some(Tool::Port) => {
                    let r = game.build_at(game.human, Buildable::Port, tile);
                    if r.is_ok() {
                        rec(
                            &mut self.replay,
                            game.tick,
                            Command::Build {
                                what: Buildable::Port,
                                tile,
                            },
                        );
                        self.tool = None;
                        self.cues.push((Cue::Build, Some(tile)));
                    }
                    r
                }
                Some(Tool::Silo) | Some(Tool::Sam) => {
                    let what = if self.tool == Some(Tool::Silo) {
                        Buildable::MissileSilo
                    } else {
                        Buildable::SamLauncher
                    };
                    let r = game.build_at(game.human, what, tile);
                    if r.is_ok() {
                        rec(&mut self.replay, game.tick, Command::Build { what, tile });
                        self.tool = None;
                        self.cues.push((Cue::Build, Some(tile)));
                    }
                    r
                }
                // Araç seçili kalır: hazır silo varsa art arda atılabilir.
                Some(Tool::Nuke(kind)) => game.launch_nuke(game.human, kind, tile).map(|_| {
                    rec(&mut self.replay, game.tick, Command::Nuke { kind, tile });
                }),
                Some(Tool::Warship) => match game.build_warship(game.human, tile) {
                    Ok(id) => {
                        rec(
                            &mut self.replay,
                            game.tick,
                            Command::Warship { water: tile },
                        );
                        self.tool = None;
                        self.cues.push((Cue::Launch, Some(tile)));
                        self.selected_ship = Some(id);
                        Ok(())
                    }
                    Err(e) => Err(e),
                },
                Some(Tool::Transport) => match game.launch_transport(game.human, tile, ratio) {
                    Ok(id) => {
                        rec(
                            &mut self.replay,
                            game.tick,
                            Command::Transport { tile, ratio },
                        );
                        self.tool = None;
                        self.cues.push((Cue::Launch, Some(tile)));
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
                    if self.plan != Plan::Spread {
                        let radius = zone_radius(self.zone_size);
                        let key = (tile, self.plan, self.zone_size);
                        // Fare duraksadıysa prova hazır; değilse şimdi yap.
                        let est = match &self.plan_preview {
                            Some(p)
                                if p.key == key
                                    && p.target == owner
                                    && p.at.elapsed() < Duration::from_secs(2) =>
                            {
                                p.est
                            }
                            _ => game.estimate_plan(game.human, owner, self.plan, tile, radius),
                        };
                        let plan = self.plan;
                        let msg = match est {
                            None => Err(tr!("Bu plan için sınırın ya da askerin yok").to_string()),
                            Some(e) if !e.reaches => {
                                Err(tr!("Eldeki askerle oraya ulaşılamıyor").to_string())
                            }
                            Some(e) if !e.affordable => {
                                Err(tr!("Asker yetmez: yaklaşık {} gerekli", fmt(e.troops)))
                            }
                            Some(e) => game
                                .attack_plan(game.human, owner, plan, tile, radius, e.troops)
                                .map(|()| {
                                    rec(
                                        &mut self.replay,
                                        game.tick,
                                        Command::AttackPlan {
                                            target: owner,
                                            plan,
                                            center: tile,
                                            radius,
                                            troops: e.troops,
                                        },
                                    );
                                    tr!(
                                        "{}: {} asker yola çıktı, yaklaşık {} kare",
                                        crate::i18n::tr(plan.name()),
                                        fmt(e.troops),
                                        e.tiles
                                    )
                                })
                                .map_err(|e| capitalize(&crate::i18n::tr(&e.to_string()))),
                        };
                        self.plan_preview = None;
                        self.hover_key = None;
                        let cue = if msg.is_ok() { Cue::Order } else { Cue::Deny };
                        self.cues.push((cue, None));
                        match msg {
                            Ok(m) | Err(m) => self.toast(m),
                        }
                        return;
                    }
                    // Tıklanan kare saldırının odağı olur: cephe oraya doğru ilerler.
                    match game.attack_toward(game.human, owner, ratio, Some(tile)) {
                        Err(ActionError::NoBorder) => {
                            game.launch_transport(game.human, tile, ratio).map(|id| {
                                rec(
                                    &mut self.replay,
                                    game.tick,
                                    Command::Transport { tile, ratio },
                                );
                                self.selected_ship = Some(id);
                                self.cues.push((Cue::Launch, Some(tile)));
                            })
                        }
                        Ok(()) => {
                            rec(
                                &mut self.replay,
                                game.tick,
                                Command::Attack {
                                    target: owner,
                                    ratio,
                                    focus: Some(tile),
                                },
                            );
                            self.cues.push((Cue::Order, None));
                            Ok(())
                        }
                        other => other,
                    }
                }
            },
        };
        if let Err(e) = result {
            self.cues.push((Cue::Deny, None));
            self.toast(capitalize(&crate::i18n::tr(&e.to_string())));
        }
    }

    /// Plan seçimi ve fare altındaki karenin plan provası (HUD'a).
    fn plan_hud(&mut self, ui: &AppWindow) {
        let hud = ui.global::<Hud>();
        self.plan = Plan::ALL[hud.get_plan().clamp(0, 2) as usize];
        self.zone_size = hud.get_zone_size().clamp(0, 2) as u8;
        let active = self.plan != Plan::Spread
            && self.tool.is_none()
            && !self.pointer.dragged
            && self
                .game
                .as_ref()
                .is_some_and(|g| g.phase == GamePhase::Playing);
        let hover = if active {
            self.tile_at(self.pointer.pos)
        } else {
            None
        };
        let Some(game) = self.game.as_ref() else {
            hud.set_preview_show(false);
            return;
        };
        let Some(tile) =
            hover.filter(|&t| game.is_conquerable(t) && game.owner_at(t) != Some(game.human))
        else {
            self.hover_key = None;
            hud.set_preview_show(false);
            return;
        };
        let owner = game.owner_at(tile);
        let radius = zone_radius(self.zone_size);
        let key = (tile, self.plan, self.zone_size);
        if self.hover_key != Some(key) {
            self.hover_key = Some(key);
            self.hover_since = Instant::now();
        }
        let fresh = self.plan_preview.as_ref().is_some_and(|p| {
            p.key == key && p.target == owner && p.at.elapsed() < Duration::from_secs(1)
        });
        // Prova oyunun kopyasında oynanır; fare duraksayınca, saniyede bir.
        if !fresh && self.hover_since.elapsed() >= Duration::from_millis(180) {
            let est = game.estimate_plan(game.human, owner, self.plan, tile, radius);
            self.plan_preview = Some(PlanPreview {
                key,
                target: owner,
                est,
                at: Instant::now(),
            });
        }
        let game = self.game.as_ref().unwrap();
        let scale = self.scale.max(0.5);
        let ppt = self.camera.pixels_per_tile / scale;
        let world = |t: u32| Vec2::new(game.map.x(t) as f32, game.map.y(t) as f32) + 0.5;
        let at = self.camera.world_to_screen(world(tile)) / scale;
        let r = match self.plan {
            Plan::Zone => radius as f32 + 0.5,
            _ => 3.5,
        } * ppt;
        let origin = game
            .plan_zone(game.human, self.plan, tile, radius)
            .map(|z| self.camera.world_to_screen(world(z.origin)) / scale)
            .unwrap_or(at);
        let preview = self
            .plan_preview
            .as_ref()
            .filter(|p| p.key == key && p.target == owner);
        let (text, state) = match preview.map(|p| p.est) {
            None => (tr!("Prova"), 0),
            Some(None) => (tr!("Sınır yok").to_string(), 2),
            Some(Some(e)) if !e.reaches => (tr!("Ulaşılamıyor").to_string(), 2),
            Some(Some(e)) if !e.affordable => (tr!("Yetmez, {} gerekli", fmt(e.troops)), 2),
            Some(Some(e)) => (tr!("{} asker, {} kare", fmt(e.troops), e.tiles), 1),
        };
        hud.set_preview_show(true);
        hud.set_preview_x(at.x);
        hud.set_preview_y(at.y);
        hud.set_preview_r(r.max(8.0));
        hud.set_preview_line(
            format!(
                "M {:.1} {:.1} L {:.1} {:.1}",
                origin.x, origin.y, at.x, at.y
            )
            .into(),
        );
        hud.set_preview_text(text.into());
        hud.set_preview_state(state);
    }

    fn retreat_selected_ship(&mut self) {
        if self.playback.is_some() {
            return;
        }
        let Some(ship_id) = self.selected_ship else {
            return;
        };
        let Some(game) = self.game.as_mut() else {
            return;
        };
        match game.retreat_ship(game.human, ship_id) {
            Ok(()) => {
                rec(
                    &mut self.replay,
                    game.tick,
                    Command::Retreat { ship: ship_id },
                );
                self.toast(tr!("Taşıma gemisi geri çekiliyor"))
            }
            Err(e) => self.toast(capitalize(&crate::i18n::tr(&e.to_string()))),
        }
    }

    /// Ayarları arayüze yazar.
    fn push_settings(s: &Settings, hud: &Hud) {
        hud.set_opt_music_on(s.music_on);
        hud.set_opt_music_volume(s.music_volume);
        hud.set_opt_sfx_on(s.sfx_on);
        hud.set_opt_sfx_volume(s.sfx_volume);
        hud.set_opt_relief(s.relief);
        hud.set_opt_fill(s.fill);
        hud.set_opt_contours(s.contours);
        hud.set_opt_grid(s.grid);
        hud.set_opt_rivers(s.rivers_visible);
        hud.set_opt_labels(s.show_labels);
        hud.set_opt_sites(s.show_sites);
        hud.set_opt_fullscreen(s.fullscreen);
        hud.set_opt_motion(s.motion as i32);
        hud.set_opt_colorblind(s.colorblind);
        hud.set_opt_ui_scale(s.ui_scale as i32);
        hud.set_opt_language(s.language as i32);
        hud.set_opt_autosave(s.autosave as i32);
        hud.set_opt_start_ratio(s.start_ratio);
        hud.set_opt_river_density(s.river_density as i32);
        hud.set_opt_supply(s.supply as i32);
        hud.set_opt_site_density(s.site_density as i32);
        hud.set_opt_win(s.win as i32);
        hud.set_opt_diplomacy(s.diplomacy);
        hud.set_opt_teams(s.teams as i32);
        hud.set_opt_coalition(s.coalition);
        hud.set_opt_alliance_len(s.alliance_len as i32);
        hud.set_opt_betrayal(s.betrayal as i32);
        hud.set_opt_nukes(s.nukes);
    }

    /// Arayüzdeki ayarları okur, uygular ve dosyaya yazar.
    fn settings_changed(&mut self, ui: &AppWindow) {
        let hud = ui.global::<Hud>();
        let before = self.settings.clone();
        self.settings = Settings {
            music_on: hud.get_opt_music_on(),
            music_volume: hud.get_opt_music_volume(),
            sfx_on: hud.get_opt_sfx_on(),
            sfx_volume: hud.get_opt_sfx_volume(),
            relief: hud.get_opt_relief(),
            fill: hud.get_opt_fill(),
            contours: hud.get_opt_contours(),
            grid: hud.get_opt_grid(),
            rivers_visible: hud.get_opt_rivers(),
            show_labels: hud.get_opt_labels(),
            show_sites: hud.get_opt_sites(),
            fullscreen: hud.get_opt_fullscreen(),
            motion: hud.get_opt_motion().clamp(0, 2) as u8,
            colorblind: hud.get_opt_colorblind(),
            ui_scale: hud.get_opt_ui_scale().clamp(0, 4) as u8,
            language: hud.get_opt_language().clamp(0, 1) as u8,
            autosave: hud.get_opt_autosave().clamp(0, 3) as u8,
            start_ratio: hud.get_opt_start_ratio(),
            river_density: hud.get_opt_river_density().clamp(0, 3) as u8,
            supply: hud.get_opt_supply().clamp(0, 3) as u8,
            site_density: hud.get_opt_site_density().clamp(0, 2) as u8,
            win: hud.get_opt_win().clamp(0, 3) as u8,
            diplomacy: hud.get_opt_diplomacy(),
            teams: hud.get_opt_teams().clamp(0, 3) as u8,
            coalition: hud.get_opt_coalition(),
            alliance_len: hud.get_opt_alliance_len().clamp(0, 2) as u8,
            betrayal: hud.get_opt_betrayal().clamp(0, 2) as u8,
            nukes: hud.get_opt_nukes(),
        };
        self.apply_settings(ui);
        if self.settings.colorblind != before.colorblind
            && let Some(g) = self.game.as_mut()
        {
            g.recolor(self.settings.colorblind);
            self.map_dirty = true;
            self.labels_at = Instant::now() - Duration::from_secs(1);
        }
        // Dil: Rust tarafındaki kalıcı metinleri de yenile.
        if self.settings.language != before.language && self.game.is_none() {
            hud.set_preview_caption(preview_caption(self).into());
        }
        // Nehir yoğunluğu haritayı değiştirir: menüdeki önizlemeyi yenile.
        if self.settings.river_density != before.river_density && self.game.is_none() {
            self.regenerate_preview(hud.get_map_size() as usize);
            hud.set_preview_caption(preview_caption(self).into());
        }
        if let Err(e) = self.settings.save() {
            self.toast(tr!("Ayarlar yazılamadı: {}", e));
        }
    }

    /// Ses ve pencere ayarlarını uygular; görüntü ayarları her karede okunur.
    fn apply_settings(&mut self, ui: &AppWindow) {
        let s = self.settings.clone();
        if crate::i18n::language() != s.language || !self.language_set {
            crate::i18n::set_language(s.language);
            self.language_set = true;
        }
        if let Some(m) = self.music.as_mut() {
            m.set_volume(s.music_volume);
            if m.enabled() != s.music_on {
                m.set_enabled(s.music_on);
            }
        }
        if let Some(fx) = self.sfx.as_mut() {
            fx.set_volume(s.sfx_volume);
            fx.set_enabled(s.sfx_on);
        }
        if ui.window().is_fullscreen() != s.fullscreen {
            ui.window().set_fullscreen(s.fullscreen);
        }
    }

    /// Arayüz ölçeğini sistem ölçeğinin üstüne uygular. Pencere başka bir
    /// ekrana geçip sistem ölçeği değişirse yeni taban oradan okunur.
    fn apply_ui_scale(&mut self, ui: &AppWindow) {
        let cur = ui.window().scale_factor();
        if (cur - self.set_scale).abs() > 1e-3 {
            self.os_scale = cur;
        }
        let want = self.os_scale * self.settings.ui_scale_factor();
        if (cur - want).abs() > 1e-3 {
            ui.window()
                .dispatch_event(slint::platform::WindowEvent::ScaleFactorChanged {
                    scale_factor: want,
                });
        }
        self.set_scale = want;
    }

    fn save(&mut self) {
        let Some(game) = &self.game else { return };
        let path = save_path();
        let res = (|| -> anyhow::Result<()> {
            if let Some(dir) = path.parent() {
                std::fs::create_dir_all(dir)?;
            }
            std::fs::write(&path, ron::ser::to_string(game)?)?;
            match &self.replay {
                Some(r) => std::fs::write(save_replay_path(), ron::ser::to_string(r)?)?,
                None => {
                    let _ = std::fs::remove_file(save_replay_path());
                }
            }
            Ok(())
        })();
        match res {
            Ok(()) => self.toast(tr!("Oyun kaydedildi")),
            Err(e) => self.toast(tr!("Kayıt başarısız: {}", e)),
        }
    }

    fn load(&mut self, ui: &AppWindow) {
        let Ok(text) = std::fs::read_to_string(save_path()) else {
            self.toast(tr!("Kayıt bulunamadı"));
            return;
        };
        match ron::from_str::<Game>(&text) {
            Ok(game) => {
                self.write_replay();
                // Kayıtla birlikte yazılmış tekrar varsa kayıt oradan sürer.
                self.replay = std::fs::read_to_string(save_replay_path())
                    .ok()
                    .and_then(|t| ron::from_str::<Replay>(&t).ok())
                    .filter(|r| {
                        r.last_tick() <= game.tick
                            && r.start.map.len() == game.map.len()
                            && r.start.players().len() == game.players().len()
                    });
                self.playback = None;
                self.enter(game, ui);
                self.toast(tr!("Kayıt yüklendi"));
            }
            Err(e) => self.toast(tr!("Kayıt okunamadı: {}", e)),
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
        let blocked =
            self.paused || hud.get_pause_menu() || hud.get_help() || hud.get_settings_open();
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
            if let Some(c) = self.playback.as_mut()
                && !c.apply_pending(game)
            {
                self.toast = Some((
                    tr!("Tekrar ayrıştı: kayıttaki bir komut uygulanamadı"),
                    Instant::now(),
                ));
            }
            let report = game.tick();
            pwg_ai::think(game);
            if let Some(id) = report.eliminated
                && id != game.human
                && let Some(p) = game.player(id)
            {
                self.toast = Some((tr!("{} haritadan silindi", p.name), Instant::now()));
                self.cues.push((Cue::Eliminated, None));
            }
            for e in game.take_events() {
                if let Some(c) = event_cue(game.human, e) {
                    self.cues.push(c);
                }
                if let DiploEvent::NukeHit { at, kind, .. } = e {
                    self.blasts.push(Blast {
                        tile: at,
                        kind,
                        at: Instant::now(),
                    });
                }
                if let Some(msg) = diplo::event_message(game, e) {
                    self.toast = Some((msg, Instant::now()));
                }
            }
            if game.has_fallout() || self.fallout_shown {
                self.fallout_dirty = true;
            }
        }
        if n == 8 {
            self.acc = Duration::ZERO;
        }
        if let Some(secs) = self.settings.autosave_secs()
            && game.phase == GamePhase::Playing
            && self.autosave_at.elapsed() >= Duration::from_secs(secs)
        {
            self.autosave_at = Instant::now();
            self.save();
            self.toast(tr!("Otomatik kaydedildi"));
        }
        if n > 0 {
            self.owners_dirty = true;
        }
    }

    fn render(&mut self, ui: &AppWindow) {
        let size = ui.window().size();
        let viewport = Vec2::new(size.width as f32, size.height as f32);
        // Pencere boyu değişince görünen dikey alan korunur: büyüyen pencere
        // haritayı küçültmez, yalnız yakınlaştırır.
        let old = self.camera.viewport;
        if self.game.is_some() && old.y > 1.0 && viewport.y > 1.0 && old != viewport {
            let k = viewport.y / old.y;
            self.camera.pixels_per_tile *= k;
            if let Some((c, ppt)) = self.cam_goal {
                self.cam_goal = Some((c, ppt * k));
            }
        }
        self.camera.viewport = viewport;
        if std::mem::take(&mut self.focus_pending)
            && let Some(g) = self.game.take()
        {
            self.focus_empire(&g);
            self.game = Some(g);
        }
        let Some(renderer) = self.renderer.as_mut() else {
            return;
        };
        renderer.options = self.settings.render_options();
        renderer.time = (self.clock.elapsed().as_secs_f64() % 3600.0) as f32;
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
            self.fallout_dirty = true;
        }
        let (hover, me) = match &self.game {
            Some(g) => {
                if self.fallout_dirty {
                    renderer.upload_fallout(&g.fallout_bytes());
                    self.fallout_shown = g.has_fallout();
                    self.fallout_dirty = false;
                }
                if self.owners_dirty {
                    renderer.upload_owners(g.owner_list());
                    if self.settings.motion >= 1 {
                        renderer.upload_changes(g.change_stamps());
                    }
                    self.owners_dirty = false;
                }
                let step = g.rules.ms_per_tick().max(1) as f32;
                let frac = (self.acc.as_millis() as f32 / step).min(1.0);
                renderer.tick_stamp = Game::stamp(g.tick) as f32 + frac;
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
        hud.set_build_mode(Tool::code(self.tool));
        hud.set_radial_open(self.radial.is_some());
        if let Some(r) = &self.radial {
            hud.set_radial_x(r.px.x / scale);
            hud.set_radial_y(r.px.y / scale);
            hud.set_radial_title(r.title.as_str().into());
            hud.set_radial_color(r.color);
            hud.set_radial_codes(ModelRc::new(VecModel::from(r.codes.clone())));
        }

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
        diplo::sync_economy(&hud, game);
        self.diplo_target = diplo::sync(&hud, game, self.diplo_target);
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
        // Stratejik silahlar.
        let nukes_on = game.rules.nukes;
        let silo_cost = Buildable::MissileSilo.gold_cost(me.built_silos);
        let sam_cost = Buildable::SamLauncher.gold_cost(me.built_sams);
        let ready = game.ready_silos(game.human);
        hud.set_nukes_on(nukes_on);
        hud.set_silo_cost(fmt(silo_cost).into());
        hud.set_sam_cost(fmt(sam_cost).into());
        hud.set_silo_ok(
            nukes_on && playing && me.gold >= silo_cost && me.built_silos < game.rules.max_silos,
        );
        hud.set_sam_ok(
            nukes_on && playing && me.gold >= sam_cost && me.built_sams < game.rules.max_sams,
        );
        hud.set_silos_ready(ready as i32);
        hud.set_silos(game.unit_count(game.human, UnitKind::MissileSilo) as i32);
        hud.set_sams(game.unit_count(game.human, UnitKind::SamLauncher) as i32);
        let nuke_ok = |k: NukeKind| nukes_on && playing && ready > 0 && me.gold >= k.cost();
        hud.set_atom_ok(nuke_ok(NukeKind::Atom));
        hud.set_hydrogen_ok(nuke_ok(NukeKind::Hydrogen));
        hud.set_mirv_ok(nuke_ok(NukeKind::Mirv));

        // Liderler: ilk 8 ve oyuncu.
        let mut order: Vec<_> = game.players().iter().filter(|p| p.alive).collect();
        order.sort_by_key(|p| std::cmp::Reverse(p.tiles));
        let rows: Vec<BoardRow> = order
            .iter()
            .enumerate()
            .filter(|(i, p)| *i < 8 || p.id == game.human)
            .map(|(i, p)| BoardRow {
                id: p.id as i32,
                ally: game.allied(game.human, p.id),
                teammate: game.same_team(game.human, p.id),
                traitor: game.is_traitor(p.id),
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
        let show_labels = self.settings.show_labels;
        let labels: Vec<MapLabel> = self
            .labels
            .iter()
            .filter(|_| show_labels)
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
                        UnitKind::MissileSilo => 3,
                        UnitKind::SamLauncher => 4,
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
        let show_sites = self.settings.show_sites;
        let sites: Vec<SiteMarker> = game
            .sites()
            .iter()
            .filter(|_| show_sites)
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

        // Saldırı okları: cephenin ortasında, ilerleme yönünde üç köşeli ok.
        // Kendi saldırıların açık kâğıt rengi, sana gelenler sinyal rengi.
        let t = self.clock.elapsed().as_secs_f32();
        let phase = if self.settings.motion >= 2 {
            (t * 1.1).fract()
        } else {
            0.5
        };
        let mut chevrons = Vec::new();
        // Okların aralığı ekranda ~120 px: uzaktan bakınca az, yakında sık ok.
        let cell = ((120.0 * scale / self.camera.pixels_per_tile).round() as u32).clamp(6, 400);
        for a in game.attacks() {
            let threat = a.target == Some(game.human) && a.attacker != game.human;
            if a.attacker != game.human && !threat {
                continue;
            }
            let arrows = a.front_arrows(game, cell);
            for fa in arrows.iter().filter(|f| f.tiles >= 3).take(12) {
                let dir = Vec2::new(fa.dx, fa.dy);
                let at = self.camera.world_to_screen(Vec2::new(fa.x, fa.y)) / scale;
                if at.x < -40.0 || at.y < -40.0 || at.x > vp.x + 40.0 || at.y > vp.y + 40.0 {
                    continue;
                }
                let side = Vec2::new(-dir.y, dir.x);
                for i in 0..3 {
                    let u = (i as f32 + phase) / 3.0;
                    // Oklar cephenin biraz gerisinden çizgiyi aşarak akar.
                    let c = at + dir * ((u - 0.65) * 40.0);
                    // Yerel 32 px kutuda köşeli ok.
                    let o = Vec2::splat(16.0);
                    let tip = o + dir * 4.5;
                    let w1 = o - dir * 4.5 + side * 9.0;
                    let w2 = o - dir * 4.5 - side * 9.0;
                    chevrons.push(Chevron {
                        x: c.x - 16.0,
                        y: c.y - 16.0,
                        commands: format!(
                            "M {:.1} {:.1} L {:.1} {:.1} L {:.1} {:.1}",
                            w1.x, w1.y, tip.x, tip.y, w2.x, w2.y
                        )
                        .into(),
                        opacity: (u * std::f32::consts::PI).sin().clamp(0.0, 1.0),
                        threat,
                    });
                }
            }
        }

        hud.set_chevrons(ModelRc::new(VecModel::from(chevrons)));

        // Stratejik nokta el değiştirince genişleyen halka.
        let owners: Vec<Option<PlayerId>> = game
            .sites()
            .iter()
            .map(|st| game.owner_at(st.tile))
            .collect();
        if self.site_owners.len() == owners.len() {
            for (i, (&now, &before)) in owners.iter().zip(&self.site_owners).enumerate() {
                if now == before {
                    continue;
                }
                let tile = game.sites()[i].tile;
                if now == Some(game.human) {
                    self.cues.push((Cue::SiteWon, Some(tile)));
                } else if before == Some(game.human) {
                    self.cues.push((Cue::SiteLost, Some(tile)));
                }
                if self.settings.motion >= 1 {
                    let c = now
                        .and_then(|o| game.player(o))
                        .map_or(Color::from_rgb_u8(0xf2, 0xed, 0xe2), |p| color(p.color));
                    self.rings.push((game.sites()[i].tile, Instant::now(), c));
                }
            }
        }
        self.site_owners = owners;
        const RING: f32 = 0.9;
        self.rings.retain(|r| r.1.elapsed().as_secs_f32() < RING);
        let rings: Vec<Ring> = self
            .rings
            .iter()
            .map(|&(tile, start, c)| {
                let e = (start.elapsed().as_secs_f32() / RING).min(1.0);
                let ease = 1.0 - (1.0 - e).powi(3);
                let world = Vec2::new(game.map.x(tile) as f32, game.map.y(tile) as f32) + 0.5;
                let at = self.camera.world_to_screen(world) / scale;
                Ring {
                    x: at.x,
                    y: at.y,
                    size: 14.0 + 52.0 * ease,
                    opacity: (1.0 - e).powf(1.5),
                    color: c,
                }
            })
            .collect();
        hud.set_rings(ModelRc::new(VecModel::from(rings)));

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
                } else if s.is_trade() {
                    ship_base * 0.8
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
                    trade: s.is_trade(),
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

        // Nükleer yörüngeler ve patlama halkaları.
        let to_px = |w: Vec2| self.camera.world_to_screen(w) / scale;
        let tile_px = |t: u32| {
            to_px(Vec2::new(
                game.map.x(t) as f32 + 0.5,
                game.map.y(t) as f32 + 0.5,
            ))
        };
        let px_per_tile = self.camera.pixels_per_tile / scale;
        let nukes: Vec<NukeMarker> = game
            .nukes()
            .iter()
            .filter_map(|n| {
                let p0 = to_px(Vec2::new(n.from.0, n.from.1));
                let p1 = tile_px(n.target);
                // Yay: tepe noktası yolun ortasında, uzunluğun ~%30'u kadar
                // yukarıda (ikinci derece Bézier'in denetim noktası iki katı).
                let peak = ((p1 - p0).length() * 0.3).max(6.0 * px_per_tile);
                let c = (p0 + p1) * 0.5 - Vec2::new(0.0, peak * 2.0);
                let t = n.progress(game.tick);
                let head = p0 * (1.0 - t) * (1.0 - t) + c * 2.0 * (1.0 - t) * t + p1 * t * t;
                let pad = 6.0;
                let lo = p0.min(p1).min(c) - pad;
                let hi = p0.max(p1).max(c) + pad;
                let size = hi - lo;
                if hi.x < 0.0 || hi.y < 0.0 || lo.x > vp.x || lo.y > vp.y {
                    return None;
                }
                let r = |v: Vec2| v - lo;
                let (a, cc, b) = (r(p0), r(c), r(p1));
                let (inner, outer) = match n.kind {
                    NukeKind::Mirv => (0.0, 0.0),
                    k => k.radii(),
                };
                Some(NukeMarker {
                    x: lo.x,
                    y: lo.y,
                    w: size.x,
                    h: size.y,
                    arc: format!(
                        "M {:.1} {:.1} Q {:.1} {:.1} {:.1} {:.1}",
                        a.x, a.y, cc.x, cc.y, b.x, b.y
                    )
                    .into(),
                    hx: head.x,
                    hy: head.y,
                    tx: p1.x,
                    ty: p1.y,
                    r_in: inner * px_per_tile,
                    r_out: outer * px_per_tile,
                    color: color(game.player(n.owner)?.color),
                    threat: n.target_owner == Some(game.human),
                    small: n.kind == NukeKind::Warhead || n.kind == NukeKind::Mirv,
                })
            })
            .collect();
        hud.set_nukes(ModelRc::new(VecModel::from(nukes)));
        const BLAST_SECS: f32 = 1.6;
        self.blasts
            .retain(|b| b.at.elapsed().as_secs_f32() < BLAST_SECS);
        let blasts: Vec<BlastMarker> = self
            .blasts
            .iter()
            .map(|b| {
                let at = tile_px(b.tile);
                let (inner, outer) = b.kind.radii();
                BlastMarker {
                    x: at.x,
                    y: at.y,
                    r_in: inner * px_per_tile,
                    r_out: outer * px_per_tile,
                    k: (b.at.elapsed().as_secs_f32() / BLAST_SECS).min(1.0),
                }
            })
            .collect();
        hud.set_blasts(ModelRc::new(VecModel::from(blasts)));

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
                    tr!("Savaş gemisi")
                } else if ship.is_trade() {
                    tr!("Ticaret gemisi")
                } else {
                    tr!("Taşıma gemisi")
                }
                .into(),
            );
            hud.set_ship_owner(
                owner_p
                    .map_or_else(|| tr!("Bilinmiyor"), |p| p.name.clone())
                    .into(),
            );
            hud.set_ship_color(color(owner_p.map_or(0xffffff, |p| p.color)));
            hud.set_ship_hp(format!("{:.0} / {:.0}", ship.hp.max(0.0), ship.max_hp).into());
            hud.set_ship_hp_frac((ship.hp / ship.max_hp.max(1.0)).clamp(0.0, 1.0));
            let meta = if ship.is_warship() {
                let vet = ship.veterancy();
                let stars = "★".repeat(vet as usize);
                tr!(
                    "{}{}, {} batırma, menzil {}, hasar {}",
                    crate::i18n::tr(Ship::veterancy_title(vet)),
                    if stars.is_empty() {
                        String::new()
                    } else {
                        format!(" {stars}")
                    },
                    ship.kills(),
                    format!("{:.0}", ship.effective_range(&game.rules)),
                    format!("{:.0}", ship.effective_damage(&game.rules))
                )
            } else if ship.is_trade() {
                trade_meta(game, ship)
            } else {
                let status = if ship.is_retreating() {
                    tr!("Geri çekiliyor")
                } else {
                    tr!("Çıkarma seferinde")
                };
                tr!("{} asker, {}", fmt(ship.troops()), status.to_lowercase())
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
                tr!("Savaş gemisi ({})", owner_p.map_or("", |p| p.name.as_str()))
            } else if s.is_trade() {
                tr!(
                    "Ticaret gemisi ({})",
                    owner_p.map_or("", |p| p.name.as_str())
                )
            } else {
                tr!(
                    "Taşıma gemisi ({})",
                    owner_p.map_or("", |p| p.name.as_str())
                )
            };
            let detail = if s.is_warship() {
                tr!(
                    "{}/{} can, {}, {} batırma",
                    format!("{:.0}", s.hp.max(0.0)),
                    format!("{:.0}", s.max_hp),
                    crate::i18n::tr(Ship::veterancy_title(s.veterancy())),
                    s.kills()
                )
            } else if s.is_trade() {
                trade_meta(game, s)
            } else {
                tr!(
                    "{} asker, {}/{} can{}",
                    fmt(s.troops()),
                    format!("{:.0}", s.hp.max(0.0)),
                    format!("{:.0}", s.max_hp),
                    if s.is_retreating() {
                        tr!(", geri çekiliyor")
                    } else {
                        String::new()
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
                    Terrain::Highland => tr!("Yayla"),
                    Terrain::Mountain => tr!("Dağ"),
                    Terrain::Impassable => tr!("Geçilmez zirve"),
                    _ => tr!("Ova"),
                };
                let terrain = if game.map.is_impassable(t) {
                    terrain_name.to_string()
                } else {
                    tr!("{} {}", terrain_name, game.map.magnitude(t))
                };
                let structure = game.unit_at(t).map(|u| match u.kind {
                    UnitKind::City => tr!(", şehir"),
                    UnitKind::DefensePost => tr!(", savunma noktası"),
                    UnitKind::Port => tr!(", liman"),
                    UnitKind::MissileSilo => tr!(", füze silosu"),
                    UnitKind::SamLauncher => tr!(", SAM rampası"),
                });
                let site = game.site_at(t).map(|st| match st.kind {
                    SiteKind::Mine => tr!(
                        ", altın madeni (+{} altın/sn)",
                        format!(
                            "{:.0}",
                            game.rules.mine_gold_per_tick * game.rules.tick_hz as f64
                        )
                    ),
                    SiteKind::Fort => tr!(", kale ({} kare savunma)", game.rules.fort_range),
                    SiteKind::Town => tr!(
                        ", kasaba (+{} asker sınırı)",
                        fmt(game.rules.town_troop_cap)
                    ),
                });
                let river = if game.map.is_river(t) {
                    tr!(
                        ", nehir (+{} altın/sn)",
                        format!(
                            "{:.0}",
                            game.rules.river_gold_per_tile * game.rules.tick_hz as f64
                        )
                    )
                } else {
                    String::new()
                };
                let terrain = tr!("{}{}{}", terrain, river, site.unwrap_or_default());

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
                        parts.push(tr!("yokuş yukarı ×{} kayıp", format!("{:.1}", slope)));
                    } else if slope < 0.99 {
                        parts.push(tr!("yokuş aşağı ×{} kayıp", format!("{:.2}", slope)));
                    }
                    if let Some(o) = game.owner_at(t)
                        && game.is_traitor(o)
                    {
                        parts.push(crate::i18n::decimal(tr!(
                            "hain, ×{} kayıp",
                            game.rules.traitor_defense_mult
                        )));
                    } else if def > 1.01 {
                        parts.push(tr!("tahkimat ×{} kayıp", format!("{:.0}", def)));
                    }
                    if game.map.is_river(t) {
                        parts.push(tr!(
                            "nehir geçişi ×{} kayıp, ×{} süre",
                            format!("{:.1}", game.rules.river_loss_mult),
                            format!("{:.0}", game.rules.river_speed_mult)
                        ));
                    }
                    if let Some((depth, f)) = game
                        .owner_at(t)
                        .and_then(|o| game.supply_status(game.human, o))
                        && game.rules.supply_range > 0
                    {
                        if f > 1.01 {
                            parts.push(tr!("ikmal {} kare, ×{} kayıp", depth, format!("{:.1}", f)));
                        } else {
                            parts.push(tr!("ikmal {}/{} kare", depth, game.rules.supply_range));
                        }
                    }
                    if game.owner_at(t).is_some_and(|o| game.allied(game.human, o)) {
                        tr!("Müttefikin: saldıramazsın. Sağ tık diplomasi.").to_string()
                    } else if parts.is_empty() {
                        String::new()
                    } else {
                        tr!("Saldırırsan: {}", parts.join(", "))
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
                            tr!(
                                "{} asker, {} toprak, {}{}",
                                fmt(p.troops),
                                pct(p.tiles as f64 / land),
                                terrain,
                                structure.clone().unwrap_or_default()
                            )
                            .into(),
                        );
                    }
                    None => {
                        hud.set_hover_title(tr!("Tarafsız toprak").into());
                        hud.set_hover_color(Color::from_rgb_u8(0x8a, 0x8f, 0x70));
                        hud.set_hover_detail(terrain.into());
                    }
                }
            }
        }

        // Küçük harita ve görünüm çerçevesi.
        if self.minimap_at.elapsed() > Duration::from_millis(500) {
            self.minimap_at = Instant::now();
            let (px, w, h) = pwg_render::minimap_rgba(game, 464);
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
                // Ortak zaferde koalisyonun öteki üyeleri (adlar virgülle).
                let partners = |except: PlayerId| -> String {
                    game.winners()
                        .iter()
                        .filter(|&&p| p != except)
                        .filter_map(|&p| game.player(p))
                        .map(|p| p.name.clone())
                        .collect::<Vec<_>>()
                        .join(", ")
                };
                let joint = game.winners().len() > 1;
                Some(match winner {
                    Some(_) if joint && game.winners().contains(&game.human) => (
                        1,
                        tr!(
                            "{} içinde birlikte kazandınız. Ortakların: {}.",
                            clock(game.tick),
                            partners(game.human)
                        ),
                    ),
                    Some(w) if w.id == game.human => (
                        1,
                        tr!(
                            "Kara karelerinin %{}'ini {} içinde aldın.",
                            format!("{:.0}", game.rules.win_land_ratio * 100.0),
                            clock(game.tick)
                        ),
                    ),
                    Some(w) if joint => {
                        (2, tr!("Koalisyon kazandı: {}, {}.", w.name, partners(w.id)))
                    }
                    Some(w) => (2, tr!("{} dünyayı ele geçirdi.", w.name)),
                    None => (2, tr!("Oyun bitti.")),
                })
            } else if !me.alive {
                Some((
                    2,
                    tr!(
                        "{} sonra son toprağın da düştü. Savaş sensiz sürüyor.",
                        clock(game.tick)
                    ),
                ))
            } else {
                None
            };
            if let Some((kind, detail)) = outcome {
                self.cues
                    .push((if kind == 1 { Cue::Victory } else { Cue::Defeat }, None));
                self.outcome_shown = true;
                self.tool = None;
                self.selected_ship = None;
                hud.set_outcome(kind);
                hud.set_outcome_detail(detail.into());
                hud.set_outcome_dismissed(false);
            }
        }
    }

    /// Sağ tıklanan karenin komuta halkası: kendi toprağında inşa, düşmanda
    /// diplomasi, saldırı ve nükleer, tarafsızda saldırı, suda donanma.
    fn open_radial(&mut self, px: Vec2) {
        self.radial = None;
        if self.playback.is_some() {
            return;
        }
        let Some(game) = self.game.as_ref() else {
            return;
        };
        if game.phase != GamePhase::Playing {
            return;
        }
        let Some(tile) = self.tile_at(px) else { return };
        let owner = game.owner_at(tile);
        let nukes = game.rules.nukes;
        let mut codes = Vec::new();
        let (title, rgb) = if !game.map.is_land(tile) {
            codes.push(Tool::code(Some(Tool::Warship)));
            (tr!("Deniz").to_string(), 0x4a7fa8)
        } else if owner == Some(game.human) {
            for t in [Tool::City, Tool::DefensePost, Tool::Port] {
                codes.push(Tool::code(Some(t)));
            }
            if nukes {
                codes.push(Tool::code(Some(Tool::Silo)));
                codes.push(Tool::code(Some(Tool::Sam)));
            }
            (game.human().name.clone(), game.human().color)
        } else {
            let p = owner.and_then(|o| game.player(o));
            if p.is_some() {
                codes.push(RADIAL_DIPLO);
            }
            if game.is_conquerable(tile) {
                codes.push(RADIAL_ATTACK);
            }
            codes.push(Tool::code(Some(Tool::Transport)));
            if nukes && p.is_some() {
                for k in [NukeKind::Atom, NukeKind::Hydrogen, NukeKind::Mirv] {
                    codes.push(Tool::code(Some(Tool::Nuke(k))));
                }
            }
            match p {
                Some(p) => (p.name.clone(), p.color),
                None => (tr!("Tarafsız toprak").to_string(), 0xddd5c1),
            }
        };
        self.radial = Some(Radial {
            px,
            owner,
            codes,
            title,
            color: color(rgb),
        });
    }

    /// Halkadan seçilen komut: araç o karede hemen kullanılır.
    fn radial_pick(&mut self, code: i32, ratio: f64) {
        let Some(r) = self.radial.take() else { return };
        match code {
            RADIAL_DIPLO => {
                self.selected_ship = None;
                self.diplo_target = r.owner;
            }
            RADIAL_ATTACK => {
                let tool = self.tool.take();
                self.click(r.px, ratio);
                self.tool = tool;
            }
            _ => {
                let Some(tool) = Tool::from_code(code) else {
                    return;
                };
                // Araç o karede bir kez kullanılır, sonra bırakılır.
                self.tool = Some(tool);
                self.click(r.px, ratio);
                self.tool = None;
            }
        }
    }

    fn pointer(&mut self, kind: i32, button: i32, px: Vec2, ratio: f64) {
        // 3: imleç haritadan çıktı. Sürükleme sürüyorsa bırakma gelene kadar bekle.
        if kind == 3 {
            if self.pointer.down.is_none() {
                self.pointer.pos = Vec2::splat(-1.0e6);
            }
            return;
        }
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
                        self.cam_goal = None;
                        self.zoom_goal = None;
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
                            && self.playback.is_none()
                            && let Some(tile) = self.tile_at(px)
                            && let Some(game) = self.game.as_mut()
                            && game
                                .ship(sid)
                                .is_some_and(|s| s.owner == game.human && s.is_warship())
                        {
                            match game.move_warship(game.human, sid, tile) {
                                Ok(()) => {
                                    rec(
                                        &mut self.replay,
                                        game.tick,
                                        Command::MoveWarship {
                                            ship: sid,
                                            water: tile,
                                        },
                                    );
                                    self.toast(tr!("Devriye noktası taşındı"))
                                }
                                Err(e) => self.toast(capitalize(&crate::i18n::tr(&e.to_string()))),
                            }
                        } else {
                            self.selected_ship = None;
                            self.open_radial(px);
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
    i18n::decimal(s)
}

fn pct(f: f64) -> String {
    tr!("%{}", i18n::decimal(format!("{:.1}", f * 100.0)))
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

fn data_dir() -> PathBuf {
    paths::data_dir()
}

/// Son oynanan oyunun tekrarı.
fn replay_path() -> PathBuf {
    data_dir().join("last-replay.ron")
}

/// Kayıtla birlikte yazılan tekrar: yüklenen oyun kaydı sürdürür.
fn save_replay_path() -> PathBuf {
    data_dir().join("save-replay.ron")
}

fn save_path() -> PathBuf {
    data_dir().join("save.ron")
}

fn key(state: &mut State, ui: &AppWindow, text: &str) -> bool {
    use slint::platform::Key;
    let is = |k: Key| text == SharedString::from(k).as_str();
    let hud = ui.global::<Hud>();
    let playing = hud.get_screen() == 1;

    if is(Key::F11) {
        let w = ui.window();
        w.set_fullscreen(!w.is_fullscreen());
        state.settings.fullscreen = w.is_fullscreen();
        hud.set_opt_fullscreen(state.settings.fullscreen);
        let _ = state.settings.save();
        return true;
    }
    if text.eq_ignore_ascii_case("o") {
        hud.set_settings_open(true);
        return true;
    }
    if is(Key::F9) {
        state.load(ui);
        return true;
    }
    if text.eq_ignore_ascii_case("m") {
        let msg = match state.music.as_mut().map(|m| m.toggle()) {
            Some(on) => {
                state.settings.music_on = on;
                hud.set_opt_music_on(on);
                let _ = state.settings.save();
                if on {
                    tr!("Müzik açık")
                } else {
                    tr!("Müzik kapalı")
                }
            }
            None => tr!("Ses aygıtı bulunamadı"),
        };
        state.toast(msg);
        return true;
    }
    if !playing {
        return false;
    }
    if is(Key::Escape) {
        if state.radial.is_some() {
            state.radial = None;
        } else if hud.get_help() {
            hud.set_help(false);
        } else if state.tool.is_some() {
            state.tool = None;
        } else if state.diplo_target.is_some() {
            state.diplo_target = None;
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
        "y" => hud.set_plan(0),
        "u" => hud.set_plan(1),
        "b" => {
            // Bölge seçiliyse B bölge boyunu değiştirir.
            if hud.get_plan() == 2 {
                hud.set_zone_size((hud.get_zone_size() + 1) % 3);
            } else {
                hud.set_plan(2);
            }
        }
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
        "s" => {
            state.tool = if state.tool == Some(Tool::Silo) {
                None
            } else {
                Some(Tool::Silo)
            }
        }
        "a" => {
            state.tool = if state.tool == Some(Tool::Sam) {
                None
            } else {
                Some(Tool::Sam)
            }
        }
        // N: atom → hidrojen → MIRV → kapalı.
        "n" => {
            state.tool = match state.tool {
                Some(Tool::Nuke(NukeKind::Atom)) => Some(Tool::Nuke(NukeKind::Hydrogen)),
                Some(Tool::Nuke(NukeKind::Hydrogen)) => Some(Tool::Nuke(NukeKind::Mirv)),
                Some(Tool::Nuke(_)) => None,
                _ => Some(Tool::Nuke(NukeKind::Atom)),
            }
        }
        "r" => state.retreat_selected_ship(),
        "i" => {
            // İmlecin altındaki ulusun diplomasi kartı.
            let px = state.pointer.pos;
            let owner = state
                .tile_at(px)
                .and_then(|t| state.game.as_ref()?.owner_at(t));
            match (owner, state.game.as_ref()) {
                (Some(o), Some(g)) if o != g.human => state.diplo_target = Some(o),
                _ => state.diplo_target = None,
            }
        }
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

/// Oyunun eski adı (Pbattle) klasörlerini yeni ada (pwg) taşır: ayarlar,
/// kayıtlar, tekrarlar, indirilen haritalar ve önbellek. Yeni klasör zaten
/// varsa dokunmaz. Pbattle Windows'ta hiç dağıtılmadı.
#[cfg(not(windows))]
fn migrate_legacy_dirs() {
    let home = std::env::var_os("HOME").map(PathBuf::from);
    for (var, fallback) in [
        ("XDG_CONFIG_HOME", ".config"),
        ("XDG_DATA_HOME", ".local/share"),
        ("XDG_CACHE_HOME", ".cache"),
    ] {
        let Some(base) = std::env::var_os(var)
            .map(PathBuf::from)
            .or_else(|| home.as_ref().map(|h| h.join(fallback)))
        else {
            continue;
        };
        let (old, new) = (base.join("pbattle"), base.join("pwg"));
        if old.is_dir()
            && !new.exists()
            && let Err(e) = std::fs::rename(&old, &new)
        {
            eprintln!("{} taşınamadı: {e}", old.display());
        }
    }
}

fn main() -> anyhow::Result<()> {
    #[cfg(not(windows))]
    migrate_legacy_dirs();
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
    // Müzik ayrı iş parçacığında sentezlenir; PWG_MUTE=1 tamamen kapatır.
    {
        let mut s = state.borrow_mut();
        if std::env::var_os("PWG_MUTE").is_none_or(|v| v != "1") {
            s.music = pwg_audio::Music::start(s.settings.music_on);
            s.sfx = s.music.as_ref().map(|m| m.effects());
        }
        State::push_settings(&s.settings, &hud);
        s.apply_settings(&ui);
    }
    hud.set_save_exists(save_path().exists());
    hud.set_replay_exists(replay_path().exists());

    let args: Vec<String> = std::env::args().collect();
    {
        let mut s = state.borrow_mut();
        if let Some(dir) = args
            .iter()
            .position(|a| a == "--map")
            .and_then(|i| args.get(i + 1))
        {
            let dir = std::path::Path::new(dir);
            s.preview = Some(Map::openfront(dir)?);
            s.custom_map = true;
            let id = dir
                .file_name()
                .map_or(String::new(), |n| n.to_string_lossy().into_owned());
            let info = pwg_map::MapInfo::read(dir).unwrap_or_default();
            let name = maps::display_name(&id, &info);
            hud.set_map_name(name.clone().into());
            s.custom_id = Some((id, name));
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
    on!(on_watch_replay, |s, ui| s.watch_replay(&ui));
    on!(on_open_support, |s, _ui| {
        if let Err(e) = open_url(SUPPORT_URL) {
            s.toast(tr!("Tarayıcı açılamadı ({}): {}", e, SUPPORT_URL));
        }
    });
    on!(on_quit, |s, _ui| {
        s.write_replay();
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
    on!(on_lib_show, |s, ui| s.lib_show(&ui));
    on!(on_lib_refresh, |s, ui| {
        s.lib_page = 0;
        s.lib_refresh(&ui)
    });
    on!(on_lib_page, |s, ui, d| s.lib_turn(&ui, d));
    on!(on_lib_pick, |s, ui, id| s.lib_pick(&ui, &id));
    on!(on_lib_import, |s, _ui| s.lib.request_pick());
    on!(on_lib_procedural, |s, ui| s.lib_procedural(&ui));
    on!(on_save, |s, _ui| s.save());
    on!(on_set_speed, |s, _ui, v| s.speed = v.clamp(1, 3) as u32);
    on!(on_toggle_pause, |s, _ui| s.paused = !s.paused);
    on!(on_build, |s, _ui, what| {
        let t = Tool::from_code(what);
        s.tool = if s.tool == t { None } else { t };
    });
    on!(on_retreat_ship, |s, _ui| s.retreat_selected_ship());
    on!(on_diplo_act, |s, _ui, code| {
        if let (Some(t), Some(g), None) = (s.diplo_target, s.game.as_mut(), &s.playback)
            && let Some(msg) = diplo::act(g, &mut s.replay, t, code)
        {
            s.toast(msg);
        }
    });
    on!(on_diplo_open, |s, _ui, id| {
        s.selected_ship = None;
        s.diplo_target = Some(id as PlayerId);
    });
    on!(on_diplo_close, |s, _ui| s.diplo_target = None);
    on!(on_answer_request, |s, _ui, yes| {
        if let (Some(g), None) = (s.game.as_mut(), &s.playback)
            && let Some(msg) = diplo::answer(g, &mut s.replay, yes)
        {
            s.toast(msg);
        }
    });
    on!(on_clear_selection, |s, _ui| s.selected_ship = None);
    on!(on_radial_pick, |s, ui, code| {
        let ratio = ui.global::<Hud>().get_attack_ratio() as f64;
        s.radial_pick(code, ratio);
    });
    on!(on_radial_close, |s, _ui| s.radial = None);
    on!(on_pointer, |s, ui, kind, button, x, y| {
        let scale = ui.window().scale_factor();
        let ratio = ui.global::<Hud>().get_attack_ratio() as f64;
        s.pointer(kind, button, Vec2::new(x, y) * scale, ratio);
    });
    on!(on_scroll, |s, ui, dy, x, y| {
        let scale = ui.window().scale_factor();
        let steps = (dy / 40.0).clamp(-3.0, 3.0);
        s.zoom(1.2f32.powf(steps), Vec2::new(x, y) * scale);
    });
    on!(on_minimap_jump, |s, _ui, fx, fy| {
        if let Some(map) = s.map() {
            let size = Vec2::new(map.width() as f32, map.height() as f32);
            let center = Vec2::new(fx.clamp(0.0, 1.0), fy.clamp(0.0, 1.0)) * size;
            let ppt = s.camera.pixels_per_tile;
            s.glide_to(center, ppt);
        }
    });
    on!(on_key, |s, ui, text| key(s, &ui, text.as_str()));
    on!(on_settings_changed, |s, ui| s.settings_changed(&ui));
    on!(on_settings_reset, |s, ui| {
        // Dil sıfırlanmaz: yanlışlıkla tıklayan okuyamadığı dile düşmesin.
        let defaults = Settings {
            language: s.settings.language,
            ..Settings::default()
        };
        State::push_settings(&defaults, &ui.global::<Hud>());
        s.settings_changed(&ui);
    });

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
        // Ekran görüntüsü için: ilk müttefikin diplomasi kartı açık başlar.
        if args.iter().any(|a| a == "--diplo") {
            let ally = s
                .game
                .as_ref()
                .and_then(|g| g.diplomacy().allies_of(g.human).next());
            s.diplo_target = ally;
        }
    } else if let Some(path) = args
        .iter()
        .position(|a| a == "--replay")
        .and_then(|i| args.get(i + 1))
    {
        let r: Replay = ron::from_str(&std::fs::read_to_string(path)?)?;
        let mut s = state.borrow_mut();
        s.playback = Some(r.cursor());
        s.enter(r.start, &ui);
        hud.set_watching(true);
    } else if args.iter().any(|a| a == "--auto") {
        let mut guard = state.borrow_mut();
        let s = &mut *guard;
        s.start(&ui);
        if let Some(g) = s.game.as_mut() {
            // Kare seçimi oyunun PRNG'sini ilerletir: tekrar başlangıcı ondan sonra.
            let t = g.random_land_tile();
            s.replay = Some(Replay::new(g.clone()));
            if g.spawn_human(t).is_ok() {
                rec(&mut s.replay, g.tick, Command::Spawn { tile: t });
            }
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
            s.apply_ui_scale(&ui);
            let scale = ui.window().scale_factor();
            let size = ui.window().size();
            let viewport = Vec2::new(size.width as f32, size.height as f32);
            if s.game.is_none() && (s.camera.viewport != viewport || s.scale != scale) {
                s.scale = scale;
                s.camera.viewport = viewport;
                s.fit_menu_camera();
            }
            s.scale = scale;
            s.poll_library(&ui);
            s.step(&ui);
            s.flush_cues();
            s.animate_camera();
            s.render(&ui);
            s.sync_hud(&ui);
            s.plan_hud(&ui);
            ui.window().request_redraw();
        }
    });

    ui.run()?;
    state.borrow().write_replay();
    Ok(())
}

/// Diplomasi ve nükleer olayların efekti. Başkalarının işleri yalnız oyuncuyu
/// ilgilendiriyorsa ya da haritada duyulacak kadar büyükse çalar.
fn event_cue(me: PlayerId, e: DiploEvent) -> Option<(Cue, Option<u32>)> {
    use pwg_core::NukeKind;
    Some(match e {
        DiploEvent::Requested { to, .. } if to == me => (Cue::Request, None),
        DiploEvent::Formed { a, b, .. } if a == me || b == me => (Cue::Alliance, None),
        DiploEvent::Betrayed { traitor, victim } if traitor == me || victim == me => {
            (Cue::Betrayal, None)
        }
        DiploEvent::Gift { to, .. } if to == me => (Cue::Coins, None),
        DiploEvent::TradeArrived { to, .. } if to == me => (Cue::Coins, None),
        DiploEvent::TradeSunk { owner, by, .. } if owner == me || by == me => (Cue::Sunk, None),
        DiploEvent::NukeLaunched { owner, target, .. } => {
            (Cue::Missile, (owner != me).then_some(target))
        }
        DiploEvent::NukeIntercepted { at, .. } => (Cue::Intercept, Some(at)),
        DiploEvent::NukeHit { kind, at, .. } => (
            if kind == NukeKind::Atom {
                Cue::Blast
            } else {
                Cue::BigBlast
            },
            Some(at),
        ),
        _ => return None,
    })
}

/// Kutucuktaki boy ve ulus satırı.
fn map_detail(info: &pwg_map::MapInfo) -> String {
    let mut s = tr!("{} × {} kare", info.width, info.height);
    if info.nations > 0 {
        s.push_str(&tr!(", {} ulus noktası", info.nations));
    }
    s
}

fn preview_caption(s: &State) -> String {
    if let (Some(m), Some((_, name))) = (&s.preview, &s.custom_id) {
        return tr!(
            "{}: {} × {} kare, {} kara karesi. Harita OpenFront, CC BY-SA 4.0",
            name,
            m.width(),
            m.height(),
            fmt(m.land_count() as f64)
        );
    }
    match &s.preview {
        Some(m) => tr!(
            "{} × {} kare, {} kara karesi, tohum {}",
            m.width(),
            m.height(),
            fmt(m.land_count() as f64),
            s.seed
        ),
        None => String::new(),
    }
}

/// Ticaret gemisinin yükü ve rotası (ipucu ve gemi kartı).
fn trade_meta(game: &Game, s: &Ship) -> String {
    let dest = match s.kind {
        pwg_core::ShipKind::Trade { dest_owner, .. } => game
            .player(dest_owner)
            .map_or("?".to_string(), |p| p.name.clone()),
        _ => String::new(),
    };
    tr!(
        "{} altınlık yük, varış limanı: {}, {}/{} can",
        fmt(s.cargo()),
        dest,
        format!("{:.0}", s.hp.max(0.0)),
        format!("{:.0}", s.max_hp)
    )
}

/// Geliştiriciyi destekleme sayfası.
const SUPPORT_URL: &str = "https://buymeacoffee.com/padrosum";

/// Bağlantıyı masaüstünün varsayılan tarayıcısında açar.
fn open_url(url: &str) -> std::io::Result<()> {
    #[cfg(windows)]
    let mut cmd = {
        // `start` cmd'nin iç komutu; ilk tırnaklı argüman pencere başlığıdır.
        let mut c = std::process::Command::new("cmd");
        c.args(["/C", "start", ""]);
        c
    };
    #[cfg(target_os = "macos")]
    let mut cmd = std::process::Command::new("open");
    #[cfg(not(any(windows, target_os = "macos")))]
    let mut cmd = std::process::Command::new("xdg-open");
    paths::quiet(&mut cmd)
        .arg(url)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .map(|mut child| {
            // Açıcı hemen çıkar; zombi kalmasın diye arkada beklenir.
            std::thread::spawn(move || child.wait());
        })
}

/// Oyuncunun başarılı eylemini tekrar kaydına ekler.
pub(crate) fn rec(replay: &mut Option<Replay>, tick: u64, cmd: Command) {
    if let Some(r) = replay {
        r.record(tick, cmd);
    }
}
