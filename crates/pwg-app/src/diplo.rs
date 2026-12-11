//! Diplomasi ve ekonomi arayüzü: olay bildirimleri, diplomasi kartı, gelen
//! teklif kartı, gelir dökümü ve kart eylemleri.

use pwg_core::{
    Command, DiploEvent, Game, NukeKind, PlayerId, PlayerKind, Replay, Stance, opinion_word,
};
use slint::{ModelRc, VecModel};

use crate::{DiploLine, EconLine, Hud, clock, color, fmt};

/// Bağışta gönderilen pay.
pub const GIFT_SHARE: f64 = 0.25;

fn name(game: &Game, p: PlayerId) -> String {
    game.player(p)
        .map_or_else(|| "?".into(), |x| x.name.clone())
}

/// İnsanı ilgilendiren olayın bildirimi. Adlardan sonra ek getirmeyen
/// cümleler: "Kartal'ı" gibi ek, her adla doğru düşmez.
pub fn event_message(game: &Game, e: DiploEvent) -> Option<String> {
    let me = game.human;
    match e {
        DiploEvent::Rejected { by, from } if from == me => {
            Some(tr!("Teklif geri çevrildi: {}", name(game, by)))
        }
        DiploEvent::Formed { a, b, renewal } if a == me || b == me => {
            let other = if a == me { b } else { a };
            let mins = game.rules.alliance_ticks / game.rules.tick_hz.max(1) as u64 / 60;
            Some(if renewal {
                tr!(
                    "İttifak uzatıldı: {}, {} dakika daha",
                    name(game, other),
                    mins
                )
            } else {
                tr!("İttifak kuruldu: {}, {} dakika", name(game, other), mins)
            })
        }
        DiploEvent::Expired { a, b } if a == me || b == me => {
            let other = if a == me { b } else { a };
            Some(tr!("İttifakın süresi doldu: {}", name(game, other)))
        }
        DiploEvent::Betrayed { traitor, victim } => Some(if victim == me {
            tr!("İhanet: {} ittifakı bozdu", name(game, traitor))
        } else if traitor == me {
            let secs = game.rules.traitor_ticks / game.rules.tick_hz.max(1) as u64;
            tr!("İttifakı bozdun: {} sn hain sayılacaksın", secs)
        } else {
            tr!(
                "İhanet: {}, müttefiki {} ile ittifakı bozdu",
                name(game, traitor),
                name(game, victim)
            )
        }),
        DiploEvent::Embargo { by, on, active } if on == me => Some(if active {
            tr!("Ambargo: {} seninle ticareti kesti", name(game, by))
        } else {
            tr!("{} ambargoyu kaldırdı", name(game, by))
        }),
        DiploEvent::Gift {
            from,
            to,
            gold,
            troops,
        } if to == me => {
            let mut parts = Vec::new();
            if gold >= 1.0 {
                parts.push(tr!("{} altın", fmt(gold)));
            }
            if troops >= 1.0 {
                parts.push(tr!("{} asker", fmt(troops)));
            }
            Some(tr!(
                "Yardım geldi: {}, {}",
                name(game, from),
                parts.join(" ve ")
            ))
        }
        DiploEvent::TradeSunk { owner, by, gold } if owner == me => Some(tr!(
            "Ticaret gemin batırıldı: {}, {} altınlık yük",
            name(game, by),
            fmt(gold)
        )),
        DiploEvent::TradeSunk { by, gold, .. } if by == me => Some(tr!(
            "Ablukada ticaret gemisi batırıldı: +{} altın",
            fmt(gold * 0.5)
        )),
        DiploEvent::NukeLaunched {
            owner,
            kind,
            target_owner,
            ..
        } if owner != me => Some(if target_owner == Some(me) {
            tr!(
                "Nükleer saldırı: {} sana {} fırlattı",
                name(game, owner),
                crate::i18n::tr(kind.name())
            )
        } else {
            let on = target_owner.map_or(tr!("tarafsız toprağa").to_string(), |t| {
                tr!("{} üstüne", name(game, t))
            });
            tr!(
                "{}, {} {} fırlattı",
                name(game, owner),
                on,
                crate::i18n::tr(kind.name())
            )
        }),
        DiploEvent::NukeIntercepted {
            owner, by, kind, ..
        } if owner == me || by == me => Some(if by == me {
            tr!("SAM rampan {} bombasını vurdu", name(game, owner))
        } else {
            tr!(
                "{} düşürüldü: {} SAM rampası",
                crate::i18n::tr(kind.name()),
                name(game, by)
            )
        }),
        DiploEvent::NukeHit {
            owner,
            kind,
            target_owner,
            tiles,
            ..
        } if (owner == me || target_owner == Some(me)) && kind != NukeKind::Warhead => {
            Some(if owner == me {
                tr!(
                    "{} düştü: {} kare silindi",
                    crate::i18n::tr(kind.name()),
                    tiles
                )
            } else {
                tr!(
                    "{} vuruldun: {} kare yok oldu",
                    crate::i18n::tr(kind.name()),
                    tiles
                )
            })
        }
        _ => None,
    }
}

