use crate::{PlayerId, Rules};

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum UnitKind {
    City,
    DefensePost,
    Port,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Buildable {
    City,
    DefensePost,
    Port,
}

impl Buildable {
    pub fn unit_kind(self) -> UnitKind {
        match self {
            Self::City => UnitKind::City,
            Self::DefensePost => UnitKind::DefensePost,
            Self::Port => UnitKind::Port,
        }
    }

    pub fn gold_cost(self, built: u32) -> f64 {
        match self {
            Self::City => (125_000.0 * 2f64.powi(built as i32)).min(1_000_000.0),
            Self::DefensePost => (50_000.0 * (built as f64 + 1.0)).min(250_000.0),
            Self::Port => (125_000.0 * 2f64.powi(built as i32)).min(1_000_000.0),
        }
    }

    pub fn build_ticks(self, rules: &Rules) -> u32 {
        match self {
            Self::City => rules.city_build_ticks,
            Self::DefensePost => rules.defense_post_build_ticks,
            Self::Port => rules.port_build_ticks,
        }
    }
}

/// Aktif savaş gemisi sayısına göre yeni savaş gemisi altın maliyeti.
pub fn warship_gold_cost(active_warships: u32) -> f64 {
    (250_000.0 * (active_warships as f64 + 1.0)).min(1_000_000.0)
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct Unit {
    pub id: u32,
    pub kind: UnitKind,
    pub owner: PlayerId,
    pub tile: u32,
    pub build_left: u32,
}

impl Unit {
    pub fn is_under_construction(&self) -> bool {
        self.build_left > 0
    }
}
