//! Deterministik tekrar: oyunun başlangıç durumu ve oyuncunun komutları.
//!
//! Simülasyon ve yapay zekâ yalnız oyunun PRNG'sini kullanır; aynı başlangıçtan
//! aynı komutlar aynı tick'lerde verilince oyun birebir yeniden oynanır. Kayıt
//! yalnız insan oyuncunun başarılı eylemlerini tutar, yapay zekâ oynatırken
//! kendi kararlarını yeniden verir.

use crate::{ActionError, Buildable, Game, NukeKind, Plan, PlayerId};

/// İnsan oyuncunun oyunu değiştiren bir eylemi.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Command {
    Spawn {
        tile: u32,
    },
    Attack {
        target: Option<PlayerId>,
        ratio: f64,
        focus: Option<u32>,
    },
    AttackPlan {
        target: Option<PlayerId>,
        plan: Plan,
        center: u32,
        radius: u16,
        troops: f64,
    },
    Build {
        what: Buildable,
        tile: u32,
    },
    Warship {
        water: u32,
    },
    MoveWarship {
        ship: u32,
        water: u32,
    },
    Transport {
        tile: u32,
        ratio: f64,
    },
    Retreat {
        ship: u32,
    },
    Nuke {
        kind: NukeKind,
        tile: u32,
    },
    Propose {
        to: PlayerId,
    },
    Answer {
        from: PlayerId,
        accept: bool,
    },
    Betray {
        victim: PlayerId,
    },
    Embargo {
        on: PlayerId,
        active: bool,
    },
    Donate {
        to: PlayerId,
        gold: f64,
        troops: f64,
    },
}

impl Game {
    /// Komutu insan oyuncu adına uygular.
    pub fn apply(&mut self, cmd: &Command) -> Result<(), ActionError> {
        let me = self.human;
        match *cmd {
            Command::Spawn { tile } => self.spawn_human(tile),
            Command::Attack {
                target,
                ratio,
                focus,
            } => self.attack_toward(me, target, ratio, focus),
            Command::AttackPlan {
                target,
                plan,
                center,
                radius,
                troops,
            } => self.attack_plan(me, target, plan, center, radius, troops),
            Command::Build { what, tile } => self.build_at(me, what, tile),
            Command::Warship { water } => self.build_warship(me, water).map(|_| ()),
            Command::MoveWarship { ship, water } => self.move_warship(me, ship, water),
            Command::Transport { tile, ratio } => {
                self.launch_transport(me, tile, ratio).map(|_| ())
            }
            Command::Retreat { ship } => self.retreat_ship(me, ship),
            Command::Nuke { kind, tile } => self.launch_nuke(me, kind, tile).map(|_| ()),
            Command::Propose { to } => self.propose_alliance(me, to),
            Command::Answer { from, accept } => self.answer_alliance(me, from, accept),
            Command::Betray { victim } => self.betray(me, victim),
            Command::Embargo { on, active } => self.set_embargo(me, on, active),
            Command::Donate { to, gold, troops } => self.donate(me, to, gold, troops),
        }
    }
}

/// Bir oyunun tekrarı: başlangıç durumu ve tick'e göre sıralı komutlar.
#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct Replay {
    pub start: Game,
    /// (komutun verildiği tick, komut). Komut o tick'te, sonraki `tick()`
    /// çağrısından önce uygulanır.
    pub commands: Vec<(u64, Command)>,
}

impl Replay {
    pub fn new(start: Game) -> Self {
        Self {
            start,
            commands: Vec::new(),
        }
    }

    /// Oyunda başarıyla uygulanmış bir komutu kaydeder.
    pub fn record(&mut self, tick: u64, cmd: Command) {
        self.commands.push((tick, cmd));
    }

    /// Son komutun tick'i (kayıt boşsa başlangıç).
    pub fn last_tick(&self) -> u64 {
        self.commands.last().map_or(self.start.tick, |c| c.0)
    }

    /// Oynatma imleci; oyun başlangıçtan (`start.clone()`) yürütülür.
    pub fn cursor(&self) -> ReplayCursor {
        ReplayCursor {
            commands: self.commands.clone(),
            next: 0,
        }
    }
}

/// Tekrarı adım adım oynatır: her `tick()` çağrısından önce
/// `apply_pending` çağrılır (oyunda olduğu sırayla).
pub struct ReplayCursor {
    commands: Vec<(u64, Command)>,
    next: usize,
}

impl ReplayCursor {
    /// Şu anki tick'e ait bekleyen komutları uygular. Kayıttaki komut
    /// oyunda başarılı olmuştu; burada başarısızsa tekrar ayrışmıştır.
    pub fn apply_pending(&mut self, game: &mut Game) -> bool {
        let mut ok = true;
        while let Some((t, cmd)) = self.commands.get(self.next) {
            if *t > game.tick {
                break;
            }
            ok &= game.apply(cmd).is_ok();
            self.next += 1;
        }
        ok
    }

    /// Bütün komutlar uygulandı mı.
    pub fn done(&self) -> bool {
        self.next >= self.commands.len()
    }
}
