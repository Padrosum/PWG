use pbattle_core::{ActionError, Buildable, DiploEvent, Game, GamePhase, Rules, Stance};
use pbattle_map::Map;

const W: u32 = 96;
const H: u32 = 64;

/// İki ada ya da (köprülüyse) ortada birleşen tek kara.
fn islands(bridge: bool) -> Map {
    let mut data = vec![pbattle_map::OCEAN_BIT | 5; (W * H) as usize];
    for y in 12..52 {
        for x in 8..34 {
            data[(y * W + x) as usize] = pbattle_map::LAND_BIT | 4;
        }
        for x in 62..88 {
            data[(y * W + x) as usize] = pbattle_map::LAND_BIT | 4;
        }
        if bridge {
            for x in 34..62 {
                data[(y * W + x) as usize] = pbattle_map::LAND_BIT | 4;
            }
        }
    }
    Map::from_terrain(W, H, data).unwrap()
}

/// İnsan (0) batıyı, ulus (1) doğuyu tutar; kabile (2) varsa köprüdedir.
fn duel(bridge: bool, bots: u32, seed: u64) -> Game {
    // Ortak zafer kapalı: iki ulus müttefik olunca oyun hemen biterdi.
    let rules = Rules {
        win_land_ratio: 2.0,
        coalition_win: false,
        ..Rules::default()
    };
    duel_with(bridge, bots, seed, rules)
}

fn duel_with(bridge: bool, bots: u32, seed: u64, rules: Rules) -> Game {
    let mut g = Game::new(islands(bridge), "Komutan".into(), 1, bots, rules, seed);
    g.spawn_human(g.map.idx(20, 32)).unwrap();
    // Kabileye önce köprünün ortasından bir şerit: toprağı hiç sıfıra
    // düşmesin, yoksa elenir.
    let strip = |x: u32| bots > 0 && (46..50).contains(&x);
    for y in 12..52 {
        for x in 46..50 {
            let t = g.map.idx(x, y);
            if strip(x) && g.map.is_land(t) {
                g.conquer(t, 2);
            }
        }
    }
    for y in 12..52 {
        for x in 8..88 {
            let t = g.map.idx(x, y);
            if !g.map.is_land(t) || strip(x) {
                continue;
            }
            let who = if x < 48 { 0 } else { 1 };
            g.conquer(t, who);
        }
    }
    for p in 0..g.players().len() as u16 {
        let pl = g.player_mut(p).unwrap();
        pl.immunity_until = 0;
        pl.troops = 60_000.0;
    }
    g
}

fn tick(g: &mut Game, n: u32) {
    for _ in 0..n {
        g.tick();
    }
}

#[test]
fn proposal_accept_forms_alliance_and_blocks_attacks() {
    let mut g = duel(true, 0, 1);
    g.propose_alliance(0, 1).unwrap();
    assert_eq!(g.propose_alliance(0, 1), Err(ActionError::AlreadyRequested));
    assert!(g.diplomacy().request(0, 1).is_some());
    g.answer_alliance(1, 0, true).unwrap();
    assert!(g.allied(0, 1));
    assert_eq!(g.stance(0, 1), Stance::Allied);
    assert_eq!(
        g.attack_with_ratio(0, Some(1), 0.3),
        Err(ActionError::Allied)
    );
    assert_eq!(
        g.attack_with_ratio(1, Some(0), 0.3),
        Err(ActionError::Allied)
    );
    let ev = g.take_events();
    assert!(ev.iter().any(|e| matches!(e, DiploEvent::Formed { .. })));
    // Müttefikler birbirine olumlu bakar.
    assert!(g.diplomacy().opinion(1, 0) > 10.0);
}

#[test]
fn mutual_proposals_form_at_once() {
    let mut g = duel(true, 0, 2);
    g.propose_alliance(1, 0).unwrap();
    g.propose_alliance(0, 1).unwrap();
    assert!(g.allied(0, 1));
    assert!(g.diplomacy().requests.is_empty());
}

#[test]
fn alliance_recalls_running_attacks_and_refunds() {
    let mut g = duel(true, 0, 3);
    g.attack_with_ratio(1, Some(0), 0.5).unwrap();
    tick(&mut g, 3);
    assert_eq!(g.stance(0, 1), Stance::AtWar);
    // Saldırı hedefin gözünde tutumu düşürdü.
    assert!(g.diplomacy().opinion(0, 1) < -5.0);
    let before = g.player(1).unwrap().troops;
    g.propose_alliance(1, 0).unwrap();
    g.answer_alliance(0, 1, true).unwrap();
    assert!(g.attacks().iter().all(|a| a.target != Some(0)));
    assert!(g.player(1).unwrap().troops > before + 1_000.0);
}

