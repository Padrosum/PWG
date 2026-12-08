//! Kural sabitleri. Değerler OpenFront motorunun `Config`/`EngineConfig`
//! dosyalarından uyarlanmıştır; ayrıntı ve gerekçe `docs/MECHANICS.md`.

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Difficulty {
    Easy,
    Normal,
    Hard,
}

impl Difficulty {
    /// Yapay zekâ ordusunun üst sınırına çarpan.
    pub fn nation_troop_scale(self) -> f64 {
        match self {
            Self::Easy => 0.5,
            Self::Normal => 0.75,
            Self::Hard => 1.0,
        }
    }

    pub fn nation_start_troops(self) -> f64 {
        match self {
            Self::Easy => 12_500.0,
            Self::Normal => 18_750.0,
            Self::Hard => 25_000.0,
        }
    }

    pub fn nation_growth_scale(self) -> f64 {
        match self {
            Self::Easy => 0.9,
            Self::Normal => 0.95,
            Self::Hard => 1.0,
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
        }
    }
}

impl Rules {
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
