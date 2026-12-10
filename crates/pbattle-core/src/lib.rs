//! Deterministik oyun çekirdeği: arazi sahipliği, ordular, saldırılar, binalar.
//!
//! Tasarım OpenFront motorunun kurallarını (bkz. `docs/MECHANICS.md`) yerel,
//! tek oyunculu bir oyuna uyarlar. Simülasyon 100 ms'lik sabit adımlarla ve
//! tohumlanmış PRNG ile ilerler; çizim kodu buraya girmez.

mod attack;
mod config;
mod diplomacy;
mod economy;
mod game;
mod naval;
mod nuclear;
mod player;
mod replay;
mod rng;
mod site;
mod unit;

pub use attack::{Attack, FrontArrow, Plan, Zone};
pub use config::{Difficulty, Rules};
pub use diplomacy::{
    Alliance, AllianceRequest, DiploEvent, Diplomacy, OPINION_MAX, Stance, opinion_word,
};
pub use economy::Income;
pub use game::{ActionError, Game, GamePhase, GameStats, PlanEstimate, TickReport};
pub use naval::{Shell, Ship, ShipKind};
pub use nuclear::{Nuke, NukeKind};
pub use player::{Player, PlayerKind};
pub use replay::{Command, Replay, ReplayCursor};
pub use rng::Pcg32;
pub use site::{Site, SiteKind};
pub use unit::{Buildable, Unit, UnitKind, warship_gold_cost};

pub type PlayerId = u16;
pub const NO_PLAYER: PlayerId = u16::MAX;
