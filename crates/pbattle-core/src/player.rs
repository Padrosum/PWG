use crate::PlayerId;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum PlayerKind {
    Human,
    Nation,
    Bot,
}

impl PlayerKind {
    pub fn is_ai(self) -> bool {
        !matches!(self, Self::Human)
    }
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct Player {
    pub id: PlayerId,
    pub kind: PlayerKind,
    pub name: String,
    pub color: u32,
    pub troops: f64,
    pub gold: f64,
    pub tiles: u32,
    pub alive: bool,
    pub spawned: bool,
    pub spawn_tile: Option<u32>,
    pub immunity_until: u64,
    pub built_cities: u32,
    pub built_defense_posts: u32,
    pub built_ports: u32,
    /// Ticaret gelirinin tick başına kayan ortalaması.
    #[serde(default)]
    pub trade_rate: f64,
    /// Oyun boyunca ticaretten kazanılan altın.
    #[serde(default)]
    pub trade_total: f64,
}

impl Player {
    pub fn new(id: PlayerId, kind: PlayerKind, name: String, color: u32) -> Self {
        Self {
            id,
            kind,
            name,
            color,
            troops: 0.0,
            gold: 0.0,
            tiles: 0,
            alive: true,
            spawned: false,
            spawn_tile: None,
            immunity_until: 0,
            built_cities: 0,
            built_defense_posts: 0,
            built_ports: 0,
            trade_rate: 0.0,
            trade_total: 0.0,
        }
    }

    pub fn is_immune(&self, tick: u64) -> bool {
        tick < self.immunity_until
    }
}
