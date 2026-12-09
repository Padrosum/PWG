//! Diplomasi: ittifak teklifleri, süreli ittifaklar, ihanet, ambargo, bağış
//! ve uluslar arası tutum. Tutum (`opinion`) bir ulusun ötekine bakışıdır;
//! yapay zekâ teklif kabulünü, ambargoyu ve ihaneti buna göre verir.
//!
//! OpenFront'un ittifak kuralları (teklif, süre, hain damgası, bağış) temel
//! alındı; tutum, ticaret bağı ve ihanetin herkesin gözündeki bedeli
//! Pbattle'ın kendi kuralıdır (bkz. `docs/MECHANICS.md`, "Diplomasi").

use crate::game::{ActionError, Game, GamePhase};
use crate::player::PlayerKind;
use crate::{NO_PLAYER, PlayerId};

/// Tutum sınırı: -100 düşmanca, +100 dostça.
pub const OPINION_MAX: f32 = 100.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Alliance {
    pub a: PlayerId,
    pub b: PlayerId,
    pub since: u64,
    pub until: u64,
}

impl Alliance {
    pub fn has(&self, p: PlayerId) -> bool {
        self.a == p || self.b == p
    }

    pub fn other(&self, p: PlayerId) -> PlayerId {
        if self.a == p { self.b } else { self.a }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct AllianceRequest {
    pub from: PlayerId,
    pub to: PlayerId,
    pub until: u64,
    /// Süren ittifakı uzatma teklifi.
    pub renewal: bool,
}

/// Arayüze ve kayıtlara düşen diplomasi olayları. Kayda girmez; görünüm her
/// karede `take_events` ile boşaltır.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum DiploEvent {
    Requested {
        from: PlayerId,
        to: PlayerId,
        renewal: bool,
    },
    Rejected {
        by: PlayerId,
        from: PlayerId,
    },
    Formed {
        a: PlayerId,
        b: PlayerId,
        renewal: bool,
    },
    Expired {
        a: PlayerId,
        b: PlayerId,
    },
    Betrayed {
        traitor: PlayerId,
        victim: PlayerId,
    },
    Embargo {
        by: PlayerId,
        on: PlayerId,
        active: bool,
    },
    Gift {
        from: PlayerId,
        to: PlayerId,
        gold: f64,
        troops: f64,
    },
    TradeArrived {
        from: PlayerId,
        to: PlayerId,
        gold: f64,
    },
    TradeSunk {
        owner: PlayerId,
        by: PlayerId,
        gold: f64,
    },
    NukeLaunched {
        owner: PlayerId,
        kind: crate::NukeKind,
        target: u32,
        target_owner: Option<PlayerId>,
    },
    NukeIntercepted {
        owner: PlayerId,
        by: PlayerId,
        kind: crate::NukeKind,
        at: u32,
    },
    NukeHit {
        owner: PlayerId,
        kind: crate::NukeKind,
        at: u32,
        target_owner: Option<PlayerId>,
        tiles: u32,
    },
}

/// Bir oyuncunun ötekine karşı durumu (arayüz ve yapay zekâ için özet).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stance {
    Allied,
    AtWar,
    Peace,
}

#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct Diplomacy {
    n: usize,
    /// `opinion[a * n + b]`: a'nın b'ye bakışı.
    opinion: Vec<f32>,
    /// `embargo[a * n + b]`: a, b ile ticareti kesti.
    embargo: Vec<bool>,
    /// `cooldown[a * n + b]`: a, bu ticke kadar b'ye yeniden teklif edemez.
    cooldown: Vec<u64>,
    pub alliances: Vec<Alliance>,
    pub requests: Vec<AllianceRequest>,
    /// Hain damgası bitiş ticki (oyuncu başına).
    traitor_until: Vec<u64>,
    #[serde(skip)]
    events: Vec<DiploEvent>,
}