#[test]
fn rejection_and_silence_set_cooldown() {
    let mut g = duel(true, 0, 4);
    g.propose_alliance(0, 1).unwrap();
    g.answer_alliance(1, 0, false).unwrap();
    assert!(!g.allied(0, 1));
    assert_eq!(g.propose_alliance(0, 1), Err(ActionError::Cooldown));
    let n = g.rules.alliance_cooldown_ticks as u32 + 1;
    tick(&mut g, n);
    g.propose_alliance(0, 1).unwrap();
    // Cevapsız teklif süresi dolunca düşer.
    let n = g.rules.alliance_request_ticks as u32 + 1;
    tick(&mut g, n);
    assert!(g.diplomacy().request(0, 1).is_none());
    assert!(g.propose_alliance(0, 1).is_err());
}

#[test]
fn alliance_expires_and_can_be_renewed() {
    let mut g = duel(true, 0, 5);
    g.propose_alliance(0, 1).unwrap();
    g.answer_alliance(1, 0, true).unwrap();
    // Erken uzatma olmaz.
    assert_eq!(g.propose_alliance(0, 1), Err(ActionError::AlreadyAllied));
    let renew_at = g.rules.alliance_ticks - g.rules.alliance_renew_ticks + 5;
    tick(&mut g, renew_at as u32);
    g.propose_alliance(0, 1).unwrap();
    assert!(g.diplomacy().request(0, 1).unwrap().renewal);
    g.answer_alliance(1, 0, true).unwrap();
    let until = g.diplomacy().alliance(0, 1).unwrap().until;
    assert_eq!(until, g.tick + g.rules.alliance_ticks);
    let n = g.rules.alliance_ticks as u32 + 1;
    tick(&mut g, n);
    assert!(!g.allied(0, 1));
    assert!(
        g.take_events()
            .iter()
            .any(|e| matches!(e, DiploEvent::Expired { .. }))
    );
    // Süresi dolan ittifak ihanet değildir.
    assert!(!g.is_traitor(0) && !g.is_traitor(1));
}

#[test]
fn betrayal_marks_traitor_and_weakens_defense() {
    let mut g = duel(true, 0, 6);
    g.propose_alliance(0, 1).unwrap();
    g.answer_alliance(1, 0, true).unwrap();
    let tile = g.map.idx(60, 30);
    let (loss_before, _) = g.defense_modifiers(tile, 1);
    g.betray(1, 0).unwrap();
    assert!(!g.allied(0, 1));
    assert!(g.is_traitor(1));
    assert!(g.diplomacy().opinion(0, 1) < -50.0);
    let (loss_after, _) = g.defense_modifiers(tile, 1);
    assert!((loss_after - loss_before * g.rules.traitor_defense_mult).abs() < 1e-9);
    // Artık saldırabilir; damga zamanla düşer.
    g.attack_with_ratio(1, Some(0), 0.3).unwrap();
    let n = g.rules.traitor_ticks as u32 + 1;
    tick(&mut g, n);
    assert!(!g.is_traitor(1));
    assert_eq!(g.betray(1, 0), Err(ActionError::NotAllied));
}

#[test]
fn donations_need_alliance_and_respect_cap() {
    let mut g = duel(true, 0, 7);
    g.player_mut(0).unwrap().gold = 500_000.0;
    assert_eq!(g.donate(0, 1, 100_000.0, 0.0), Err(ActionError::NotAllied));
    g.propose_alliance(0, 1).unwrap();
    g.answer_alliance(1, 0, true).unwrap();
    let their = g.player(1).unwrap().gold;
    let op = g.diplomacy().opinion(1, 0);
    g.donate(0, 1, 100_000.0, 0.0).unwrap();
    assert!((g.player(0).unwrap().gold - 400_000.0).abs() < 1.0);
    assert!((g.player(1).unwrap().gold - their - 100_000.0).abs() < 1.0);
    assert!(g.diplomacy().opinion(1, 0) > op);
    // Dolu orduya asker sığmaz.
    let cap = g.max_troops(1);
    g.player_mut(1).unwrap().troops = cap;
    assert_eq!(g.donate(0, 1, 0.0, 10_000.0), Err(ActionError::NoRoom));
    g.player_mut(1).unwrap().troops = cap - 4_000.0;
    let mine = g.player(0).unwrap().troops;
    g.donate(0, 1, 0.0, 10_000.0).unwrap();
    assert!((g.player(0).unwrap().troops - (mine - 4_000.0)).abs() < 1.0);
}

