//! Kural sabitleri. Değerler OpenFront motorunun `Config`/`EngineConfig`
//! dosyalarından uyarlanmıştır; ayrıntı ve gerekçe `docs/MECHANICS.md`.

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Difficulty {
    Easy,
    Normal,
    Hard,
    /// Uluslar daha sık düşünür, daha az yedek tutar ve insan oyuncuyu kollar.
    Brutal,
}

impl Difficulty {
    pub const ALL: [Difficulty; 4] = [Self::Easy, Self::Normal, Self::Hard, Self::Brutal];

    pub fn name(self) -> &'static str {
        match self {
            Self::Easy => "Kolay",
            Self::Normal => "Normal",
            Self::Hard => "Zor",
            Self::Brutal => "Acımasız",
        }
    }

    /// Yapay zekâ ordusunun üst sınırına çarpan.
    pub fn nation_troop_scale(self) -> f64 {
        match self {
            Self::Easy => 0.5,
            Self::Normal => 0.75,
            Self::Hard => 1.0,
            Self::Brutal => 1.25,
        }
    }

    pub fn nation_start_troops(self) -> f64 {
        match self {
            Self::Easy => 12_500.0,
            Self::Normal => 18_750.0,
            Self::Hard => 25_000.0,
            Self::Brutal => 31_250.0,
        }
    }

    pub fn nation_growth_scale(self) -> f64 {
        match self {
            Self::Easy => 0.9,
            Self::Normal => 0.95,
            Self::Hard => 1.0,
            Self::Brutal => 1.06,
        }
    }
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct Rules {
    /// Bir saniyedeki simülasyon adımı (10 Hz).
    pub tick_hz: u32,
    /// Oyuncunun doğma süresi (saniye).
    pub spawn_seconds: u32,
    /// Doğduktan sonra dokunulmazlık (saniye).
    pub spawn_immunity_seconds: u32,
    /// Kazanmak için gereken kara oranı.
    pub win_land_ratio: f64,
    /// Elle saldırıda ordunun gönderilen oranı.
    pub human_attack_ratio: f64,
    /// Bot saldırısında gönderilen oran.
    pub bot_attack_ratio: f64,
    pub starting_troops: f64,
    pub human_gold_per_tick: f64,
    pub bot_gold_per_tick: f64,
    pub max_gold: f64,
    pub city_troop_cap: f64,
    pub max_cities: u32,
    pub max_defense_posts: u32,
    pub max_ports: u32,
    pub max_warships: u32,
    pub defense_post_range: u32,
    pub defense_post_defense_bonus: f64,
    pub defense_post_speed_bonus: f64,
    pub structure_min_dist: u32,
    pub city_build_ticks: u32,
    pub defense_post_build_ticks: u32,
    pub port_build_ticks: u32,
    pub port_gold_per_tick: f64,
    pub transport_speed: f32,
    pub port_transport_speed_bonus: f32,
    pub transport_hp: f32,
    pub warship_speed: f32,
    pub warship_hp: f32,
    pub warship_range: f32,
    pub warship_patrol_radius: f32,
    pub warship_damage: f32,
    pub warship_reload_ticks: u32,
    pub warship_regen_delay: u32,
    pub warship_regen_per_tick: f32,
    pub shell_speed: f32,
    pub instant_conquest_tiles: u32,
    pub difficulty: Difficulty,
    /// Altın madeni başına tick geliri.
    #[serde(default = "d_mine_gold")]
    pub mine_gold_per_tick: f64,
    /// Kasaba başına ordu üst sınırı artışı.
    #[serde(default = "d_town_cap")]
    pub town_troop_cap: f64,
    /// Kalenin etki yarıçapı (kare).
    #[serde(default = "d_fort_range")]
    pub fort_range: u32,
    #[serde(default = "d_fort_defense")]
    pub fort_defense_bonus: f64,
    #[serde(default = "d_fort_speed")]
    pub fort_speed_bonus: f64,
    /// Yokuş yukarı saldırıda yükseklik farkı başına kayıp artışı.
    #[serde(default = "d_uphill_loss")]
    pub uphill_loss_per_step: f64,
    /// Hedefli saldırıda odaktan uzaklık başına öncelik gecikmesi (tick).
    #[serde(default = "d_focus_weight")]
    pub attack_focus_weight: f64,
    /// Nehir karesini almanın kayıp ve süre çarpanları.
    #[serde(default = "d_river_mult")]
    pub river_loss_mult: f64,
    #[serde(default = "d_river_speed")]
    pub river_speed_mult: f64,
    /// Sahip olunan nehir karesi başına tick geliri (verimli vadiler).
    #[serde(default = "d_river_gold")]
    pub river_gold_per_tile: f64,
    /// İkmal menzili: düşman toprağında bu derinliğe kadar ceza yok. 0 kapalı.
    #[serde(default = "d_supply_range")]
    pub supply_range: u32,
    /// Menzil başına kayıp artışı (menzilin iki katında `1 + penalty`).
    #[serde(default = "d_supply_penalty")]
    pub supply_penalty: f64,
    /// İkmal çarpanının tavanı.
    #[serde(default = "d_supply_max")]
    pub supply_max: f64,
    /// Stratejik nokta sayısı çarpanı.
    #[serde(default = "d_one")]
    pub site_density: f64,

    // Ekonomi.
    /// Toprak geliri: `√kare × bu` (kabileye yarısı).
    #[serde(default = "d_one")]
    pub land_gold_per_sqrt_tile: f64,
    /// Her limanın ticaret seferi aralığı (tick).
    #[serde(default = "d_trade_interval")]
    pub trade_interval_ticks: u32,
    /// Liman başına aynı anda en çok ticaret gemisi.
    #[serde(default = "d_trade_per_port")]
    pub trade_ships_per_port: u32,
    #[serde(default = "d_trade_base")]
    pub trade_gold_base: f64,
    /// Rotanın her karesi için yüke eklenen altın.
    #[serde(default = "d_trade_per_tile")]
    pub trade_gold_per_tile: f64,
    /// Müttefikle ticaret çarpanı.
    #[serde(default = "d_trade_ally")]
    pub trade_ally_bonus: f64,
    #[serde(default = "d_trade_speed")]
    pub trade_ship_speed: f32,
    #[serde(default = "d_trade_hp")]
    pub trade_ship_hp: f32,

    // Diplomasi.
    /// İttifak süresi (tick).
    #[serde(default = "d_alliance_ticks")]
    pub alliance_ticks: u64,
    /// Son bu kadar tickte uzatma teklif edilebilir.
    #[serde(default = "d_alliance_renew")]
    pub alliance_renew_ticks: u64,
    /// Teklifin cevap süresi.
    #[serde(default = "d_alliance_request")]
    pub alliance_request_ticks: u64,
    /// Ret sonrası aynı ulusa yeniden teklif yasağı.
    #[serde(default = "d_alliance_cooldown")]
    pub alliance_cooldown_ticks: u64,
    #[serde(default = "d_max_alliances")]
    pub max_alliances: u32,
    /// Hain damgasının süresi.
    #[serde(default = "d_traitor_ticks")]
    pub traitor_ticks: u64,
    /// Haine saldıranın kayıp çarpanı (<1: hain zayıf savunur).
    #[serde(default = "d_traitor_defense")]
    pub traitor_defense_mult: f64,
}