impl Diplomacy {
    pub(crate) fn resize(&mut self, n: usize) {
        if n <= self.n {
            return;
        }
        let old = self.n;
        let mut opinion = vec![0.0; n * n];
        let mut embargo = vec![false; n * n];
        let mut cooldown = vec![0; n * n];
        for a in 0..old {
            for b in 0..old {
                opinion[a * n + b] = self.opinion[a * old + b];
                embargo[a * n + b] = self.embargo[a * old + b];
                cooldown[a * n + b] = self.cooldown[a * old + b];
            }
        }
        self.opinion = opinion;
        self.embargo = embargo;
        self.cooldown = cooldown;
        self.traitor_until.resize(n, 0);
        self.n = n;
    }

    fn idx(&self, a: PlayerId, b: PlayerId) -> Option<usize> {
        let (a, b) = (a as usize, b as usize);
        (a < self.n && b < self.n).then(|| a * self.n + b)
    }

    pub fn opinion(&self, of: PlayerId, toward: PlayerId) -> f32 {
        self.idx(of, toward).map_or(0.0, |i| self.opinion[i])
    }

    pub(crate) fn shift(&mut self, of: PlayerId, toward: PlayerId, by: f32) {
        if of == toward {
            return;
        }
        if let Some(i) = self.idx(of, toward) {
            self.opinion[i] = (self.opinion[i] + by).clamp(-OPINION_MAX, OPINION_MAX);
        }
    }

    pub fn embargoes(&self, by: PlayerId, on: PlayerId) -> bool {
        self.idx(by, on).is_some_and(|i| self.embargo[i])
    }

    /// İki yönden biri ambargo koyduysa ticaret yok.
    pub fn trade_blocked(&self, a: PlayerId, b: PlayerId) -> bool {
        self.embargoes(a, b) || self.embargoes(b, a)
    }

    pub fn alliance(&self, a: PlayerId, b: PlayerId) -> Option<&Alliance> {
        if a == b {
            return None;
        }
        self.alliances.iter().find(|x| x.has(a) && x.has(b))
    }

    pub fn allied(&self, a: PlayerId, b: PlayerId) -> bool {
        self.alliance(a, b).is_some()
    }

    pub fn allies_of(&self, p: PlayerId) -> impl Iterator<Item = PlayerId> + '_ {
        self.alliances
            .iter()
            .filter(move |x| x.has(p))
            .map(move |x| x.other(p))
    }

    pub fn request(&self, from: PlayerId, to: PlayerId) -> Option<&AllianceRequest> {
        self.requests.iter().find(|r| r.from == from && r.to == to)
    }

    pub fn requests_to(&self, to: PlayerId) -> impl Iterator<Item = &AllianceRequest> {
        self.requests.iter().filter(move |r| r.to == to)
    }

    pub fn traitor_until(&self, p: PlayerId) -> u64 {
        self.traitor_until.get(p as usize).copied().unwrap_or(0)
    }

    pub fn is_traitor(&self, p: PlayerId, tick: u64) -> bool {
        tick < self.traitor_until(p)
    }

    pub fn cooldown(&self, from: PlayerId, to: PlayerId) -> u64 {
        self.idx(from, to).map_or(0, |i| self.cooldown[i])
    }

    pub(crate) fn push(&mut self, e: DiploEvent) {
        // Görünüm boşaltmazsa (testler, yapay zekâ provası) birikmesin.
        if self.events.len() < 256 {
            self.events.push(e);
        }
    }

    pub(crate) fn take_events(&mut self) -> Vec<DiploEvent> {
        std::mem::take(&mut self.events)
    }
}

/// Tutumu sözle anlatır (arayüz).
pub fn opinion_word(v: f32) -> &'static str {
    match v {
        v if v >= 45.0 => "Dostça",
        v if v >= 12.0 => "Ilımlı",
        v if v > -12.0 => "Tarafsız",
        v if v > -45.0 => "Soğuk",
        _ => "Düşmanca",
    }
}