#[test]
fn tribes_stay_out_of_diplomacy() {
    let mut g = duel(true, 1, 8);
    assert_eq!(g.propose_alliance(0, 2), Err(ActionError::NoDiplomacy));
    assert_eq!(g.propose_alliance(2, 0), Err(ActionError::NoDiplomacy));
}

#[test]
fn land_income_grows_with_territory() {
    let mut g = duel(true, 0, 9);
    let a = g.income(0);
    assert!((a.land - (g.player(0).unwrap().tiles as f64).sqrt()).abs() < 1e-6);
    // Yarı toprağını kaybeden daha az kazanır.
    let mine: Vec<u32> = g.tiles_of(0).collect();
    for t in mine.iter().take(mine.len() / 2) {
        g.conquer(*t, 1);
    }
    assert!(g.income(0).land < a.land);
    assert!(g.income(1).land > a.land);
}

fn with_ports(seed: u64) -> Game {
    let mut g = duel(false, 0, seed);
    for p in [0u16, 1] {
        g.player_mut(p).unwrap().gold = 1_000_000.0;
    }
    g.build_at(0, Buildable::Port, g.map.idx(33, 32)).unwrap();
    g.build_at(1, Buildable::Port, g.map.idx(62, 32)).unwrap();
    tick(&mut g, 35);
    assert_eq!(g.port_count(0), 1);
    assert_eq!(g.port_count(1), 1);
    g
}

#[test]
fn ports_trade_and_both_sides_earn() {
    let mut g = with_ports(10);
    let mut launched = false;
    let mut delivered = Vec::new();
    for _ in 0..600 {
        g.tick();
        launched |= g.trade_ship_count(0) + g.trade_ship_count(1) > 0;
        for e in g.take_events() {
            if let DiploEvent::TradeArrived { from, to, gold } = e {
                delivered.push((from, to, gold));
            }
        }
    }
    assert!(launched, "ticaret gemisi çıkmadı");
    assert!(!delivered.is_empty(), "ticaret gemisi varmadı");
    let (_, _, gold) = delivered[0];
    assert!(gold > g.rules.trade_gold_base);
    assert!(g.player(0).unwrap().trade_total > 0.0);
    assert!(g.player(1).unwrap().trade_total > 0.0);
    assert!(g.income(0).trade > 0.0);
}

#[test]
fn embargo_stops_trade_and_invites_blockade() {
    let mut g = with_ports(11);
    g.set_embargo(0, 1, true).unwrap();
    assert!(g.diplomacy().trade_blocked(1, 0));
    assert!(g.diplomacy().opinion(1, 0) < 0.0);
    tick(&mut g, 600);
    assert_eq!(g.player(0).unwrap().trade_total, 0.0);
    assert_eq!(g.player(1).unwrap().trade_total, 0.0);
    assert_eq!(g.trade_ship_count(0) + g.trade_ship_count(1), 0);
    g.set_embargo(0, 1, false).unwrap();
    tick(&mut g, 600);
    assert!(g.player(0).unwrap().trade_total > 0.0);
}

#[test]
fn warships_hunt_trade_only_under_blockade() {
    let mut g = with_ports(12);
    // Dar boğazda gemi çabuk varır; yavaşlat ki savaş gemisi yetişsin.
    g.rules.trade_ship_speed = 0.3;
    g.player_mut(0).unwrap().gold = 2_000_000.0;
    // Boğazın ortasında devriye.
    g.build_warship(0, g.map.idx(48, 32)).unwrap();
    let mut sunk = 0;
    for _ in 0..500 {
        g.tick();
        for e in g.take_events() {
            if matches!(e, DiploEvent::TradeSunk { .. }) {
                sunk += 1;
            }
        }
    }
    assert_eq!(sunk, 0, "barışta ticaret gemisi batırıldı");
    // 1'in bir ticaret gemisi denizdeyken savaş başlasın (çıkarma).
    let mut at_sea = false;
    for _ in 0..800 {
        g.tick();
        g.take_events();
        // Yeni kalkmış olsun (doğu limanının önünde), yoksa varıp gider.
        if g.ships()
            .iter()
            .any(|s| s.is_trade() && s.owner == 1 && s.x > 55.0)
        {
            at_sea = true;
            break;
        }
    }
    assert!(at_sea, "1'in ticaret gemisi çıkmadı");
    g.launch_transport(0, g.map.idx(62, 20), 0.05).unwrap();
    let gold_before = g.player(0).unwrap().gold;
    for _ in 0..120 {
        g.tick();
        for e in g.take_events() {
            if let DiploEvent::TradeSunk { by, .. } = e {
                assert_eq!(by, 0);
                sunk += 1;
            }
        }
    }
    assert!(sunk > 0, "savaşta ticaret gemisi batırılmadı");
    assert!(g.player(0).unwrap().gold > gold_before);
}

