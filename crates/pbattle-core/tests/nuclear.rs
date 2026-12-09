use pbattle_core::{ActionError, Buildable, DiploEvent, Game, NukeKind, Rules, UnitKind};
use pbattle_map::Map;

const W: u32 = 200;
const H: u32 = 80;

/// Batıda (0) ve doğuda (1) birer büyük ada; aralarında deniz.
fn islands() -> Map {
    let mut data = vec![pbattle_map::OCEAN_BIT | 5; (W * H) as usize];
    for y in 8..72 {
        for x in (6..90).chain(110..194) {
            data[(y * W + x) as usize] = pbattle_map::LAND_BIT | 4;
        }
    }
    Map::from_terrain(W, H, data).unwrap()
}

fn duel(rules: Rules) -> Game {
    let rules = Rules {
        win_land_ratio: 2.0,
        coalition_win: false,
        ..rules
    };
    let mut g = Game::new(islands(), "Komutan".into(), 1, 0, rules, 3);
    g.spawn_human(g.map.idx(40, 40)).unwrap();
    for y in 8..72 {
        for x in (6..90).chain(110..194) {
            let t = g.map.idx(x, y);
            g.conquer(t, if x < 100 { 0 } else { 1 });
        }
    }
    for p in 0..2u16 {
        let pl = g.player_mut(p).unwrap();
        pl.immunity_until = 0;
        pl.troops = 100_000.0;
        pl.gold = 50_000_000.0;
    }
    g
}

fn build(g: &mut Game, p: u16, what: Buildable, x: u32, y: u32) {
    g.build_at(p, what, g.map.idx(x, y)).unwrap();
}

fn finish_building(g: &mut Game) {
    let n = g.rules.sam_build_ticks.max(g.rules.silo_build_ticks) + 2;
    for _ in 0..n {
        g.tick();
    }
}

fn fly(g: &mut Game) -> Vec<DiploEvent> {
    let mut ev = Vec::new();
    for _ in 0..2000 {
        g.tick();
        ev.extend(g.take_events());
        if g.nukes().is_empty() {
            break;
        }
    }
    ev
}

#[test]
fn atom_bomb_needs_a_silo_and_wipes_the_blast_zone() {
    let mut g = duel(Rules::default());
    let target = g.map.idx(150, 40);
    assert_eq!(
        g.launch_nuke(0, NukeKind::Atom, target),
        Err(ActionError::NoSilo)
    );
    build(&mut g, 0, Buildable::MissileSilo, 30, 40);
    build(&mut g, 1, Buildable::City, 150, 40);
    finish_building(&mut g);
    let (tiles0, troops0) = {
        let p = g.player(1).unwrap();
        (p.tiles, p.troops)
    };
    let gold0 = g.player(0).unwrap().gold;
    let mut control = g.clone();
    g.launch_nuke(0, NukeKind::Atom, target).unwrap();
    assert_eq!(g.player(0).unwrap().gold, gold0 - NukeKind::Atom.cost());
    // Silo dolana kadar ikinci atış yok.
    assert_eq!(
        g.launch_nuke(0, NukeKind::Atom, target),
        Err(ActionError::NoSilo)
    );
    assert!(g.diplomacy().opinion(1, 0) < -40.0);
    let ev = fly(&mut g);
    while control.tick < g.tick {
        control.tick();
    }
    assert!(
        ev.iter()
            .any(|e| matches!(e, DiploEvent::NukeHit { tiles, .. } if *tiles > 150))
    );
    assert_eq!(g.owner_at(target), None, "merkez tarafsızlaştı");
    assert!(g.player(1).unwrap().tiles < tiles0 - 150);
    let _ = troops0;
    assert!(g.player(1).unwrap().troops < control.player(1).unwrap().troops * 0.97);
    assert!(
        !g.units()
            .iter()
            .any(|u| u.owner == 1 && u.kind == UnitKind::City),
        "şehir yıkıldı"
    );
    assert_eq!(g.player(1).unwrap().built_cities, 0);
    assert!(g.fallout_level(target) > 0.9);
    assert!(g.fallout_modifiers(target).0 > 1.5);
    // Serpinti zamanla söner.
    for _ in 0..g.rules.fallout_ticks + 60 {
        g.tick();
    }
    assert_eq!(g.fallout_level(target), 0.0);
    assert!(!g.has_fallout());
}

#[test]
fn hydrogen_bomb_is_much_bigger_than_atom() {
    let mut a = duel(Rules::default());
    let mut h = duel(Rules::default());
    for g in [&mut a, &mut h] {
        build(g, 0, Buildable::MissileSilo, 30, 40);
        finish_building(g);
    }
    let t = a.map.idx(150, 40);
    a.launch_nuke(0, NukeKind::Atom, t).unwrap();
    h.launch_nuke(0, NukeKind::Hydrogen, t).unwrap();
    fly(&mut a);
    fly(&mut h);
    let lost_a = 84 * 64 - a.player(1).unwrap().tiles;
    let lost_h = 84 * 64 - h.player(1).unwrap().tiles;
    assert!(lost_h > lost_a * 4, "atom {lost_a}, hidrojen {lost_h}");
}