impl Game {
    pub fn diplomacy(&self) -> &Diplomacy {
        &self.diplo
    }

    pub fn take_events(&mut self) -> Vec<DiploEvent> {
        self.diplo.take_events()
    }

    pub fn allied(&self, a: PlayerId, b: PlayerId) -> bool {
        self.diplo.allied(a, b)
    }

    pub fn is_traitor(&self, p: PlayerId) -> bool {
        self.diplo.is_traitor(p, self.tick)
    }

    /// `a` ile `b` arasında süren kara saldırısı ya da çıkarma var mı.
    pub fn at_war(&self, a: PlayerId, b: PlayerId) -> bool {
        self.attacks().iter().any(|x| {
            (x.attacker == a && x.target == Some(b)) || (x.attacker == b && x.target == Some(a))
        }) || self.ships().iter().any(|s| match &s.kind {
            crate::ShipKind::Transport {
                target_owner,
                retreating: false,
                ..
            } => {
                (s.owner == a && *target_owner == Some(b))
                    || (s.owner == b && *target_owner == Some(a))
            }
            _ => false,
        })
    }

    pub fn stance(&self, me: PlayerId, other: PlayerId) -> Stance {
        if self.allied(me, other) {
            Stance::Allied
        } else if self.at_war(me, other) {
            Stance::AtWar
        } else {
            Stance::Peace
        }
    }

    pub fn same_team(&self, a: PlayerId, b: PlayerId) -> bool {
        let team = |p: PlayerId| self.player(p).and_then(|x| x.team);
        a != b && team(a).is_some() && team(a) == team(b)
    }

    /// Takım modunda oyuncuları takımlara böler; takım arkadaşları süresiz
    /// müttefiktir. İnsan 0. takımdadır; uluslar sırayla dağıtılır, kabileler
    /// takımsız kalır.
    pub(crate) fn form_teams(&mut self) {
        if !self.rules.team_mode() {
            return;
        }
        let n = self.rules.teams.min(4);
        let mut next = 0u8;
        let ids: Vec<(PlayerId, PlayerKind)> =
            self.players().iter().map(|p| (p.id, p.kind)).collect();
        for (id, kind) in &ids {
            let team = match kind {
                PlayerKind::Human => Some(0),
                PlayerKind::Nation => {
                    // İnsanın takımı insanı sayar: ilk ulus 1. takıma gider.
                    next = (next + 1) % n;
                    Some(next)
                }
                PlayerKind::Bot => None,
            };
            self.player_mut(*id).unwrap().team = team;
        }
        for (i, &(a, _)) in ids.iter().enumerate() {
            for &(b, _) in &ids[i + 1..] {
                if self.same_team(a, b) {
                    self.diplo.alliances.push(Alliance {
                        a,
                        b,
                        since: 0,
                        until: u64::MAX,
                    });
                    self.diplo.shift(a, b, 40.0);
                    self.diplo.shift(b, a, 40.0);
                }
            }
        }
    }

    /// Kabileler diplomasiye katılmaz.
    fn diplomat(&self, p: PlayerId) -> Result<(), ActionError> {
        match self.player(p) {
            Some(x) if x.kind == PlayerKind::Bot => Err(ActionError::NoDiplomacy),
            Some(x) if x.alive && x.spawned => Ok(()),
            _ => Err(ActionError::Dead),
        }
    }