/// Altın gelirinin kısa gösterimi ve döküm satırları (saniyelik).
pub fn sync_economy(hud: &Hud, game: &Game) {
    let inc = game.income(game.human);
    let hz = game.rules.tick_hz as f64;
    hud.set_gold_rate(tr!("+{}/sn", fmt(inc.total() * hz)).into());
    let line = |n: &str, v: f64| EconLine {
        name: crate::i18n::tr(n).into(),
        value: format!("+{}", fmt(v * hz)).into(),
    };
    let mut lines = vec![line("Taban", inc.base), line("Toprak", inc.land)];
    for (n, v) in [
        ("Limanlar", inc.ports),
        ("Madenler", inc.mines),
        ("Nehirler", inc.rivers),
        ("Ticaret", inc.trade),
    ] {
        if v >= 0.05 {
            lines.push(line(n, v));
        }
    }
    lines.push(line("Toplam", inc.total()));
    hud.set_econ_lines(ModelRc::new(VecModel::from(lines)));
}

/// Diplomasi kartını ve gelen teklif kartını doldurur. Hedef ölmüşse
/// kartı kapatmak için `None` döner.
pub fn sync(hud: &Hud, game: &Game, target: Option<PlayerId>) -> Option<PlayerId> {
    sync_request(hud, game);
    let me = game.human;
    let Some(t) = target.filter(|&t| t != me) else {
        hud.set_diplo_open(false);
        return None;
    };
    let Some(p) = game.player(t).filter(|p| p.alive) else {
        hud.set_diplo_open(false);
        return None;
    };
    let d = game.diplomacy();
    let tribe = p.kind == PlayerKind::Bot;
    hud.set_diplo_open(true);
    hud.set_diplo_name(p.name.as_str().into());
    hud.set_diplo_color(color(p.color));
    hud.set_diplo_tribe(tribe);

    let stance = game.stance(me, t);
    let alliance = d.alliance(me, t);
    let teammate = game.same_team(me, t);
    hud.set_diplo_team(teammate);
    let mut status = match stance {
        Stance::Allied if teammate => tr!("Takım arkadaşı"),
        Stance::Allied => {
            let left = alliance.map_or(0, |a| a.until.saturating_sub(game.tick));
            tr!("Müttefik, {} kaldı", clock(left))
        }
        Stance::AtWar => tr!("Savaştasınız"),
        Stance::Peace => tr!("Barış"),
    };
    if tribe {
        status = tr!("Kabile, {}", status.to_lowercase());
    }
    hud.set_diplo_stance(status.into());

    let theirs = d.opinion(t, me);
    hud.set_diplo_opinion((theirs / pwg_core::OPINION_MAX).clamp(-1.0, 1.0));

    let land = game.land_tiles().max(1) as f64;
    hud.set_diplo_opinion_text(
        format!("{} ({:+.0})", crate::i18n::tr(opinion_word(theirs)), theirs).into(),
    );
    let mut lines = vec![DiploLine {
        name: tr!("Ordu ve toprak").into(),
        value: crate::i18n::decimal(tr!(
            "{} asker, %{}",
            fmt(p.troops),
            format!("{:.1}", p.tiles as f64 / land * 100.0)
        ))
        .into(),
        alert: false,
    }];
    if !tribe {
        let trade = if d.embargoes(me, t) && d.embargoes(t, me) {
            tr!("Karşılıklı ambargo").to_string()
        } else if d.embargoes(me, t) {
            tr!("Senin ambargon").to_string()
        } else if d.embargoes(t, me) {
            tr!("Onun ambargosu")
        } else if stance == Stance::AtWar {
            tr!("Savaş yüzünden kesik").to_string()
        } else {
            let ships = game
                .ships()
                .iter()
                .filter(|s| {
                    s.is_trade()
                        && match s.kind {
                            pwg_core::ShipKind::Trade { dest_owner, .. } => {
                                (s.owner == me && dest_owner == t)
                                    || (s.owner == t && dest_owner == me)
                            }
                            _ => false,
                        }
                })
                .count();
            if ships > 0 {
                tr!("Açık, yolda {} gemi", ships)
            } else if game.port_count(me) == 0 || game.port_count(t) == 0 {
                tr!("Açık, iki tarafta da liman gerekir").to_string()
            } else {
                tr!("Açık").to_string()
            }
        };
        lines.push(DiploLine {
            name: tr!("Ticaret").into(),
            value: trade.into(),
            alert: d.trade_blocked(me, t),
        });
        let allies: Vec<String> = d
            .allies_of(t)
            .filter(|&a| a != me)
            .map(|a| name(game, a))
            .collect();
        if !allies.is_empty() {
            lines.push(DiploLine {
                name: tr!("Müttefikleri").into(),
                value: allies.join(", ").into(),
                alert: false,
            });
        }
        if game.is_traitor(t) {
            let left = d.traitor_until(t).saturating_sub(game.tick);
            lines.push(DiploLine {
                name: tr!("Hain").into(),
                value: crate::i18n::decimal(tr!(
                    "{} daha, savunması ×{}",
                    clock(left),
                    game.rules.traitor_defense_mult
                ))
                .into(),
                alert: true,
            });
        }
    }
    hud.set_diplo_lines(ModelRc::new(VecModel::from(lines)));

    // Teklif düğmesinin durumu.
    let (label, can) = if tribe {
        (tr!("İttifak yok").to_string(), false)
    } else if teammate {
        (tr!("Takım arkadaşı").to_string(), false)
    } else if game.rules.team_mode() {
        (tr!("Takım oyunu").to_string(), false)
    } else if !game.rules.diplomacy {
        (tr!("Diplomasi kapalı").to_string(), false)
    } else if let Some(al) = alliance {
        let left = al.until.saturating_sub(game.tick);
        if d.request(me, t).is_some() {
            (tr!("Uzatma yolda"), false)
        } else if left <= game.rules.alliance_renew_ticks {
            (tr!("Uzatma öner").to_string(), true)
        } else {
            (
                tr!(
                    "Uzatma {} sonra",
                    clock(left - game.rules.alliance_renew_ticks)
                ),
                false,
            )
        }
    } else if d.request(me, t).is_some() {
        (tr!("Teklif yolda").to_string(), false)
    } else if d.request(t, me).is_some() {
        (tr!("Teklifini kabul et").to_string(), true)
    } else if game.tick < d.cooldown(me, t) {
        (
            tr!("Yeni teklif {} sonra", clock(d.cooldown(me, t) - game.tick)),
            false,
        )
    } else if d.allies_of(me).count() >= game.rules.max_alliances as usize {
        (tr!("İttifak sınırı dolu").to_string(), false)
    } else {
        (tr!("İttifak öner").to_string(), true)
    };
    hud.set_diplo_allied(alliance.is_some());
    hud.set_diplo_embargo(d.embargoes(me, t));
    hud.set_diplo_propose(label.into());
    hud.set_diplo_can_propose(can);
    let mine = game.human();
    hud.set_diplo_gold_gift(fmt(mine.gold * GIFT_SHARE).into());
    hud.set_diplo_troop_gift(fmt(mine.troops * GIFT_SHARE).into());
    Some(t)
}