#[test]
fn allies_win_together_when_everyone_left_is_allied() {
    let rules = Rules {
        win_land_ratio: 2.0,
        ..Rules::default()
    };
    let mut g = duel_with(true, 0, 13, rules);
    g.tick();
    assert_eq!(g.phase, GamePhase::Playing);
    g.propose_alliance(0, 1).unwrap();
    g.answer_alliance(1, 0, true).unwrap();
    g.tick();
    assert_eq!(g.phase, GamePhase::Over);
    let mut w = g.winners().to_vec();
    w.sort();
    assert_eq!(w, vec![0, 1]);
    // Kazanan koalisyonun en büyük üyesidir.
    let lead = g.winner().unwrap();
    assert!(g.player(lead).unwrap().tiles >= g.player(1 - lead).unwrap().tiles);
}

#[test]
fn free_for_all_alliance_land_does_not_win_but_team_land_does() {
    // Kabile sağ: herkes koalisyonda değil.
    let rules = Rules {
        win_land_ratio: 0.9,
        ..Rules::default()
    };
    let mut g = duel_with(true, 1, 14, rules);
    g.propose_alliance(0, 1).unwrap();
    g.answer_alliance(1, 0, true).unwrap();
    g.tick();
    assert_eq!(
        g.phase,
        GamePhase::Playing,
        "serbest oyunda toprak toplanmaz"
    );

    // Takım oyununda aynı durum zaferdir.
    let rules = Rules {
        win_land_ratio: 0.9,
        teams: 2,
        ..Rules::default()
    };
    let mut g = Game::new(islands(true), "Komutan".into(), 2, 1, rules, 14);
    g.spawn_human(g.map.idx(20, 32)).unwrap();
    let mate = (1..3u16).find(|&p| g.same_team(0, p)).unwrap();
    for y in 12..52 {
        for x in 8..88 {
            let t = g.map.idx(x, y);
            if g.map.is_land(t) {
                g.conquer(t, if x < 48 { 0 } else { mate });
            }
        }
    }
    g.tick();
    assert_eq!(g.phase, GamePhase::Over);
    assert!(g.winners().contains(&0) && g.winners().contains(&mate));
}

#[test]
fn team_mode_makes_permanent_unbreakable_alliances() {
    let map = pbattle_map::Map::generate(5, 192, 128, 0.5).unwrap();
    let rules = Rules {
        teams: 2,
        ..Rules::default()
    };
    let mut g = Game::new(map, "Komutan".into(), 5, 1, rules, 5);
    let t = g.random_land_tile();
    g.spawn_human(t).unwrap();
    let teams: Vec<Option<u8>> = g.players().iter().map(|p| p.team).collect();
    assert_eq!(teams[0], Some(0));
    assert_eq!(teams[6], None, "kabile takımsız");
    let mates: Vec<u16> = (1..6).filter(|&p| g.same_team(0, p)).collect();
    let foes: Vec<u16> = (1..6).filter(|&p| !g.same_team(0, p)).collect();
    assert!(!mates.is_empty() && !foes.is_empty());
    for &m in &mates {
        assert!(g.allied(0, m));
        assert_eq!(g.betray(0, m), Err(ActionError::Teammate));
        assert_eq!(
            g.attack_with_ratio(0, Some(m), 0.3),
            Err(ActionError::Allied)
        );
    }
    for &f in &foes {
        assert!(!g.allied(0, f));
        assert_eq!(g.propose_alliance(0, f), Err(ActionError::TeamMode));
    }
    // Süresiz: uzun süre sonra da müttefik.
    for _ in 0..4000 {
        g.tick();
        if g.phase == GamePhase::Over {
            break;
        }
    }
    for &m in &mates {
        if g.player(m).is_some_and(|p| p.alive) && g.human().alive {
            assert!(g.allied(0, m));
        }
    }
}

#[test]
fn diplomacy_can_be_switched_off() {
    let rules = Rules {
        diplomacy: false,
        coalition_win: false,
        ..Rules::default()
    };
    let mut g = duel_with(true, 0, 15, rules);
    assert_eq!(g.propose_alliance(0, 1), Err(ActionError::DiplomacyOff));
}