fn d_trade_interval() -> u32 {
    120
}
fn d_trade_per_port() -> u32 {
    2
}
fn d_trade_base() -> f64 {
    4_000.0
}
fn d_trade_per_tile() -> f64 {
    60.0
}
fn d_trade_ally() -> f64 {
    1.25
}
fn d_trade_speed() -> f32 {
    1.1
}
fn d_trade_hp() -> f32 {
    260.0
}
fn d_alliance_ticks() -> u64 {
    3_000
}
fn d_alliance_renew() -> u64 {
    600
}
fn d_alliance_request() -> u64 {
    150
}
fn d_alliance_cooldown() -> u64 {
    600
}
fn d_max_alliances() -> u32 {
    3
}
fn d_traitor_ticks() -> u64 {
    450
}
fn d_traitor_defense() -> f64 {
    0.5
}

fn d_mine_gold() -> f64 {
    40.0
}
fn d_town_cap() -> f64 {
    120_000.0
}
fn d_fort_range() -> u32 {
    18
}
fn d_fort_defense() -> f64 {
    3.0
}
fn d_fort_speed() -> f64 {
    2.0
}
fn d_uphill_loss() -> f64 {
    0.04
}
fn d_focus_weight() -> f64 {
    0.6
}
fn d_river_mult() -> f64 {
    1.8
}
fn d_river_speed() -> f64 {
    3.0
}
fn d_river_gold() -> f64 {
    0.5
}
fn d_supply_range() -> u32 {
    35
}
fn d_supply_penalty() -> f64 {
    1.0
}
fn d_supply_max() -> f64 {
    3.0
}
fn d_one() -> f64 {
    1.0
}