fn sync_request(hud: &Hud, game: &Game) {
    let me = game.human;
    let mut reqs: Vec<_> = game.diplomacy().requests_to(me).copied().collect();
    reqs.sort_by_key(|r| r.until);
    match reqs.first() {
        Some(r) => {
            let p = game.player(r.from);
            hud.set_req_visible(true);
            hud.set_req_name(p.map_or("?", |p| p.name.as_str()).into());
            hud.set_req_color(color(p.map_or(0xffffff, |p| p.color)));
            hud.set_req_renewal(r.renewal);
            hud.set_req_left(
                (r.until.saturating_sub(game.tick) / game.rules.tick_hz.max(1) as u64) as i32,
            );
            hud.set_req_more(reqs.len() as i32 - 1);
            hud.set_req_total(
                (game.rules.alliance_request_ticks / game.rules.tick_hz.max(1) as u64) as i32,
            );
        }
        None => hud.set_req_visible(false),
    }
}

/// Kart düğmesi. Dönüş bildirim metnidir.
pub fn act(
    game: &mut Game,
    replay: &mut Option<Replay>,
    target: PlayerId,
    code: i32,
) -> Option<String> {
    let me = game.human;
    let who = name(game, target);
    // Başarılı eylem tekrar kaydına girer.
    let mut run = |game: &mut Game, cmd: Command| {
        let r = game.apply(&cmd);
        if r.is_ok() {
            crate::rec(replay, game.tick, cmd);
        }
        r
    };
    let result = match code {
        0 => {
            let accepting = game.diplomacy().request(target, me).is_some();
            run(game, Command::Propose { to: target }).map(|()| {
                if accepting || game.allied(me, target) {
                    None // Kuruldu bildirimi olaydan gelir.
                } else {
                    Some(tr!("Teklif gönderildi: {}", who))
                }
            })
        }
        1 => run(game, Command::Betray { victim: target }).map(|()| None),
        2 => {
            let on = !game.diplomacy().embargoes(me, target);
            run(
                game,
                Command::Embargo {
                    on: target,
                    active: on,
                },
            )
            .map(|()| {
                Some(if on {
                    tr!("Ambargo kondu: {}", who)
                } else {
                    tr!("Ambargo kalktı: {}", who)
                })
            })
        }
        3 => {
            let gold = game.human().gold * GIFT_SHARE;
            run(
                game,
                Command::Donate {
                    to: target,
                    gold,
                    troops: 0.0,
                },
            )
            .map(|()| Some(tr!("{} altın gönderildi: {}", fmt(gold), who)))
        }
        4 => {
            let troops = game.human().troops * GIFT_SHARE;
            let before = game.human().troops;
            run(
                game,
                Command::Donate {
                    to: target,
                    gold: 0.0,
                    troops,
                },
            )
            .map(|()| {
                let sent = before - game.human().troops;
                Some(tr!("{} asker gönderildi: {}", fmt(sent), who))
            })
        }
        _ => Ok(None),
    };
    match result {
        Ok(msg) => msg,
        Err(e) => Some(crate::capitalize(&crate::i18n::tr(&e.to_string()))),
    }
}

/// Gelen ilk teklife cevap.
pub fn answer(game: &mut Game, replay: &mut Option<Replay>, accept: bool) -> Option<String> {
    let me = game.human;
    let mut reqs: Vec<_> = game.diplomacy().requests_to(me).copied().collect();
    reqs.sort_by_key(|r| r.until);
    let r = reqs.first()?;
    let r = *r;
    let res = game.answer_alliance(me, r.from, accept);
    if res.is_ok() {
        crate::rec(
            replay,
            game.tick,
            Command::Answer {
                from: r.from,
                accept,
            },
        );
    }
    match res {
        Ok(()) if !accept => Some(tr!("Teklif reddedildi: {}", name(game, r.from))),
        Ok(()) => None,
        Err(e) => Some(crate::capitalize(&crate::i18n::tr(&e.to_string()))),
    }
}