    /// İttifak teklifi. Süren ittifakın son demlerinde uzatma teklifi olur.
    /// Karşı taraf da sana teklif etmişse ittifak hemen kurulur.
    pub fn propose_alliance(&mut self, from: PlayerId, to: PlayerId) -> Result<(), ActionError> {
        if self.phase != GamePhase::Playing {
            return Err(ActionError::NotPlaying);
        }
        if from == to {
            return Err(ActionError::InvalidTarget);
        }
        if !self.rules.diplomacy {
            return Err(ActionError::DiplomacyOff);
        }
        if self.rules.team_mode() {
            return Err(ActionError::TeamMode);
        }
        self.diplomat(from)?;
        self.diplomat(to)?;
        let renewal = match self.diplo.alliance(from, to) {
            Some(al) if al.until.saturating_sub(self.tick) <= self.rules.alliance_renew_ticks => {
                true
            }
            Some(_) => return Err(ActionError::AlreadyAllied),
            None => false,
        };
        if self.diplo.request(from, to).is_some() {
            return Err(ActionError::AlreadyRequested);
        }
        if self.tick < self.diplo.cooldown(from, to) {
            return Err(ActionError::Cooldown);
        }
        if !renewal && self.diplo.allies_of(from).count() >= self.rules.max_alliances as usize {
            return Err(ActionError::TooManyAllies);
        }
        // Karşılıklı teklif: ikisi de istiyor.
        if let Some(pos) = self
            .diplo
            .requests
            .iter()
            .position(|r| r.from == to && r.to == from)
        {
            self.diplo.requests.remove(pos);
            self.form_alliance(from, to, renewal);
            return Ok(());
        }
        let until = self.tick + self.rules.alliance_request_ticks;
        self.diplo.requests.push(AllianceRequest {
            from,
            to,
            until,
            renewal,
        });
        self.diplo.push(DiploEvent::Requested { from, to, renewal });
        Ok(())
    }

    /// Teklife cevap. Ret, teklif edene bir süre yeniden teklif yasağı getirir.
    pub fn answer_alliance(
        &mut self,
        to: PlayerId,
        from: PlayerId,
        accept: bool,
    ) -> Result<(), ActionError> {
        let pos = self
            .diplo
            .requests
            .iter()
            .position(|r| r.from == from && r.to == to)
            .ok_or(ActionError::NoRequest)?;
        let req = self.diplo.requests.remove(pos);
        if accept {
            if !req.renewal && self.diplo.allies_of(to).count() >= self.rules.max_alliances as usize
            {
                return Err(ActionError::TooManyAllies);
            }
            self.form_alliance(from, to, req.renewal);
        } else {
            if let Some(i) = self.diplo.idx(from, to) {
                self.diplo.cooldown[i] = self.tick + self.rules.alliance_cooldown_ticks;
            }
            self.diplo.shift(from, to, -4.0);
            self.diplo.push(DiploEvent::Rejected { by: to, from });
        }
        Ok(())
    }

    fn form_alliance(&mut self, a: PlayerId, b: PlayerId, renewal: bool) {
        let until = self.tick + self.rules.alliance_ticks;
        if let Some(al) = self
            .diplo
            .alliances
            .iter_mut()
            .find(|x| x.has(a) && x.has(b))
        {
            al.until = until;
        } else {
            self.diplo.alliances.push(Alliance {
                a,
                b,
                since: self.tick,
                until,
            });
        }
        self.diplo.requests.retain(|r| !(r.has_pair(a, b)));
        // Aralarındaki saldırılar geri çekilir, askerler eve döner.
        self.recall_attacks_between(a, b);
        let bonus = if renewal { 6.0 } else { 18.0 };
        self.diplo.shift(a, b, bonus);
        self.diplo.shift(b, a, bonus);
        self.diplo.push(DiploEvent::Formed { a, b, renewal });
    }