impl Default for Rules {
    fn default() -> Self {
        Self {
            tick_hz: 10,
            spawn_seconds: 20,
            spawn_immunity_seconds: 10,
            win_land_ratio: 0.80,
            human_attack_ratio: 0.20,
            bot_attack_ratio: 0.05,
            starting_troops: 25_000.0,
            human_gold_per_tick: 100.0,
            bot_gold_per_tick: 50.0,
            max_gold: 100_000_000.0,
            city_troop_cap: 250_000.0,
            max_cities: 15,
            max_defense_posts: 10,
            max_ports: 10,
            max_warships: 10,
            defense_post_range: 30,
            defense_post_defense_bonus: 5.0,
            defense_post_speed_bonus: 3.0,
            structure_min_dist: 15,
            city_build_ticks: 20,
            defense_post_build_ticks: 50,
            port_build_ticks: 30,
            port_gold_per_tick: 30.0,
            transport_speed: 1.25,
            port_transport_speed_bonus: 1.25,
            transport_hp: 220.0,
            warship_speed: 1.15,
            warship_hp: 1000.0,
            warship_range: 45.0,
            warship_patrol_radius: 28.0,
            warship_damage: 125.0,
            warship_reload_ticks: 10,
            warship_regen_delay: 50,
            warship_regen_per_tick: 6.0,
            shell_speed: 6.5,
            instant_conquest_tiles: 100,
            difficulty: Difficulty::Normal,
            mine_gold_per_tick: d_mine_gold(),
            town_troop_cap: d_town_cap(),
            fort_range: d_fort_range(),
            fort_defense_bonus: d_fort_defense(),
            fort_speed_bonus: d_fort_speed(),
            uphill_loss_per_step: d_uphill_loss(),
            attack_focus_weight: d_focus_weight(),
            river_loss_mult: d_river_mult(),
            river_speed_mult: d_river_speed(),
            river_gold_per_tile: d_river_gold(),
            supply_range: d_supply_range(),
            supply_penalty: d_supply_penalty(),
            supply_max: d_supply_max(),
            site_density: d_one(),
            land_gold_per_sqrt_tile: d_one(),
            trade_interval_ticks: d_trade_interval(),
            trade_ships_per_port: d_trade_per_port(),
            trade_gold_base: d_trade_base(),
            trade_gold_per_tile: d_trade_per_tile(),
            trade_ally_bonus: d_trade_ally(),
            trade_ship_speed: d_trade_speed(),
            trade_ship_hp: d_trade_hp(),
            alliance_ticks: d_alliance_ticks(),
            alliance_renew_ticks: d_alliance_renew(),
            alliance_request_ticks: d_alliance_request(),
            alliance_cooldown_ticks: d_alliance_cooldown(),
            max_alliances: d_max_alliances(),
            traitor_ticks: d_traitor_ticks(),
            traitor_defense_mult: d_traitor_defense(),
        }
    }
}

impl Rules {
    /// Düşman toprağında `depth` kare ilerlemiş bir cephenin kayıp çarpanı.
    pub fn supply_factor(&self, depth: u32) -> f64 {
        if self.supply_range == 0 || depth <= self.supply_range {
            return 1.0;
        }
        let over = (depth - self.supply_range) as f64 / self.supply_range as f64;
        (1.0 + over * self.supply_penalty).min(self.supply_max.max(1.0))
    }

    pub fn ms_per_tick(&self) -> u64 {
        1000 / self.tick_hz.max(1) as u64
    }

    pub fn spawn_ticks(&self) -> u64 {
        self.spawn_seconds as u64 * self.tick_hz as u64
    }

    pub fn spawn_immunity_ticks(&self) -> u64 {
        self.spawn_immunity_seconds as u64 * self.tick_hz as u64
    }

    /// Bölge sayısına göre ordu üst sınırı (şehir bonusu ayrıca eklenir).
    pub fn troop_cap(&self, tiles: u32, kind: crate::PlayerKind) -> f64 {
        let base = 2.0 * ((tiles as f64).powf(0.6) * 1000.0 + 50_000.0);
        match kind {
            crate::PlayerKind::Bot => base / 3.0,
            crate::PlayerKind::Nation => base * self.difficulty.nation_troop_scale(),
            crate::PlayerKind::Human => base,
        }
    }
}
