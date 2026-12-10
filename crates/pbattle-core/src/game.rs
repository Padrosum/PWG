use std::collections::HashSet;
use std::sync::OnceLock;

use pbattle_map::{Map, Terrain};

use crate::attack::{Attack, Plan, Zone};
use crate::config::Rules;
use crate::diplomacy::Diplomacy;
use crate::naval::{Shell, Ship};
use crate::player::{Player, PlayerKind};
use crate::rng::Pcg32;
use crate::site::{Site, SiteKind, place_sites};
use crate::unit::{Buildable, Unit, UnitKind, warship_gold_cost};
use crate::{NO_PLAYER, PlayerId};

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum GamePhase {
    Spawn,
    Playing,
    Over,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct GameStats {
    pub land_tiles: u32,
    pub owned_tiles: u32,
    pub living_players: u32,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct TickReport {
    pub eliminated: Option<PlayerId>,
    pub winner: Option<PlayerId>,
}

/// Planlı saldırı provasının sonucu.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlanEstimate {
    /// Göndermek için önerilen asker (provada harcananın üstüne pay).
    pub troops: f64,
    /// Planın alacağı kare sayısı.
    pub tiles: u32,
    /// Prova hedefe ulaştı mı (yol kapalıysa ya da asker yetmediyse hayır).
    pub reaches: bool,
    /// Oyuncunun eldeki askeri yetiyor mu.
    pub affordable: bool,
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum ActionError {
    #[error("oyun doğma evresinde değil")]
    NotSpawnPhase,
    #[error("oyun henüz başlamadı ya da bitti")]
    NotPlaying,
    #[error("geçersiz kare")]
    InvalidTile,
    #[error("kare dolu")]
    Occupied,
    #[error("yalnızca kendi toprağına inşa edebilirsin")]
    NotOwned,
    #[error("bu hedefle ortak sınırın yok")]
    NoBorder,
    #[error("başka yapıya çok yakın")]
    TooClose,
    #[error("yeterli altın yok")]
    NotEnoughGold,
    #[error("yapı sınırı doldu")]
    LimitReached,
    #[error("yeterli asker yok")]
    NotEnoughTroops,
    #[error("bu hedefe saldırılamaz")]
    InvalidTarget,
    #[error("hedef doğma korumasında")]
    Immune,
    #[error("oyuncu ölü")]
    Dead,
    #[error("liman yalnızca denize kıyısı olan kareye kurulabilir")]
    NotShore,
    #[error("gezilebilir su karesi seçmelisin")]
    NotWater,
    #[error("savaş gemisi için o denizde tamamlanmış liman gerekir")]
    NoPort,
    #[error("bu hedefe ulaşılabilir deniz rotası yok")]
    NoSeaRoute,
    #[error("geçerli gemi bulunamadı")]
    InvalidShip,
    #[error("müttefikine saldıramazsın; önce ittifakı bozmalısın")]
    Allied,
    #[error("kabileler diplomasiyle ilgilenmez")]
    NoDiplomacy,
    #[error("zaten müttefiksiniz")]
    AlreadyAllied,
    #[error("teklif zaten yolda")]
    AlreadyRequested,
    #[error("yeni teklif için biraz beklemelisin")]
    Cooldown,
    #[error("ittifak sınırı doldu")]
    TooManyAllies,
    #[error("bekleyen teklif yok")]
    NoRequest,
    #[error("müttefik değilsiniz")]
    NotAllied,
    #[error("gönderecek bir şey yok")]
    NothingToGive,
    #[error("müttefikin ordusu dolu")]
    NoRoom,
    #[error("takım arkadaşına ihanet edilemez")]
    Teammate,
    #[error("takım oyununda ittifaklar takımlardır")]
    TeamMode,
    #[error("bu oyunda diplomasi kapalı")]
    DiplomacyOff,
    #[error("hazır füze silosu yok")]
    NoSilo,
    #[error("bu oyunda nükleer silahlar kapalı")]
    NukesOff,
}

pub const PLAYER_COLORS: [u32; 24] = [
    // Gri yok: griler dağ ve zirve renginden ayırt edilemiyordu.
    0xE5484D, 0x3E9BFF, 0x30A46C, 0xF5A524, 0x8E4EC6, 0x12A594, 0xD6409F, 0x3D5A99, 0xB54708,
    0x0091FF, 0x46A758, 0xFFB224, 0xA180F0, 0x00A2C7, 0xE93D82, 0x9B2C4A, 0xD44D0F, 0x52A8FF,
    0x63C174, 0xFFC53D, 0xBAA1F5, 0x29C7DB, 0xF76A9A, 0x1F7A6D,
];

/// Renk körü paleti: önce Okabe-Ito'nun yedi rengi (kırmızı-yeşil körlüğünde
/// birbirinden ayrılır), sonra Paul Tol'un "muted" ve "light" dizileri. İlk
/// oyuncular en ayırt edici renkleri alır; gri ve siyah yine yok.
pub const COLORBLIND_COLORS: [u32; 24] = [
    0xE69F00, 0x56B4E9, 0x009E73, 0xF0E442, 0x0072B2, 0xD55E00, 0xCC79A7, 0x332288, 0x88CCEE,
    0x44AA99, 0x117733, 0x999933, 0xDDCC77, 0xCC6677, 0x882255, 0xAA4499, 0xEE8866, 0xBBCC33,
    0x77AADD, 0x99DDFF, 0x44BB99, 0xFFAABB, 0xEEDD88, 0xAAAA00,
];

const NATION_NAMES: [&str; 24] = [
    "Aydınlık",
    "Kartal",
    "Bozkurt",
    "Mavi Vatan",
    "Demirözü",
    "Yalçın",
    "Gökçeada",
    "Alaz",
    "Sarıkız",
    "Karadeniz",
    "Akdeniz",
    "Efeler",
    "Trakya",
    "Anadolu",
    "Kapadokya",
    "Likya",
    "Bitinya",
    "Pontus",
    "Kilikya",
    "Mezopotamya",
    "Toros",
    "Ege",
    "Marmara",
    "Van",
];

#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct Game {
    pub map: Map,
    pub rules: Rules,
    pub tick: u64,
    pub phase: GamePhase,
    /// Her karenin sahibi; `NO_PLAYER` tarafsız demektir.
    owner: Vec<PlayerId>,
    borders: Vec<HashSet<u32>>,
    shores: Vec<HashSet<u32>>,
    players: Vec<Player>,
    units: Vec<Unit>,
    attacks: Vec<Attack>,
    ships: Vec<Ship>,
    shells: Vec<Shell>,
    #[serde(default)]
    sites: Vec<Site>,
    #[serde(default)]
    pub(crate) diplo: Diplomacy,
    #[serde(default)]
    pub(crate) nukes: Vec<crate::nuclear::Nuke>,
    #[serde(default)]
    pub(crate) next_nuke: u32,
    #[serde(default)]
    pub(crate) fallout: crate::nuclear::Fallout,
    pub rng: Pcg32,
    next_unit: u32,
    next_ship: u32,
    land_tiles: u32,
    spawn_deadline: u64,
    winner: Option<PlayerId>,
    /// Ortak zaferde kazanan koalisyon (kazanan dahil).
    #[serde(default)]
    winners: Vec<PlayerId>,
    #[serde(skip)]
    eliminated_this_tick: Vec<PlayerId>,
    pub human: PlayerId,
    #[serde(skip)]
    river_tiles: OnceLock<Vec<u32>>,
    /// Karenin son el değiştirdiği tick için damga: `tick % 65535 + 1`,
    /// 0 = kayıt yok. Yalnız çizim (fetih parıltısı) içindir; kayda girmez.
    #[serde(skip)]
    changed: Vec<u16>,
}

impl Game {
    pub fn new(
        map: Map,
        human_name: String,
        nations: u32,
        bots: u32,
        rules: Rules,
        seed: u64,
    ) -> Self {
        // Deniz bilgisi tembel kurulur; büyük haritada ~100 ms sürer. Oyunun
        // ortasında (ilk gemi ya da doğma sonu) takılmasın diye şimdi kurulur.
        let _ = map.sea_nav();
        // Geçilmez kayalar sahiplenilemez.
        let mut owned_land = 0;
        for i in 0..map.len() as u32 {
            if map.is_land(i) && !map.is_impassable(i) {
                owned_land += 1;
            }
        }
        let mut game = Self {
            owner: vec![NO_PLAYER; map.len()],
            borders: Vec::new(),
            shores: Vec::new(),
            map,
            rules: rules.clone(),
            tick: 0,
            phase: GamePhase::Spawn,
            players: Vec::new(),
            units: Vec::new(),
            attacks: Vec::new(),
            ships: Vec::new(),
            shells: Vec::new(),
            sites: Vec::new(),
            diplo: Diplomacy::default(),
            nukes: Vec::new(),
            next_nuke: 0,
            fallout: Default::default(),
            rng: Pcg32::new(seed),
            next_unit: 1,
            next_ship: 1,
            land_tiles: owned_land,
            spawn_deadline: rules.spawn_ticks(),
            winner: None,
            winners: Vec::new(),
            eliminated_this_tick: Vec::new(),
            human: 0,
            river_tiles: OnceLock::new(),
            changed: Vec::new(),
        };
        // Noktalar ayrı bir akıştan konur; oyuncu sayısı değişse de yerleri aynı kalır.
        let mut site_rng = Pcg32::new(seed ^ 0x51e5_0000_0000_51e5);
        game.sites = place_sites(
            &game.map,
            &mut site_rng,
            owned_land,
            game.rules.site_density,
        );
        let human = game.add_player(PlayerKind::Human, human_name);
        game.human = human;
        for i in 0..nations {
            let name = NATION_NAMES[(i as usize) % NATION_NAMES.len()].to_string();
            game.add_player(PlayerKind::Nation, name);
        }
        for i in 0..bots {
            game.add_player(PlayerKind::Bot, format!("Kabile {}", i + 1));
        }
        game.form_teams();
        game
    }

    fn add_player(&mut self, kind: PlayerKind, name: String) -> PlayerId {
        let id = self.players.len() as PlayerId;
        let color = PLAYER_COLORS[id as usize % PLAYER_COLORS.len()];
        self.players.push(Player::new(id, kind, name, color));
        self.borders.push(HashSet::new());
        self.shores.push(HashSet::new());
        self.diplo.resize(self.players.len());
        id
    }

    /// Oyuncu renklerini olağan ya da renk körü paletinden yeniden verir.
    /// Renk yalnız görünüştür; kurallara ve determinizme dokunmaz.
    pub fn recolor(&mut self, colorblind: bool) {
        let table = if colorblind {
            &COLORBLIND_COLORS
        } else {
            &PLAYER_COLORS
        };
        for p in &mut self.players {
            p.color = table[p.id as usize % table.len()];
        }
    }

    pub(crate) fn players_mut(&mut self) -> &mut [Player] {
        &mut self.players
    }

    pub(crate) fn attacks_mut(&mut self) -> &mut Vec<Attack> {
        &mut self.attacks
    }

    /// Saldırı hedefi geçerli mi: yaşıyor, kendisi değil, korumada değil,
    /// müttefik değil.
    fn check_target(
        &self,
        attacker: PlayerId,
        target: Option<PlayerId>,
    ) -> Result<(), ActionError> {
        if let Some(t) = target {
            let p = self.player(t).ok_or(ActionError::InvalidTarget)?;
            if !p.alive || t == attacker {
                return Err(ActionError::InvalidTarget);
            }
            if self.allied(attacker, t) {
                return Err(ActionError::Allied);
            }
            if p.is_immune(self.tick) {
                return Err(ActionError::Immune);
            }
        }
        Ok(())
    }

    pub fn player(&self, id: PlayerId) -> Option<&Player> {
        self.players.get(id as usize)
    }

    pub fn player_mut(&mut self, id: PlayerId) -> Option<&mut Player> {
        self.players.get_mut(id as usize)
    }

    pub fn players(&self) -> &[Player] {
        &self.players
    }

    pub fn human(&self) -> &Player {
        &self.players[self.human as usize]
    }

    pub(crate) fn units_mut(&mut self) -> &mut Vec<Unit> {
        &mut self.units
    }

    pub fn units(&self) -> &[Unit] {
        &self.units
    }

    pub fn attacks(&self) -> &[Attack] {
        &self.attacks
    }

    pub fn ships(&self) -> &[Ship] {
        &self.ships
    }

    pub fn ship(&self, id: u32) -> Option<&Ship> {
        self.ships.iter().find(|s| s.id == id)
    }

    pub fn sites(&self) -> &[Site] {
        &self.sites
    }

    pub fn site_at(&self, tile: u32) -> Option<&Site> {
        self.sites.iter().find(|s| s.tile == tile)
    }

    /// Oyuncunun elindeki belirli türden nokta sayısı.
    /// Haritadaki bütün nehir kareleri (kayıttan yüklenince yeniden hesaplanır).
    pub fn river_tiles(&self) -> &[u32] {
        self.river_tiles.get_or_init(|| {
            (0..self.map.len() as u32)
                .filter(|&t| self.map.is_river(t))
                .collect()
        })
    }

    pub fn river_count_of(&self, player: PlayerId) -> u32 {
        self.river_tiles()
            .iter()
            .filter(|&&t| self.owner[t as usize] == player)
            .count() as u32
    }

    /// Nehir karesini almanın (kayıp, süre) çarpanları.
    pub fn river_modifiers(&self, tile: u32) -> (f64, f64) {
        if self.map.is_river(tile) {
            (self.rules.river_loss_mult, self.rules.river_speed_mult)
        } else {
            (1.0, 1.0)
        }
    }

    /// `attacker`'ın `target`'a süren saldırısının ikmal durumu: cephenin
    /// en derin noktası (kare) ve oradaki kayıp çarpanı.
    pub fn supply_status(&self, attacker: PlayerId, target: PlayerId) -> Option<(u32, f64)> {
        let a = self
            .attacks
            .iter()
            .find(|a| a.attacker == attacker && a.target == Some(target))?;
        let d = a.max_depth();
        Some((d, self.rules.supply_factor(d)))
    }

    /// Elle stratejik nokta ekler (senaryo ve test için).
    pub fn add_site(&mut self, kind: SiteKind, tile: u32) {
        let id = self.sites.iter().map(|s| s.id).max().unwrap_or(0) + 1;
        self.sites.push(Site { id, kind, tile });
    }

    pub fn site_count(&self, player: PlayerId, kind: SiteKind) -> u32 {
        self.sites
            .iter()
            .filter(|s| s.kind == kind && self.owner[s.tile as usize] == player)
            .count() as u32
    }

    /// Karenin üzerindeki en güçlü savunma çarpanları (kayıp, hız): savunma
    /// noktası ve kale birbirine eklenmez, büyüğü geçerlidir.
    pub fn defense_modifiers(&self, tile: u32, defender: PlayerId) -> (f64, f64) {
        let mut loss = 1.0f64;
        let mut speed = 1.0f64;
        if self.active_defense_post_near(tile, defender) {
            loss = loss.max(self.rules.defense_post_defense_bonus);
            speed = speed.max(self.rules.defense_post_speed_bonus);
        }
        if self.fort_near(tile, defender) {
            loss = loss.max(self.rules.fort_defense_bonus);
            speed = speed.max(self.rules.fort_speed_bonus);
        }
        // Hain damgası: kimse ona yardım etmez, savunması zayıflar.
        if self.is_traitor(defender) {
            loss *= self.rules.traitor_defense_mult;
        }
        (loss, speed)
    }

    pub fn fort_near(&self, tile: u32, player: PlayerId) -> bool {
        let r2 = (self.rules.fort_range * self.rules.fort_range) as i64;
        let x = self.map.x(tile) as i64;
        let y = self.map.y(tile) as i64;
        self.sites.iter().any(|s| {
            s.kind == SiteKind::Fort && self.owner[s.tile as usize] == player && {
                let dx = self.map.x(s.tile) as i64 - x;
                let dy = self.map.y(s.tile) as i64 - y;
                dx * dx + dy * dy <= r2
            }
        })
    }

    /// Yükseklik farkının saldırıya etkisi: (kayıp çarpanı, hız çarpanı).
    /// Saldırganın hedef kareye komşu en yüksek karesinden ölçülür; yokuş
    /// yukarı pahalı ve yavaş, yokuş aşağı biraz ucuzdur.
    pub fn slope_modifiers(&self, attacker: PlayerId, tile: u32) -> (f64, f64) {
        let mut buf = [0u32; 4];
        let n = self.map.neighbors4(tile, &mut buf);
        let Some(src) = buf[..n]
            .iter()
            .filter(|&&nb| self.owner[nb as usize] == attacker)
            .map(|&nb| self.map.magnitude(nb))
            .max()
        else {
            return (1.0, 1.0);
        };
        let delta = self.map.magnitude(tile) as f64 - src as f64;
        if delta > 0.0 {
            let loss = (1.0 + self.rules.uphill_loss_per_step * delta).min(2.0);
            let speed = (1.0 + 0.5 * self.rules.uphill_loss_per_step * delta).min(1.5);
            (loss, speed)
        } else {
            (
                (1.0 + 0.6 * self.rules.uphill_loss_per_step * delta).max(0.75),
                1.0,
            )
        }
    }

    pub fn shells(&self) -> &[Shell] {
        &self.shells
    }

    pub(crate) fn alloc_ship_id(&mut self) -> u32 {
        let id = self.next_ship;
        self.next_ship += 1;
        id
    }

    pub(crate) fn push_ship(&mut self, ship: Ship) {
        self.ships.push(ship);
    }

    pub(crate) fn ship_mut_by_index(&mut self, idx: usize) -> Option<&mut Ship> {
        self.ships.get_mut(idx)
    }

    pub(crate) fn retain_ships<F: FnMut(&Ship) -> bool>(&mut self, f: F) {
        self.ships.retain(f);
    }

    pub(crate) fn push_shell(&mut self, shell: Shell) {
        self.shells.push(shell);
    }

    pub(crate) fn take_shells(&mut self) -> Vec<Shell> {
        std::mem::take(&mut self.shells)
    }

    pub(crate) fn set_shells(&mut self, shells: Vec<Shell>) {
        self.shells = shells;
    }

    pub(crate) fn seed_amphibious_attack(
        &mut self,
        attacker: PlayerId,
        target: Option<PlayerId>,
        troops: f64,
        beachhead: &[u32],
    ) {
        if let Some(idx) = self
            .attacks
            .iter()
            .position(|a| a.attacker == attacker && a.target == target && a.plan == Plan::Spread)
        {
            let mut attacks = std::mem::take(&mut self.attacks);
            attacks[idx].troops += troops;
            for &tile in beachhead {
                attacks[idx].seed_around(self, tile);
            }
            self.attacks = attacks;
            return;
        }
        let mut a = Attack::new(attacker, target, troops);
        for &tile in beachhead {
            a.seed_around(self, tile);
        }
        if a.has_front() {
            self.attacks.push(a);
        } else if self.player(attacker).is_some_and(|p| p.alive) {
            let cap = self.max_troops(attacker);
            let p = &mut self.players[attacker as usize];
            p.troops = (p.troops + troops).min(cap);
        }
    }

    /// Kazanan koalisyon: tek kazananda yalnız o, ortak zaferde müttefikleri de.
    pub fn winners(&self) -> &[PlayerId] {
        &self.winners
    }

    pub fn winner(&self) -> Option<PlayerId> {
        self.winner
    }

    pub fn land_tiles(&self) -> u32 {
        self.land_tiles
    }

    pub fn owner_at(&self, tile: u32) -> Option<PlayerId> {
        let o = self.owner[tile as usize];
        (o != NO_PLAYER).then_some(o)
    }

    pub fn owner_list(&self) -> &[PlayerId] {
        &self.owner
    }

    /// Her karenin son el değiştirme damgası (bkz. [`Game::stamp`]); hiç
    /// değişmediyse boş olabilir.
    pub fn change_stamps(&self) -> &[u16] {
        &self.changed
    }

    /// Tick'in 16 bitlik damgası: `tick % 65535 + 1` (0 = kayıt yok).
    pub fn stamp(tick: u64) -> u16 {
        (tick % 65_535) as u16 + 1
    }

    pub fn stats(&self) -> GameStats {
        let mut owned = 0u32;
        for &o in &self.owner {
            if o != NO_PLAYER {
                owned += 1;
            }
        }
        GameStats {
            land_tiles: self.land_tiles,
            owned_tiles: owned,
            living_players: self.players.iter().filter(|p| p.alive).count() as u32,
        }
    }

    pub fn border_tiles_of(&self, player: PlayerId) -> impl Iterator<Item = u32> + '_ {
        self.borders[player as usize].iter().copied()
    }

    pub fn shore_tiles_of(&self, player: PlayerId) -> impl Iterator<Item = u32> + '_ {
        self.shores[player as usize].iter().copied()
    }

    pub fn tiles_of(&self, player: PlayerId) -> impl Iterator<Item = u32> + '_ {
        self.owner
            .iter()
            .enumerate()
            .filter(move |&(_, o)| *o == player)
            .map(|(i, _)| i as u32)
    }

    pub fn unit_at(&self, tile: u32) -> Option<&Unit> {
        self.units.iter().find(|u| u.tile == tile)
    }

    fn unit_at_tile(&self, tile: u32) -> bool {
        self.unit_at(tile).is_some()
    }

    /// Sahiplenilebilir kara karesi mi (kaya ve su değil).
    pub fn is_conquerable(&self, tile: u32) -> bool {
        self.map.is_land(tile) && !self.map.is_impassable(tile)
    }

    pub fn city_count(&self, player: PlayerId) -> u32 {
        self.units
            .iter()
            .filter(|u| u.owner == player && u.kind == UnitKind::City && !u.is_under_construction())
            .count() as u32
    }

    pub fn defense_post_count(&self, player: PlayerId) -> u32 {
        self.units
            .iter()
            .filter(|u| u.owner == player && u.kind == UnitKind::DefensePost)
            .count() as u32
    }

    pub fn port_count(&self, player: PlayerId) -> u32 {
        self.units
            .iter()
            .filter(|u| u.owner == player && u.kind == UnitKind::Port && !u.is_under_construction())
            .count() as u32
    }

    pub fn warship_count(&self, player: PlayerId) -> u32 {
        self.ships
            .iter()
            .filter(|s| s.owner == player && s.is_warship())
            .count() as u32
    }

    pub fn transport_count(&self, player: PlayerId) -> u32 {
        self.ships
            .iter()
            .filter(|s| s.owner == player && s.is_transport())
            .count() as u32
    }

    pub fn warship_cost(&self, player: PlayerId) -> f64 {
        warship_gold_cost(self.warship_count(player))
    }

    pub fn max_troops(&self, player: PlayerId) -> f64 {
        let Some(p) = self.player(player) else {
            return 0.0;
        };
        self.rules.troop_cap(p.tiles, p.kind)
            + self.city_count(player) as f64 * self.rules.city_troop_cap
            + self.site_count(player, SiteKind::Town) as f64 * self.rules.town_troop_cap
    }

    /// Doğma evresinde insan oyuncuyu verilen kareye yerleştirir ve oyunu başlatır.
    pub fn spawn_human(&mut self, tile: u32) -> Result<(), ActionError> {
        if self.phase != GamePhase::Spawn {
            return Err(ActionError::NotSpawnPhase);
        }
        if !self.map.is_land(tile) || self.map.is_impassable(tile) {
            return Err(ActionError::InvalidTile);
        }
        if self.owner_at(tile).is_some() {
            return Err(ActionError::Occupied);
        }
        self.place_player(self.human, tile);
        // Henüz doğmamış yapay zekâları hemen yerleştir.
        let rest: Vec<PlayerId> = self
            .players
            .iter()
            .filter(|p| !p.spawned && p.id != self.human)
            .map(|p| p.id)
            .collect();
        for id in rest {
            self.spawn_ai(id);
        }
        self.phase = GamePhase::Playing;
        self.tick = self.tick.max(1);
        Ok(())
    }

    fn spawn_ai(&mut self, player: PlayerId) {
        let mut best: Option<(u32, u32)> = None;
        for _ in 0..250 {
            let tile = self.random_land_tile();
            if !self.map.is_land(tile)
                || self.map.is_impassable(tile)
                || self.owner_at(tile).is_some()
            {
                continue;
            }
            let mut min_dist = u32::MAX;
            for p in &self.players {
                if let Some(s) = p.spawn_tile {
                    let d = self.map_distance(tile, s);
                    min_dist = min_dist.min(d);
                }
            }
            // Kalabalık haritalarda mesafe eşiği düşürülür.
            let wanted = if self.players.len() > 20 { 25 } else { 60 };
            if min_dist >= wanted {
                best = Some((tile, min_dist));
                break;
            }
            if best.is_none_or(|(_, d)| min_dist > d) {
                best = Some((tile, min_dist));
            }
        }
        if let Some((tile, _)) = best {
            self.place_player(player, tile);
        }
    }

    pub fn random_land_tile(&mut self) -> u32 {
        for _ in 0..10_000 {
            let t = self.rng.below(self.map.len() as u32);
            if self.map.is_land(t) && !self.map.is_impassable(t) {
                return t;
            }
        }
        0
    }

    fn map_distance(&self, a: u32, b: u32) -> u32 {
        self.map.x(a).abs_diff(self.map.x(b)) + self.map.y(a).abs_diff(self.map.y(b))
    }

    fn place_player(&mut self, player: PlayerId, center: u32) {
        let radius = 10i32;
        let mut tiles = Vec::new();
        let cx = self.map.x(center) as i32;
        let cy = self.map.y(center) as i32;
        for dy in -radius..=radius {
            for dx in -radius..=radius {
                if dx.abs() + dy.abs() > radius {
                    continue;
                }
                let x = cx + dx;
                let y = cy + dy;
                if x < 0 || y < 0 || x >= self.map.width() as i32 || y >= self.map.height() as i32 {
                    continue;
                }
                let t = self.map.idx(x as u32, y as u32);
                if self.map.is_land(t) && !self.map.is_impassable(t) {
                    tiles.push(t);
                }
            }
        }
        if tiles.is_empty() {
            tiles.push(center);
        }
        let kind = self.players[player as usize].kind;
        let troops = match kind {
            PlayerKind::Human => self.rules.starting_troops,
            PlayerKind::Bot => 10_000.0,
            PlayerKind::Nation => self.rules.difficulty.nation_start_troops(),
        };
        {
            let p = &mut self.players[player as usize];
            p.spawned = true;
            p.spawn_tile = Some(center);
            p.troops = troops;
            p.gold = 0.0;
            p.immunity_until = self.tick + self.rules.spawn_immunity_ticks();
        }
        for t in tiles {
            self.set_owner(t, player);
        }
        self.players[player as usize].spawn_tile = Some(center);
    }

    /// Simülasyonu bir adım ilerletir. Görünüm katmanı saniyede `tick_hz` kez çağırır.
    pub fn tick(&mut self) -> TickReport {
        let mut report = TickReport::default();
        if self.phase == GamePhase::Over {
            return report;
        }
        self.tick += 1;
        self.eliminated_this_tick.clear();

        if self.phase == GamePhase::Spawn {
            if self.tick.is_multiple_of(3) {
                let next = self
                    .players
                    .iter()
                    .find(|p| !p.spawned && p.kind != PlayerKind::Human)
                    .map(|p| p.id);
                if let Some(id) = next {
                    self.spawn_ai(id);
                }
            }
            if self.tick >= self.spawn_deadline {
                let mut tile = self.random_land_tile();
                for _ in 0..500 {
                    if self.map.is_land(tile) && self.owner_at(tile).is_none() {
                        break;
                    }
                    tile = self.random_land_tile();
                }
                let _ = self.spawn_human(tile);
            }
            return report;
        }

        // Ordu ve altın.
        let mut river_owned = vec![0u32; self.players.len()];
        for &t in self.river_tiles() {
            let o = self.owner[t as usize];
            if (o as usize) < river_owned.len() {
                river_owned[o as usize] += 1;
            }
        }
        for (i, rivers) in river_owned.into_iter().enumerate() {
            if !self.players[i].alive || !self.players[i].spawned {
                continue;
            }
            let id = self.players[i].id;
            let kind = self.players[i].kind;
            let troops = self.players[i].troops;
            let cap = self.max_troops(id);
            let growth = (10.0 + troops.powf(0.73) / 4.0).max(0.0) * (1.0 - troops / cap).max(0.0);
            let scale = match kind {
                PlayerKind::Bot => 0.5,
                PlayerKind::Nation => self.rules.difficulty.nation_growth_scale(),
                PlayerKind::Human => 1.0,
            };
            let income = self.income_with(id, rivers).steady();
            let p = &mut self.players[i];
            p.troops = (p.troops + growth * scale).min(cap);
            p.gold = (p.gold + income).min(self.rules.max_gold);
        }

        // İnşaatlar.
        for u in &mut self.units {
            if u.build_left > 0 {
                u.build_left -= 1;
            }
        }

        // Saldırılar.
        let mut attacks = std::mem::take(&mut self.attacks);
        let mut i = 0;
        while i < attacks.len() {
            let alive = attacks[i].step(&mut *self);
            if alive {
                i += 1;
            } else {
                let a = attacks.remove(i);
                if a.troops > 0.0 && self.player(a.attacker).is_some_and(|p| p.alive) {
                    let cap = self.max_troops(a.attacker);
                    let p = &mut self.players[a.attacker as usize];
                    p.troops = (p.troops + a.troops).min(cap);
                }
                if let Some(target) = a.target
                    && let Some(p) = self.player(target)
                    && p.tiles == 0
                    && p.alive
                {
                    self.eliminate(target);
                }
            }
        }
        self.attacks = attacks;

        // Deniz taşıtları, savaş gemileri ve topçu mermileri.
        self.step_naval();
        self.step_trade();
        self.step_diplomacy();
        self.step_nuclear();

        // Yapay zekâ sırası dışarıdan (pbattle-ai) sürülür.
        report.eliminated = self.eliminated_this_tick.first().copied();
        self.check_win(&mut report);
        report
    }

    pub(crate) fn eliminate(&mut self, player: PlayerId) {
        if self.player(player).is_none_or(|p| !p.alive) {
            return;
        }
        {
            let p = &mut self.players[player as usize];
            p.alive = false;
            p.troops = 0.0;
        }
        self.eliminated_this_tick.push(player);
        self.units.retain(|u| u.owner != player);
        self.attacks.retain(|a| a.attacker != player);
        self.ships.retain(|s| s.owner != player);
        self.shells.retain(|s| s.owner != player);
    }

    fn check_win(&mut self, report: &mut TickReport) {
        if self.phase == GamePhase::Over {
            return;
        }
        let threshold = self.land_tiles as f64 * self.rules.win_land_ratio;
        let living: Vec<PlayerId> = self
            .players
            .iter()
            .filter(|p| p.alive && p.spawned)
            .map(|p| p.id)
            .collect();
        // Tek başına eşik.
        if let Some(id) = self
            .players
            .iter()
            .find(|p| p.alive && p.tiles as f64 >= threshold)
            .map(|p| p.id)
        {
            let group = if self.rules.coalition_win || self.rules.team_mode() {
                self.coalition(id)
            } else {
                vec![id]
            };
            self.finish(group, report);
            return;
        }
        if self.rules.coalition_win || self.rules.team_mode() {
            // Takımın toprağı ya da sağ kalanların hepsi tek koalisyonda.
            for &id in &living {
                let group = self.coalition(id);
                if group.len() < 2 {
                    continue;
                }
                let land: f64 = group
                    .iter()
                    .filter_map(|&p| self.player(p))
                    .map(|p| p.tiles as f64)
                    .sum();
                let everyone = living.iter().all(|p| group.contains(p));
                // Toprak toplamı yalnız takım oyununda sayılır; serbest oyunda
                // yapay zekâ ittifakları oyunu erkenden bitiriyordu (512×320,
                // 3 dk). Orada ortak zafer, sağ kalan herkes müttefikse olur.
                let team_land = self.rules.team_mode() && land >= threshold;
                if team_land || (everyone && self.players.len() > 1) {
                    self.finish(group, report);
                    return;
                }
            }
        }
        if living.len() == 1 && self.players.len() > 1 {
            self.finish(living, report);
        }
    }

    /// Oyuncu ve ona ittifakla bağlı herkes (ittifak zinciri), sağ olanlar.
    pub fn coalition(&self, id: PlayerId) -> Vec<PlayerId> {
        let mut group = vec![id];
        let mut i = 0;
        while i < group.len() {
            let p = group[i];
            for a in self.diplomacy().allies_of(p) {
                if !group.contains(&a) && self.player(a).is_some_and(|x| x.alive) {
                    group.push(a);
                }
            }
            i += 1;
        }
        group
    }

    /// Oyunu bitirir; kazanan koalisyonun en büyük toprağı olan üyesidir.
    fn finish(&mut self, group: Vec<PlayerId>, report: &mut TickReport) {
        let lead = group
            .iter()
            .copied()
            .max_by_key(|&p| (self.player(p).map_or(0, |x| x.tiles), std::cmp::Reverse(p)))
            .unwrap_or(group[0]);
        self.winner = Some(lead);
        self.winners = group;
        self.phase = GamePhase::Over;
        report.winner = Some(lead);
    }

    /// Sahipliği değiştirir; karedeki yapıyı devralır veya yıkar.
    pub fn conquer(&mut self, tile: u32, new_owner: PlayerId) {
        let old = self.owner[tile as usize];
        if old == new_owner {
            return;
        }
        self.set_owner(tile, new_owner);

        if old != NO_PLAYER {
            let mut captured: Vec<usize> = Vec::new();
            for (i, u) in self.units.iter().enumerate() {
                if u.tile == tile && u.owner == old {
                    captured.push(i);
                }
            }
            for i in captured.into_iter().rev() {
                let under = self.units[i].is_under_construction();
                let kind = self.units[i].kind;
                if under {
                    self.units.remove(i);
                    let p = &mut self.players[old as usize];
                    match kind {
                        UnitKind::City => p.built_cities = p.built_cities.saturating_sub(1),
                        UnitKind::DefensePost => {
                            p.built_defense_posts = p.built_defense_posts.saturating_sub(1);
                        }
                        UnitKind::Port => p.built_ports = p.built_ports.saturating_sub(1),
                        UnitKind::MissileSilo => {
                            p.built_silos = p.built_silos.saturating_sub(1);
                        }
                        UnitKind::SamLauncher => p.built_sams = p.built_sams.saturating_sub(1),
                    }
                } else {
                    self.units[i].owner = new_owner;
                }
            }
            if self.players[old as usize].tiles == 0 {
                self.eliminate(old);
            }
        }
        self.annex_enclosed_neutral(tile, new_owner);
    }

    /// Dört yanı da aynı oyuncunun olan tek tarafsız kare o oyuncuya katılır.
    /// Saldırının askeri biterken içeride kalan boşluklar böylece kapanır.
    fn annex_enclosed_neutral(&mut self, tile: u32, player: PlayerId) {
        if player == NO_PLAYER {
            return;
        }
        let mut buf = [0u32; 4];
        let n = self.map.neighbors4(tile, &mut buf);
        for &nb in &buf[..n] {
            if self.owner[nb as usize] != NO_PLAYER || !self.is_conquerable(nb) {
                continue;
            }
            let mut nb_buf = [0u32; 4];
            let m = self.map.neighbors4(nb, &mut nb_buf);
            if m == 4
                && nb_buf[..m]
                    .iter()
                    .all(|&x| self.owner[x as usize] == player)
            {
                self.set_owner(nb, player);
            }
        }
    }

    pub(crate) fn set_owner(&mut self, tile: u32, new_owner: PlayerId) {
        let old = self.owner[tile as usize];
        if old == new_owner {
            return;
        }
        if old != NO_PLAYER {
            let p = &mut self.players[old as usize];
            p.tiles = p.tiles.saturating_sub(1);
            if self.map.is_shoreline(tile) {
                self.shores[old as usize].remove(&tile);
            }
        }
        self.owner[tile as usize] = new_owner;
        if self.changed.len() != self.owner.len() {
            self.changed = vec![0; self.owner.len()];
        }
        self.changed[tile as usize] = Self::stamp(self.tick);
        if new_owner != NO_PLAYER {
            self.players[new_owner as usize].tiles += 1;
            if self.map.is_shoreline(tile) {
                self.shores[new_owner as usize].insert(tile);
            }
        }
        let affected = [old, new_owner];
        for p in affected {
            if p != NO_PLAYER {
                self.refresh_border_around(p, tile);
            }
        }
    }

    fn refresh_border_around(&mut self, p: PlayerId, tile: u32) {
        let mut buf = [0u32; 4];
        let mut consider = [0u32; 5];
        consider[0] = tile;
        let n = self.map.neighbors4(tile, &mut buf);
        consider[1..=n].copy_from_slice(&buf[..n]);
        for &t in &consider[..=n] {
            if !self.map.is_land(t) || self.map.is_impassable(t) {
                self.borders[p as usize].remove(&t);
                continue;
            }
            if self.owner_at(t) != Some(p) {
                self.borders[p as usize].remove(&t);
                continue;
            }
            let mut nb_buf = [0u32; 4];
            let m = self.map.neighbors4(t, &mut nb_buf);
            let edge = nb_buf[..m].iter().any(|&nb| {
                self.map.is_land(nb) && !self.map.is_impassable(nb) && self.owner_at(nb) != Some(p)
            });
            if edge {
                self.borders[p as usize].insert(t);
            } else {
                self.borders[p as usize].remove(&t);
            }
        }
    }

    /// Saldırı başlatır; `ratio` gönderilen ordunun oranıdır. Aynı hedefe
    /// süren bir saldırı varsa askerler ona eklenir.
    pub fn attack_with_ratio(
        &mut self,
        attacker: PlayerId,
        target: Option<PlayerId>,
        ratio: f64,
    ) -> Result<(), ActionError> {
        self.attack_toward(attacker, target, ratio, None)
    }

    /// Hedefli saldırı: `focus` verilirse cephe o kareye doğru kama gibi
    /// ilerler; odağa uzak kanatlar geride kalır. Süren saldırıya eklenirse
    /// odak güncellenir.
    pub fn attack_toward(
        &mut self,
        attacker: PlayerId,
        target: Option<PlayerId>,
        ratio: f64,
        focus: Option<u32>,
    ) -> Result<(), ActionError> {
        if self.phase != GamePhase::Playing {
            return Err(ActionError::NotPlaying);
        }
        let troops = match self.player(attacker) {
            Some(p) if p.alive => p.troops,
            _ => return Err(ActionError::Dead),
        };
        self.check_target(attacker, target)?;
        let send = troops * ratio.clamp(0.01, 1.0);
        if send < 100.0 {
            return Err(ActionError::NotEnoughTroops);
        }
        if let Some(idx) = self
            .attacks
            .iter()
            .position(|a| a.attacker == attacker && a.target == target && a.plan == Plan::Spread)
        {
            let mut attacks = std::mem::take(&mut self.attacks);
            attacks[idx].troops += send;
            if focus.is_some() && attacks[idx].focus != focus {
                attacks[idx].focus = focus;
                attacks[idx].refresh(self);
            }
            self.attacks = attacks;
            self.players[attacker as usize].troops -= send;
            return Ok(());
        }
        let mut a = Attack::new(attacker, target, send);
        a.focus = focus;
        a.refresh(self);
        if !a.has_front() {
            return Err(ActionError::NoBorder);
        }
        self.players[attacker as usize].troops -= send;
        self.attacks.push(a);
        self.note_aggression(attacker, target);
        Ok(())
    }

    /// Hücum ya da bölge planının sınırı. `None`: yayılma planı ya da
    /// saldırganın sınırı yok.
    pub fn plan_zone(
        &self,
        attacker: PlayerId,
        plan: Plan,
        center: u32,
        radius: u16,
    ) -> Option<Zone> {
        let (radius, corridor) = match plan {
            Plan::Spread => return None,
            Plan::Strike => (3, 2.5),
            Plan::Zone => (radius.max(2), 2.0),
        };
        let (cx, cy) = (self.map.x(center) as i64, self.map.y(center) as i64);
        let origin = self.border_tiles_of(attacker).min_by_key(|&t| {
            let dx = self.map.x(t) as i64 - cx;
            let dy = self.map.y(t) as i64 - cy;
            (dx * dx + dy * dy, t)
        })?;
        Some(Zone {
            center,
            radius,
            origin,
            corridor,
        })
    }

    /// Planı oyunun bir kopyasında `troops` askerle oynatır: harcanan asker,
    /// alınan kare, plan asker tükenmeden bitip merkeze ulaştı mı.
    fn rehearse(
        &self,
        attacker: PlayerId,
        target: Option<PlayerId>,
        plan: Plan,
        zone: Zone,
        troops: f64,
    ) -> (f64, u32, bool) {
        let mut g = self.clone();
        g.attacks.clear();
        let mut a = Attack::new(attacker, target, troops);
        a.plan = plan;
        a.zone = Some(zone);
        a.focus = Some(zone.center);
        a.refresh(&mut g);
        let before = g.players[attacker as usize].tiles;
        let mut finished = false;
        for _ in 0..6000 {
            if !a.step(&mut g) {
                finished = a.troops >= 1.0;
                break;
            }
            g.tick += 1;
        }
        let taken = g.players[attacker as usize].tiles.saturating_sub(before);
        let reached = finished && g.owner_at(zone.center) == Some(attacker);
        (troops - a.troops.max(0.0), taken, reached)
    }

    /// Hücum ya da bölge planı için gereken askeri provayla tahmin eder.
    pub fn estimate_plan(
        &self,
        attacker: PlayerId,
        target: Option<PlayerId>,
        plan: Plan,
        center: u32,
        radius: u16,
    ) -> Option<PlanEstimate> {
        let zone = self.plan_zone(attacker, plan, center, radius)?;
        let have = self.player(attacker)?.troops;
        if have < 100.0 {
            return None;
        }
        // Önce eldeki bütün askerle: yol açık mı, kabaca ne harcanır.
        let (used, tiles, reaches) = self.rehearse(attacker, target, plan, zone, have);
        if !reaches {
            return Some(PlanEstimate {
                troops: have,
                tiles,
                reaches: false,
                affordable: false,
            });
        }
        // Az askerle saldırı daha pahalıdır (savunma oranı); gereken miktara
        // birkaç provayla yaklaş.
        let mut send = (used * 1.2).max(100.0);
        let mut taken = tiles;
        let mut ok = false;
        for _ in 0..5 {
            if send >= have {
                break;
            }
            let (_, t, done) = self.rehearse(attacker, target, plan, zone, send);
            if done {
                taken = t;
                ok = true;
                break;
            }
            send *= 1.35;
        }
        // Prova tutmadıysa eldeki bütün asker gerekir (ilk prova onunla bitti).
        let troops = if ok { send * 1.1 } else { have };
        Some(PlanEstimate {
            troops,
            tiles: taken,
            reaches: true,
            affordable: troops <= have * 1.0001,
        })
    }

    /// Hücum ya da bölge saldırısı: `troops` askerle ayrı bir saldırı açar
    /// (süren yayılmaya eklenmez). Plan bitince artan asker geri döner.
    pub fn attack_plan(
        &mut self,
        attacker: PlayerId,
        target: Option<PlayerId>,
        plan: Plan,
        center: u32,
        radius: u16,
        troops: f64,
    ) -> Result<(), ActionError> {
        if self.phase != GamePhase::Playing {
            return Err(ActionError::NotPlaying);
        }
        let have = match self.player(attacker) {
            Some(p) if p.alive => p.troops,
            _ => return Err(ActionError::Dead),
        };
        if plan == Plan::Spread {
            return self.attack_toward(attacker, target, troops / have.max(1.0), Some(center));
        }
        self.check_target(attacker, target)?;
        let send = troops.min(have);
        if send < 100.0 {
            return Err(ActionError::NotEnoughTroops);
        }
        let zone = self
            .plan_zone(attacker, plan, center, radius)
            .ok_or(ActionError::NoBorder)?;
        let mut a = Attack::new(attacker, target, send);
        a.plan = plan;
        a.zone = Some(zone);
        a.focus = Some(center);
        a.refresh(self);
        if !a.has_front() {
            return Err(ActionError::NoBorder);
        }
        self.players[attacker as usize].troops -= send;
        self.attacks.push(a);
        self.note_aggression(attacker, target);
        Ok(())
    }

    pub fn attack(
        &mut self,
        attacker: PlayerId,
        target: Option<PlayerId>,
    ) -> Result<(), ActionError> {
        let ratio = if self
            .player(attacker)
            .is_some_and(|p| p.kind == PlayerKind::Human)
        {
            self.rules.human_attack_ratio
        } else {
            self.rules.bot_attack_ratio
        };
        self.attack_with_ratio(attacker, target, ratio)
    }

    pub fn build_at(
        &mut self,
        player: PlayerId,
        what: Buildable,
        tile: u32,
    ) -> Result<(), ActionError> {
        if self.phase != GamePhase::Playing {
            return Err(ActionError::NotPlaying);
        }
        let (gold, used) = {
            let p = self.player(player).ok_or(ActionError::Dead)?;
            if !p.alive {
                return Err(ActionError::Dead);
            }
            (p.gold, p.built(what))
        };
        if self.owner_at(tile) != Some(player) || self.map.is_impassable(tile) {
            return Err(ActionError::NotOwned);
        }
        if what == Buildable::Port
            && (!self.map.is_shoreline(tile)
                || self.map.sea_nav().adjacent_water(&self.map, tile).is_none())
        {
            return Err(ActionError::NotShore);
        }
        if self.unit_at_tile(tile) || self.site_at(tile).is_some() {
            return Err(ActionError::Occupied);
        }
        let limit = match what {
            Buildable::City => self.rules.max_cities,
            Buildable::DefensePost => self.rules.max_defense_posts,
            Buildable::Port => self.rules.max_ports,
            Buildable::MissileSilo => self.rules.max_silos,
            Buildable::SamLauncher => self.rules.max_sams,
        };
        if used >= limit {
            return Err(ActionError::LimitReached);
        }
        let cost = what.gold_cost(used);
        if gold < cost {
            return Err(ActionError::NotEnoughGold);
        }
        let min2 = (self.rules.structure_min_dist * self.rules.structure_min_dist) as i64;
        let x = self.map.x(tile) as i64;
        let y = self.map.y(tile) as i64;
        for u in &self.units {
            let dx = self.map.x(u.tile) as i64 - x;
            let dy = self.map.y(u.tile) as i64 - y;
            if dx * dx + dy * dy < min2 {
                return Err(ActionError::TooClose);
            }
        }
        let p = &mut self.players[player as usize];
        p.gold -= cost;
        match what {
            Buildable::City => p.built_cities += 1,
            Buildable::DefensePost => p.built_defense_posts += 1,
            Buildable::Port => p.built_ports += 1,
            Buildable::MissileSilo => p.built_silos += 1,
            Buildable::SamLauncher => p.built_sams += 1,
        }
        let u = Unit {
            id: self.next_unit,
            kind: what.unit_kind(),
            owner: player,
            tile,
            build_left: what.build_ticks(&self.rules),
            cooldown: 0,
        };
        self.next_unit += 1;
        self.units.push(u);
        Ok(())
    }

    /// Yapay zekâ için uygun bir inşaat karesi seçer.
    pub fn auto_build_tile(&mut self, player: PlayerId, what: Buildable) -> Option<u32> {
        let min2 = (self.rules.structure_min_dist * self.rules.structure_min_dist) as i64;
        let mut candidates: Vec<u32> = if what == Buildable::Port {
            let mut shores: Vec<u32> = self.shore_tiles_of(player).collect();
            shores.sort_unstable();
            // Okyanus kıyılarını iç göllere tercih et.
            let ocean_shores: Vec<u32> = shores
                .iter()
                .copied()
                .filter(|&t| self.map.sea_nav().adjacent_ocean(&self.map, t).is_some())
                .collect();
            if ocean_shores.is_empty() {
                shores
            } else {
                ocean_shores
            }
        } else {
            self.tiles_of(player).collect()
        };
        // Büyük ülkede yüz binlerce kare olabilir: yalnız 400'ü seçilir.
        self.rng.sample_front(&mut candidates, 400);
        candidates.truncate(400);
        for t in candidates {
            if self.unit_at_tile(t) || self.site_at(t).is_some() {
                continue;
            }
            let x = self.map.x(t) as i64;
            let y = self.map.y(t) as i64;
            let ok = self.units.iter().all(|u| {
                let dx = self.map.x(u.tile) as i64 - x;
                let dy = self.map.y(u.tile) as i64 - y;
                dx * dx + dy * dy >= min2
            });
            if !ok {
                continue;
            }
            // Şehirler iç bölgede, savunma noktaları sınırda, limanlar gezilebilir kıyıda olsun.
            match what {
                Buildable::City => {
                    if !self.borders[player as usize].contains(&t) {
                        return Some(t);
                    }
                }
                Buildable::DefensePost => {
                    if self.borders[player as usize].contains(&t) {
                        return Some(t);
                    }
                }
                // Silo ve SAM iç bölgede, sınırdan uzakta.
                Buildable::MissileSilo | Buildable::SamLauncher => {
                    if !self.borders[player as usize].contains(&t) {
                        return Some(t);
                    }
                }
                Buildable::Port => {
                    if self.map.is_shoreline(t)
                        && self.map.sea_nav().adjacent_water(&self.map, t).is_some()
                    {
                        return Some(t);
                    }
                }
            }
        }
        None
    }

    pub fn active_defense_post_near(&self, tile: u32, player: PlayerId) -> bool {
        let r2 = (self.rules.defense_post_range * self.rules.defense_post_range) as i64;
        let x = self.map.x(tile) as i64;
        let y = self.map.y(tile) as i64;
        self.units.iter().any(|u| {
            u.owner == player && u.kind == UnitKind::DefensePost && !u.is_under_construction() && {
                let dx = self.map.x(u.tile) as i64 - x;
                let dy = self.map.y(u.tile) as i64 - y;
                dx * dx + dy * dy <= r2
            }
        })
    }

    /// OpenFront'un saldırı kayıp formülü (bkz. docs/MECHANICS.md).
    pub(crate) fn attack_logic(
        &mut self,
        a: &Attack,
        tile: u32,
        border_size: f64,
    ) -> (f64, f64, f64) {
        const BASE: f64 = 0.463;
        const DENSITY: f64 = 0.0039;
        const CHEAPEST: f64 = 0.6;
        const SPEED_DIV: f64 = 8.55;
        const MIDPOINT: f64 = 300_000.0;

        let (mag0, tile_cost0) = match self.map.terrain(tile) {
            Terrain::Plains => (80.0, 16.5),
            Terrain::Highland => (100.0, 20.0),
            Terrain::Mountain => (120.0, 25.0),
            _ => (80.0, 16.5),
        };
        let mut mag = mag0;
        let mut tile_cost = tile_cost0;

        let defender = a.target;
        if let Some(d) = defender {
            let (loss, speed) = self.defense_modifiers(tile, d);
            mag *= loss;
            tile_cost *= speed;
        }
        let (slope_loss, slope_speed) = self.slope_modifiers(a.attacker, tile);
        mag *= slope_loss;
        tile_cost *= slope_speed;
        // Nehir: kayıp gibi süre de artar. Süre çarpanı aşağıda, tarafsız
        // topraktaki alt sınır kırpmasından sonra uygulanır; yoksa büyük ordu
        // nehri hiç hissetmezdi.
        let (river_loss, river_speed) = self.river_modifiers(tile);
        // Serpinti nehir gibi davranır: kayıp ve süre artar.
        let (fall_loss, fall_speed) = self.fallout_modifiers(tile);
        let river_speed = river_speed * fall_speed;
        mag *= river_loss * fall_loss;
        if defender.is_some() {
            // İkmal: düşman toprağında derinleştikçe kayıp artar, cephe yavaşlar.
            let f = self.rules.supply_factor(a.depth_of(self, tile));
            mag *= f;
            tile_cost *= 1.0 + (f - 1.0) * 0.5;
        }

        let atk_tiles = self.players[a.attacker as usize].tiles;
        let atk_kind = self.players[a.attacker as usize].kind;

        if defender.is_none() {
            let budget = border_size * 2.0;
            let loss = mag
                / if atk_kind == PlayerKind::Bot {
                    10.0
                } else {
                    5.0
                };
            let frac =
                ((2000.0 * tile_cost) / a.troops.max(1.0)).clamp(5.0, 100.0) / budget * river_speed;
            return (loss, 0.0, frac);
        }

        let d = defender.unwrap();
        let def_troops = self.players[d as usize].troops;
        let def_tiles = self.players[d as usize].tiles.max(1);

        if (atk_kind == PlayerKind::Human || atk_kind == PlayerKind::Nation)
            && self.players[d as usize].kind == PlayerKind::Bot
        {
            mag *= 0.7;
        }

        let large = |tiles: f64, depth: f64| 1.0 - depth * sigmoid(tiles.ln(), 2.5, MIDPOINT.ln());
        let large_atk = large(atk_tiles as f64, 0.7);
        let large_def = large(self.players[d as usize].tiles as f64, 0.3);

        let def_loss = def_troops / def_tiles as f64;
        let ratio = def_troops / a.troops.max(1.0);
        let atk_loss =
            mag * ratio.clamp(CHEAPEST, 2.0) * (BASE * large_atk * large_def + DENSITY * def_loss);

        let speed_cost = ratio.clamp(0.82, 7.5).min(50.0) / SPEED_DIV;
        let large_atk_speed = large(atk_tiles as f64, 0.73);
        let frac = speed_cost * tile_cost * large_atk_speed * large_def / border_size * river_speed;
        (atk_loss, def_loss, frac)
    }

    /// `target`'ın elindeki (None: sahipsiz) ve oyuncunun toprağına yaklaşık
    /// `max_dist` kareden yakın en yakın stratejik nokta.
    ///
    /// Her noktanın çevresi 4 karelik ızgarayla taranır; maliyet imparatorluğun
    /// büyüklüğünden bağımsızdır (nokta başına en çok ~900 okuma) ve sonuç
    /// sıralamaya bağlı değildir.
    pub fn nearest_site_for(
        &self,
        player: PlayerId,
        target: Option<PlayerId>,
        max_dist: u32,
    ) -> Option<u32> {
        const STEP: usize = 4;
        let want = target.unwrap_or(NO_PLAYER);
        let r = max_dist as i64;
        let (w, h) = (self.map.width() as i64, self.map.height() as i64);
        let mut best: Option<(i64, u32)> = None;
        for s in &self.sites {
            if self.owner[s.tile as usize] != want {
                continue;
            }
            let sx = self.map.x(s.tile) as i64;
            let sy = self.map.y(s.tile) as i64;
            let mut d_min: Option<i64> = None;
            for dy in (-r..=r).step_by(STEP) {
                let y = sy + dy;
                if y < 0 || y >= h {
                    continue;
                }
                for dx in (-r..=r).step_by(STEP) {
                    let x = sx + dx;
                    if x < 0 || x >= w {
                        continue;
                    }
                    let d = dx * dx + dy * dy;
                    if d > r * r || d_min.is_some_and(|m| d >= m) {
                        continue;
                    }
                    if self.owner[(y * w + x) as usize] == player {
                        d_min = Some(d);
                    }
                }
            }
            if let Some(d) = d_min
                && best.is_none_or(|(bd, bt)| (d, s.tile) < (bd, bt))
            {
                best = Some((d, s.tile));
            }
        }
        best.map(|(_, t)| t)
    }

    /// Yapay zekâ için: sınırdaki düşman oyuncular ve temas kareleri.
    pub fn enemy_contacts(&self, player: PlayerId) -> Vec<(PlayerId, u32)> {
        let mut buf = [0u32; 4];
        let mut out = Vec::new();
        let mut seen = HashSet::new();
        for tile in self.border_tiles_of(player) {
            let n = self.map.neighbors4(tile, &mut buf);
            for &nb in &buf[..n] {
                if let Some(o) = self.owner_at(nb)
                    && o != player
                    && seen.insert((o, nb >> 4))
                {
                    out.push((o, nb));
                }
            }
        }
        out
    }
}

fn sigmoid(x: f64, steepness: f64, midpoint: f64) -> f64 {
    1.0 / (1.0 + (-steepness * (x - midpoint)).exp())
}