    /// İttifakı süresinden önce bozmak ihanettir: hain damgası, kurbanın ve
    /// herkesin tutumu düşer.
    pub fn betray(&mut self, traitor: PlayerId, victim: PlayerId) -> Result<(), ActionError> {
        if self.same_team(traitor, victim) {
            return Err(ActionError::Teammate);
        }
        let pos = self
            .diplo
            .alliances
            .iter()
            .position(|x| x.has(traitor) && x.has(victim))
            .ok_or(ActionError::NotAllied)?;
        self.diplo.alliances.remove(pos);
        let until = self.tick + self.rules.traitor_ticks;
        if let Some(t) = self.diplo.traitor_until.get_mut(traitor as usize) {
            *t = (*t).max(until);
        }
        self.diplo.shift(victim, traitor, -80.0);
        for p in 0..self.players().len() as PlayerId {
            if p != traitor && p != victim {
                self.diplo.shift(p, traitor, -25.0);
                // Kurbana acıma: ortak düşman yakınlaştırır.
                self.diplo.shift(p, victim, 6.0);
            }
        }
        if let Some(i) = self.diplo.idx(traitor, victim) {
            self.diplo.cooldown[i] = self.tick + self.rules.alliance_cooldown_ticks * 3;
        }
        self.diplo.push(DiploEvent::Betrayed { traitor, victim });
        Ok(())
    }

    /// Ambargoyu açar ya da kaldırır. Yoldaki ticaret gemileri varır.
    pub fn set_embargo(
        &mut self,
        by: PlayerId,
        on: PlayerId,
        active: bool,
    ) -> Result<(), ActionError> {
        if by == on || self.player(on).is_none() {
            return Err(ActionError::InvalidTarget);
        }
        let i = self.diplo.idx(by, on).ok_or(ActionError::InvalidTarget)?;
        if self.diplo.embargo[i] == active {
            return Ok(());
        }
        self.diplo.embargo[i] = active;
        if active {
            self.diplo.shift(on, by, -15.0);
        } else {
            self.diplo.shift(on, by, 5.0);
        }
        self.diplo.push(DiploEvent::Embargo { by, on, active });
        Ok(())
    }

    /// Müttefike altın ya da asker gönderir. Asker alıcının sınırını aşamaz;
    /// sığmayan asker gönderende kalır.
    pub fn donate(
        &mut self,
        from: PlayerId,
        to: PlayerId,
        gold: f64,
        troops: f64,
    ) -> Result<(), ActionError> {
        if self.phase != GamePhase::Playing {
            return Err(ActionError::NotPlaying);
        }
        if !self.allied(from, to) {
            return Err(ActionError::NotAllied);
        }
        let (have_gold, have_troops) = match self.player(from) {
            Some(p) if p.alive => (p.gold, p.troops),
            _ => return Err(ActionError::Dead),
        };
        let gold = gold.clamp(0.0, have_gold);
        let room = (self.max_troops(to) - self.player(to).map_or(0.0, |p| p.troops)).max(0.0);
        let troops = troops.clamp(0.0, have_troops).min(room);
        if gold < 1.0 && troops < 1.0 {
            return Err(if room < 1.0 {
                ActionError::NoRoom
            } else {
                ActionError::NothingToGive
            });
        }
        let max_gold = self.rules.max_gold;
        {
            let p = self.player_mut(from).unwrap();
            p.gold -= gold;
            p.troops -= troops;
        }
        let (their_gold, their_troops) = {
            let p = self.player_mut(to).ok_or(ActionError::InvalidTarget)?;
            p.gold = (p.gold + gold).min(max_gold);
            p.troops += troops;
            (p.gold, p.troops)
        };
        // Bağışın değeri alıcının kendi varlığına göre ölçülür.
        let worth = (gold / their_gold.max(50_000.0) + troops / their_troops.max(10_000.0)) as f32;
        self.diplo.shift(to, from, (worth * 30.0).min(20.0));
        self.diplo.push(DiploEvent::Gift {
            from,
            to,
            gold,
            troops,
        });
        Ok(())
    }