#[test]
fn sam_intercepts_bombs_but_not_mirv_warheads() {
    let mut g = duel(Rules::default());
    build(&mut g, 0, Buildable::MissileSilo, 30, 40);
    build(&mut g, 0, Buildable::MissileSilo, 30, 20);
    build(&mut g, 1, Buildable::SamLauncher, 150, 40);
    finish_building(&mut g);
    let t = g.map.idx(150, 44);
    let tiles0 = g.player(1).unwrap().tiles;
    g.launch_nuke(0, NukeKind::Atom, t).unwrap();
    let ev = fly(&mut g);
    assert!(
        ev.iter()
            .any(|e| matches!(e, DiploEvent::NukeIntercepted { by: 1, .. }))
    );
    assert!(!ev.iter().any(|e| matches!(e, DiploEvent::NukeHit { .. })));
    assert_eq!(g.player(1).unwrap().tiles, tiles0);
    // Rampa dolarken ikinci bomba geçer.
    g.launch_nuke(0, NukeKind::Atom, t).unwrap();
    let ev = fly(&mut g);
    assert!(ev.iter().any(|e| matches!(e, DiploEvent::NukeHit { .. })));

    // MIRV: rampa dolu olsa da başlıklar geçer, ülkeye yayılır.
    let mut g = duel(Rules::default());
    build(&mut g, 0, Buildable::MissileSilo, 30, 40);
    build(&mut g, 1, Buildable::SamLauncher, 150, 40);
    finish_building(&mut g);
    let tiles0 = g.player(1).unwrap().tiles;
    g.launch_nuke(0, NukeKind::Mirv, g.map.idx(150, 40))
        .unwrap();
    let ev = fly(&mut g);
    let hits = ev
        .iter()
        .filter(|e| {
            matches!(
                e,
                DiploEvent::NukeHit {
                    kind: NukeKind::Warhead,
                    ..
                }
            )
        })
        .count();
    assert!(hits >= 12, "{hits} başlık düştü");
    assert!(
        !ev.iter()
            .any(|e| matches!(e, DiploEvent::NukeIntercepted { .. }))
    );
    assert!(g.player(1).unwrap().tiles < tiles0 * 2 / 3);
    assert_eq!(g.player(0).unwrap().tiles, 84 * 64, "saldıran zarar görmez");
}

#[test]
fn cannot_nuke_allies_own_land_or_when_nukes_are_off() {
    let mut g = duel(Rules::default());
    build(&mut g, 0, Buildable::MissileSilo, 30, 40);
    finish_building(&mut g);
    assert_eq!(
        g.launch_nuke(0, NukeKind::Atom, g.map.idx(60, 40)),
        Err(ActionError::InvalidTarget)
    );
    assert_eq!(
        g.launch_nuke(0, NukeKind::Mirv, g.map.idx(100, 40)),
        Err(ActionError::InvalidTarget),
        "MIRV yalnız bir ülkeye"
    );
    g.propose_alliance(0, 1).unwrap();
    g.answer_alliance(1, 0, true).unwrap();
    assert_eq!(
        g.launch_nuke(0, NukeKind::Atom, g.map.idx(150, 40)),
        Err(ActionError::Allied)
    );
    g.player_mut(0).unwrap().gold = 10.0;
    g.betray(0, 1).unwrap();
    assert_eq!(
        g.launch_nuke(0, NukeKind::Atom, g.map.idx(150, 40)),
        Err(ActionError::NotEnoughGold)
    );

    let mut g = duel(Rules {
        nukes: false,
        ..Rules::default()
    });
    assert_eq!(
        g.launch_nuke(0, NukeKind::Atom, g.map.idx(150, 40)),
        Err(ActionError::NukesOff)
    );
}

#[test]
fn nukes_in_flight_survive_save_and_load() {
    let mut g = duel(Rules::default());
    build(&mut g, 0, Buildable::MissileSilo, 30, 40);
    finish_building(&mut g);
    g.launch_nuke(0, NukeKind::Hydrogen, g.map.idx(150, 40))
        .unwrap();
    for _ in 0..10 {
        g.tick();
    }
    let text = ron::to_string(&g).unwrap();
    let mut back: Game = ron::from_str(&text).unwrap();
    assert_eq!(back.nukes().len(), 1);
    fly(&mut g);
    fly(&mut back);
    assert_eq!(g.player(1).unwrap().tiles, back.player(1).unwrap().tiles);
    assert_eq!(g.fallout_bytes(), back.fallout_bytes());
}