    /// İki taraf arasındaki saldırıları ve çıkarmaları geri çağırır.
    fn recall_attacks_between(&mut self, a: PlayerId, b: PlayerId) {
        let mut refund = Vec::new();
        let attacks = self.attacks_mut();
        attacks.retain(|x| {
            let between = (x.attacker == a && x.target == Some(b))
                || (x.attacker == b && x.target == Some(a));
            if between {
                refund.push((x.attacker, x.troops));
            }
            !between
        });
        for (p, t) in refund {
            let cap = self.max_troops(p);
            if let Some(pl) = self.player_mut(p) {
                pl.troops = (pl.troops + t.max(0.0)).min(cap);
            }
        }
        let ships: Vec<(PlayerId, u32)> = self
            .ships()
            .iter()
            .filter_map(|s| match &s.kind {
                crate::ShipKind::Transport {
                    target_owner,
                    retreating: false,
                    ..
                } if (s.owner == a && *target_owner == Some(b))
                    || (s.owner == b && *target_owner == Some(a)) =>
                {
                    Some((s.owner, s.id))
                }
                _ => None,
            })
            .collect();
        for (owner, id) in ships {
            let _ = self.retreat_ship(owner, id);
        }
    }

    /// Saldırı başlatılırken hedefin tutumu düşer (bir kez, saldırı başına).
    pub(crate) fn note_aggression(&mut self, attacker: PlayerId, target: Option<PlayerId>) {
        if let Some(t) = target
            && t != NO_PLAYER
        {
            self.diplo.shift(t, attacker, -12.0);
        }
    }

    /// Her tick: süresi dolan teklif ve ittifaklar, süren savaşın ve zamanın
    /// tutuma etkisi.
    pub(crate) fn step_diplomacy(&mut self) {
        let tick = self.tick;
        self.diplo.resize(self.players().len());
        let mut expired_requests = Vec::new();
        self.diplo.requests.retain(|r| {
            let keep = r.until > tick;
            if !keep {
                expired_requests.push(*r);
            }
            keep
        });
        for r in expired_requests {
            // Cevapsız teklif ret sayılır ama tutumu düşürmez.
            if let Some(i) = self.diplo.idx(r.from, r.to) {
                self.diplo.cooldown[i] = tick + self.rules.alliance_cooldown_ticks / 2;
            }
            self.diplo.push(DiploEvent::Rejected {
                by: r.to,
                from: r.from,
            });
        }
        // Ölüler ve kabileler teklif alamaz.
        let alive: Vec<bool> = self.players().iter().map(|p| p.alive).collect();
        let living = |p: PlayerId| alive.get(p as usize).copied().unwrap_or(false);
        self.diplo
            .requests
            .retain(|r| living(r.from) && living(r.to));

        let mut ended = Vec::new();
        self.diplo.alliances.retain(|al| {
            let keep = al.until > tick && living(al.a) && living(al.b);
            if !keep && living(al.a) && living(al.b) {
                ended.push((al.a, al.b));
            }
            keep
        });
        for (a, b) in ended {
            self.diplo.push(DiploEvent::Expired { a, b });
        }

        // Süren saldırı her saniye tutumu biraz daha düşürür.
        if tick.is_multiple_of(10) {
            let pairs: Vec<(PlayerId, PlayerId)> = self
                .attacks()
                .iter()
                .filter_map(|a| a.target.map(|t| (t, a.attacker)))
                .collect();
            for (victim, attacker) in pairs {
                self.diplo.shift(victim, attacker, -1.2);
            }
            // Müttefikler zamanla yakınlaşır.
            let allied: Vec<(PlayerId, PlayerId)> =
                self.diplo.alliances.iter().map(|a| (a.a, a.b)).collect();
            for (a, b) in allied {
                self.diplo.shift(a, b, 0.2);
                self.diplo.shift(b, a, 0.2);
            }
        }
        // Zaman kini de dostluğu da söndürür: 5 sn'de %2 (yarı ömür ~3 dk).
        if tick.is_multiple_of(50) {
            for v in &mut self.diplo.opinion {
                *v *= 0.98;
            }
        }
    }
}

impl AllianceRequest {
    fn has_pair(&self, a: PlayerId, b: PlayerId) -> bool {
        (self.from == a && self.to == b) || (self.from == b && self.to == a)
    }
}
