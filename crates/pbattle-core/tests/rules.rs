use pbattle_core::{Game, GamePhase, Plan, Rules};
use pbattle_map::{LAND_BIT, Map, RIVER_BIT};

fn small_game(seed: u64) -> Game {
    let map = Map::generate(seed, 192, 128, 0.5).unwrap();
    Game::new(map, "Oyuncu".into(), 2, 1, Rules::default(), seed)
}

fn spawn_now(g: &mut Game) {
    let mut t = g.random_land_tile();
    if g.owner_at(t).is_some() {
        t = 0;
    }
    g.spawn_human(t).unwrap();
}

#[test]
fn spawn_starts_playing_and_grants_tiles() {
    let mut g = small_game(1);
    assert_eq!(g.phase, GamePhase::Spawn);
    spawn_now(&mut g);
    assert_eq!(g.phase, GamePhase::Playing);
    assert!(g.human().tiles > 50);
    assert!(g.players().len() >= 3);
    assert!(g.players().iter().all(|p| p.spawned));
}

#[test]
fn neutral_attack_conquers_and_spends_troops() {
    let mut g = small_game(2);
    spawn_now(&mut g);
    g.player_mut(0).unwrap().troops = 100_000.0;
    let before_tiles = g.player(0).unwrap().tiles;
    let before_troops = g.player(0).unwrap().troops;
    g.attack(0, None).unwrap();
    assert!(g.player(0).unwrap().troops < before_troops);
    for _ in 0..200 {
        g.tick();
    }
    assert!(g.player(0).unwrap().tiles > before_tiles);
}

#[test]
fn attack_without_troops_fails() {
    let mut g = small_game(3);
    spawn_now(&mut g);
    g.player_mut(0).unwrap().troops = 10.0;
    assert!(g.attack(0, None).is_err());
}

#[test]
fn cannot_attack_self_or_dead_nation() {
    let mut g = small_game(4);
    spawn_now(&mut g);
    g.player_mut(0).unwrap().troops = 500_000.0;
    assert!(g.attack(0, Some(0)).is_err());
    g.player_mut(1).unwrap().alive = false;
    assert!(g.attack(0, Some(1)).is_err());
}

#[test]
fn building_requires_gold_and_land() {
    let mut g = small_game(5);
    spawn_now(&mut g);
    let tile = *g.tiles_of(0).collect::<Vec<_>>().first().unwrap();
    // Altın yok.
    assert!(g.build_at(0, pbattle_core::Buildable::City, tile).is_err());
    g.player_mut(0).unwrap().gold = 5_000_000.0;
    // Aynı kareye iki yapı olmaz.
    let mut placed = 0;
    for t in g.tiles_of(0).collect::<Vec<_>>() {
        if g.build_at(0, pbattle_core::Buildable::City, t).is_ok() {
            placed += 1;
            assert!(g.build_at(0, pbattle_core::Buildable::City, t).is_err());
            break;
        }
    }
    assert_eq!(placed, 1);
    for _ in 0..40 {
        g.tick();
    }
    assert_eq!(g.city_count(0), 1);
}

#[test]
fn defense_post_changes_losses() {
    let mut g = small_game(6);
    spawn_now(&mut g);
    g.player_mut(0).unwrap().gold = 1_000_000.0;
    let t = *g.tiles_of(0).collect::<Vec<_>>().first().unwrap();
    g.build_at(0, pbattle_core::Buildable::DefensePost, t)
        .unwrap();
    for _ in 0..60 {
        g.tick();
    }
    assert!(g.active_defense_post_near(t, 0));
}

#[test]
fn deterministic_ticks() {
    let mut a = small_game(77);
    let mut b = small_game(77);
    let tile = (0..a.map.len() as u32)
        .find(|&t| a.map.is_land(t) && !a.map.is_impassable(t))
        .unwrap();
    a.spawn_human(tile).unwrap();
    b.spawn_human(tile).unwrap();
    for _ in 0..150 {
        a.tick();
        b.tick();
    }
    assert_eq!(a.owner_list(), b.owner_list());
    assert_eq!(a.player(0).unwrap().troops, b.player(0).unwrap().troops);
    assert_eq!(a.player(1).unwrap().tiles, b.player(1).unwrap().tiles);
}

#[test]
fn win_at_threshold_ends_game() {
    let mut g = small_game(8);
    spawn_now(&mut g);
    for t in g.tiles_of(1).collect::<Vec<_>>() {
        g.conquer(t, 0);
    }
    // Kalan kara parçalarını da ver.
    for t in 0..g.map.len() as u32 {
        if g.map.is_land(t) && !g.map.is_impassable(t) {
            g.conquer(t, 0);
        }
    }
    let r = g.tick();
    assert_eq!(g.phase, GamePhase::Over);
    assert_eq!(r.winner, Some(0));
}

#[test]
fn spawn_human_after_ticks_does_not_double_spawn_ai() {
    let mut g = small_game(15);
    // Doğma evresinde birkaç AI zaten doğsun.
    for _ in 0..10 {
        g.tick();
    }
    let ai1_tiles_before = g.player(1).unwrap().tiles;
    assert!(ai1_tiles_before > 0);
    let tile = (0..g.map.len() as u32)
        .find(|&t| g.is_conquerable(t) && g.owner_at(t).is_none())
        .unwrap();
    g.spawn_human(tile).unwrap();
    // Önceden doğan AI ikinci kez yerleştirilmemeli.
    assert_eq!(g.player(1).unwrap().tiles, ai1_tiles_before);
}

/// Deniz testleri için iki adalı deterministik harita: batı adası ve doğu adası.
fn two_islands_map() -> Map {
    let w = 96u32;
    let h = 64u32;
    let mut data = vec![pbattle_map::OCEAN_BIT | 5; (w * h) as usize];
    for y in 12..52 {
        for x in 8..34 {
            data[(y * w + x) as usize] = pbattle_map::LAND_BIT | 4;
        }
        for x in 62..88 {
            data[(y * w + x) as usize] = pbattle_map::LAND_BIT | 4;
        }
    }
    Map::from_terrain(w, h, data).unwrap()
}

#[test]
fn port_requires_shore_and_enables_warship() {
    let map = two_islands_map();
    let mut g = Game::new(map, "Komutan".into(), 1, 0, Rules::default(), 101);
    let west_inland = g.map.idx(20, 32);
    let west_shore = g.map.idx(33, 32);
    let strait = g.map.idx(48, 32);
    g.spawn_human(west_inland).unwrap();
    // Batı adasının tamamını insan oyuncuya ver.
    for y in 12..52 {
        for x in 8..34 {
            g.conquer(g.map.idx(x, y), 0);
        }
    }
    g.player_mut(0).unwrap().gold = 2_000_000.0;

    // İç karaya liman kurulamaz.
    assert_eq!(
        g.build_at(0, pbattle_core::Buildable::Port, west_inland),
        Err(pbattle_core::ActionError::NotShore)
    );
    // Liman yokken savaş gemisi üretilemez.
    assert_eq!(
        g.build_warship(0, strait),
        Err(pbattle_core::ActionError::NoPort)
    );

    // Kıyıya liman kur ve tamamlanmasını bekle.
    g.build_at(0, pbattle_core::Buildable::Port, west_shore)
        .unwrap();
    for _ in 0..35 {
        g.tick();
    }
    assert_eq!(g.port_count(0), 1);

    // Artık savaş gemisi üretilebilir.
    let ship_id = g.build_warship(0, strait).unwrap();
    assert_eq!(g.warship_count(0), 1);
    assert!(g.ship(ship_id).is_some_and(|s| s.is_warship()));

    // Devriye noktasını taşı.
    let new_patrol = g.map.idx(48, 16);
    g.move_warship(0, ship_id, new_patrol).unwrap();
    assert_eq!(g.ship(ship_id).unwrap().patrol_center(), Some(new_patrol));
}

#[test]
fn transport_lands_across_water_and_conquers_island() {
    let map = two_islands_map();
    let mut g = Game::new(map, "Komutan".into(), 0, 0, Rules::default(), 102);
    let west_center = g.map.idx(22, 32);
    let east_shore = g.map.idx(62, 32);
    g.spawn_human(west_center).unwrap();
    for y in 12..52 {
        for x in 8..34 {
            g.conquer(g.map.idx(x, y), 0);
        }
    }
    g.player_mut(0).unwrap().troops = 80_000.0;
    assert_eq!(g.owner_at(east_shore), None);

    let ship_id = g.launch_transport(0, east_shore, 0.5).unwrap();
    assert_eq!(g.transport_count(0), 1);
    assert!(g.ship(ship_id).is_some_and(|s| s.is_transport()));

    // Gemi denizi geçip doğu adasına çıkarma yapsın ve yayılsın.
    for _ in 0..80 {
        g.tick();
    }
    assert_eq!(g.owner_at(east_shore), Some(0));
    let east_owned = (12..52)
        .flat_map(|y| (62..88).map(move |x| (x, y)))
        .filter(|&(x, y)| g.owner_at(g.map.idx(x, y)) == Some(0))
        .count();
    assert!(
        east_owned > 10,
        "çıkarma sonrası doğu adasında {east_owned} kare alındı"
    );
}

#[test]
fn transport_retreat_returns_troops() {
    let map = two_islands_map();
    let mut g = Game::new(map, "Komutan".into(), 0, 0, Rules::default(), 103);
    let west_center = g.map.idx(22, 32);
    let east_shore = g.map.idx(62, 32);
    g.spawn_human(west_center).unwrap();
    for y in 12..52 {
        for x in 8..34 {
            g.conquer(g.map.idx(x, y), 0);
        }
    }
    g.player_mut(0).unwrap().troops = 60_000.0;
    let ship_id = g.launch_transport(0, east_shore, 0.5).unwrap();
    assert!((g.player(0).unwrap().troops - 30_000.0).abs() < 1.0);

    for _ in 0..8 {
        g.tick();
    }
    g.retreat_ship(0, ship_id).unwrap();
    assert!(g.ship(ship_id).unwrap().is_retreating());

    let troops_before_return = g.player(0).unwrap().troops;
    for _ in 0..40 {
        g.tick();
    }
    assert_eq!(g.transport_count(0), 0);
    assert_eq!(g.owner_at(east_shore), None);
    assert!(
        g.player(0).unwrap().troops > troops_before_return + 25_000.0,
        "geri çekilen askerler iade edilmeli"
    );
}

#[test]
fn warship_sinks_enemy_transport_and_gains_veterancy() {
    let map = two_islands_map();
    let rules = Rules {
        spawn_immunity_seconds: 0,
        ..Rules::default()
    };
    let mut g = Game::new(map, "Komutan".into(), 1, 0, rules, 104);
    let west_shore = g.map.idx(33, 32);
    let east_shore = g.map.idx(62, 32);
    let strait = g.map.idx(48, 32);

    g.spawn_human(g.map.idx(20, 32)).unwrap();
    // Batı adası oyuncu 0, doğu adası oyuncu 1.
    for y in 12..52 {
        for x in 8..34 {
            g.conquer(g.map.idx(x, y), 0);
        }
        for x in 62..88 {
            g.conquer(g.map.idx(x, y), 1);
        }
    }
    g.player_mut(0).unwrap().gold = 2_000_000.0;
    g.player_mut(1).unwrap().troops = 80_000.0;
    g.player_mut(0).unwrap().immunity_until = 0;
    g.player_mut(1).unwrap().immunity_until = 0;

    g.build_at(0, pbattle_core::Buildable::Port, west_shore)
        .unwrap();
    for _ in 0..35 {
        g.tick();
    }
    let ws_id = g.build_warship(0, strait).unwrap();
    let base_hp = g.ship(ws_id).unwrap().max_hp;
    // Savaş gemisi boğazda yerini alsın.
    for _ in 0..20 {
        g.tick();
    }
    let gold_before = g.player(0).unwrap().gold;

    // Düşman taşıma gemisi boğazı geçmeye çalışsın.
    let tr_id = g.launch_transport(1, west_shore, 0.4).unwrap();
    assert!(g.ship(tr_id).is_some());

    for _ in 0..80 {
        g.tick();
    }
    assert!(g.ship(tr_id).is_none(), "düşman taşıma gemisi batırılmalı");
    let ws = g.ship(ws_id).expect("savaş gemisi hayatta kalmalı");
    assert_eq!(ws.kills(), 1);
    assert_eq!(ws.veterancy(), 1);
    assert!(ws.max_hp > base_hp, "gazilik can üst sınırını artırmalı");
    assert!(g.player(0).unwrap().gold > gold_before + 20_000.0);
    // Düşman batı adasına çıkamamış olmalı.
    assert_eq!(g.owner_at(west_shore), Some(0));
    assert_eq!(g.owner_at(east_shore), Some(1));
}

#[test]
fn naval_simulation_is_deterministic() {
    let run_naval = || {
        let map = two_islands_map();
        let rules = Rules {
            spawn_immunity_seconds: 0,
            ..Rules::default()
        };
        let mut g = Game::new(map, "Komutan".into(), 1, 0, rules, 202);
        let west_shore = g.map.idx(33, 32);
        let strait = g.map.idx(48, 32);
        g.spawn_human(g.map.idx(20, 32)).unwrap();
        for y in 12..52 {
            for x in 8..34 {
                g.conquer(g.map.idx(x, y), 0);
            }
            for x in 62..88 {
                g.conquer(g.map.idx(x, y), 1);
            }
        }
        g.player_mut(0).unwrap().gold = 2_000_000.0;
        g.player_mut(1).unwrap().troops = 80_000.0;
        g.player_mut(0).unwrap().immunity_until = 0;
        g.player_mut(1).unwrap().immunity_until = 0;
        g.build_at(0, pbattle_core::Buildable::Port, west_shore)
            .unwrap();
        for _ in 0..35 {
            g.tick();
        }
        g.build_warship(0, strait).unwrap();
        g.launch_transport(1, west_shore, 0.35).unwrap();
        for _ in 0..60 {
            g.tick();
        }
        g
    };
    let a = run_naval();
    let b = run_naval();
    assert_eq!(a.owner_list(), b.owner_list());
    assert_eq!(a.ships().len(), b.ships().len());
    for (sa, sb) in a.ships().iter().zip(b.ships()) {
        assert_eq!(sa.id, sb.id);
        assert_eq!(sa.x.to_bits(), sb.x.to_bits());
        assert_eq!(sa.y.to_bits(), sb.y.to_bits());
        assert_eq!(sa.hp.to_bits(), sb.hp.to_bits());
        assert_eq!(sa.kills(), sb.kills());
    }
}

// --- Stratejik noktalar, yükseklik ve hedefli saldırı ---

use pbattle_core::SiteKind;
use pbattle_map::Terrain;

fn site_game(seed: u64) -> Game {
    let map = Map::generate(seed, 512, 320, 0.5).unwrap();
    Game::new(map, "Oyuncu".into(), 3, 0, Rules::default(), seed)
}

#[test]
fn sites_are_deterministic_and_fit_terrain() {
    let a = site_game(31);
    let b = site_game(31);
    let tiles = |g: &Game| {
        g.sites()
            .iter()
            .map(|s| (s.kind, s.tile))
            .collect::<Vec<_>>()
    };
    assert_eq!(tiles(&a), tiles(&b));
    assert!(
        SiteKind::ALL
            .iter()
            .all(|k| a.sites().iter().any(|s| s.kind == *k))
    );
    for s in a.sites() {
        assert!(a.is_conquerable(s.tile));
        match s.kind {
            SiteKind::Mine => assert!(a.map.magnitude(s.tile) >= 12),
            SiteKind::Town => assert_eq!(a.map.terrain(s.tile), Terrain::Plains),
            SiteKind::Fort => assert!(a.map.magnitude(s.tile) >= 10),
        }
    }
}

#[test]
fn captured_sites_pay_out() {
    let mut g = site_game(32);
    spawn_now(&mut g);
    let mine = g
        .sites()
        .iter()
        .find(|s| s.kind == SiteKind::Mine)
        .unwrap()
        .tile;
    let town = g
        .sites()
        .iter()
        .find(|s| s.kind == SiteKind::Town)
        .unwrap()
        .tile;
    let fort = g
        .sites()
        .iter()
        .find(|s| s.kind == SiteKind::Fort)
        .unwrap()
        .tile;

    g.tick();
    let g0 = g.player(0).unwrap().gold;
    g.tick();
    let base_income = g.player(0).unwrap().gold - g0;
    let cap_before = g.max_troops(0);
    let land_before = g.income(0).land;

    for t in [mine, town, fort] {
        g.conquer(t, 0);
    }
    // Toprak geliri de büyüyen ülkeyle artar; onu ayır.
    let land_gain = g.income(0).land - land_before;
    let g1 = g.player(0).unwrap().gold;
    g.tick();
    let income = g.player(0).unwrap().gold - g1;
    assert!((income - base_income - land_gain - g.rules.mine_gold_per_tick).abs() < 1e-6);
    assert!(g.max_troops(0) - cap_before >= g.rules.town_troop_cap - 1.0);
    let (loss, speed) = g.defense_modifiers(fort, 0);
    assert_eq!(
        (loss, speed),
        (g.rules.fort_defense_bonus, g.rules.fort_speed_bonus)
    );
    let far = g.defense_modifiers(fort, 1);
    assert_eq!(far, (1.0, 1.0));
}

fn flat_game(w: u32, h: u32, mag: impl Fn(u32, u32) -> u8) -> Game {
    let mut data = vec![0u8; (w * h) as usize];
    for y in 0..h {
        for x in 0..w {
            data[(y * w + x) as usize] = LAND_BIT | mag(x, y);
        }
    }
    let map = Map::from_terrain(w, h, data).unwrap();
    let mut g = Game::new(map, "Oyuncu".into(), 1, 0, Rules::default(), 7);
    g.phase = GamePhase::Playing;
    g
}

#[test]
fn uphill_attacks_cost_more_than_downhill() {
    let mut g = flat_game(20, 3, |x, _| if x < 10 { 0 } else { 25 });
    for y in 0..3 {
        for x in 0..10 {
            let t = g.map.idx(x, y);
            g.conquer(t, 0);
        }
        for x in 10..20 {
            let t = g.map.idx(x, y);
            g.conquer(t, 1);
        }
    }
    let (up, up_speed) = g.slope_modifiers(0, g.map.idx(10, 1));
    let (down, _) = g.slope_modifiers(1, g.map.idx(9, 1));
    assert!(up > 1.5 && up_speed > 1.0, "yokuş yukarı {up}");
    assert!(down < 1.0, "yokuş aşağı {down}");
    let (level, _) = g.slope_modifiers(0, g.map.idx(9, 1));
    assert_eq!(level, 1.0, "kendi karesi içi düz");
}

fn wedge_game(fy: u32) -> (Game, u32) {
    let mut g = flat_game(160, 60, |_, _| 2);
    for y in 0..60 {
        for x in 0..2 {
            let t = g.map.idx(x, y);
            g.conquer(t, 0);
        }
    }
    g.player_mut(0).unwrap().troops = 400_000.0;
    let f = g.map.idx(150, fy);
    (g, f)
}

fn closest_to(g: &Game, f: u32) -> f64 {
    let (fx, fy) = (g.map.x(f) as f64, g.map.y(f) as f64);
    g.tiles_of(0)
        .map(|t| ((g.map.x(t) as f64 - fx).powi(2) + (g.map.y(t) as f64 - fy).powi(2)).sqrt())
        .fold(f64::MAX, f64::min)
}

#[test]
fn focused_attack_closes_in_on_its_target() {
    // Aynı asker, aynı süre: odaklı cephe hedefe belirgin biçimde daha çok
    // yaklaşmalı; odak kuzeyde de güneyde de aynı işlemeli.
    for fy in [5, 55] {
        let run = |focus: bool| {
            let (mut g, f) = wedge_game(fy);
            g.attack_toward(0, None, 0.5, focus.then_some(f)).unwrap();
            for _ in 0..100 {
                g.tick();
            }
            closest_to(&g, f)
        };
        let with = run(true);
        let without = run(false);
        assert!(
            with < without * 0.6,
            "odak y={fy}: odaklı {with:.0}, odaksız {without:.0}"
        );
    }
}

#[test]
fn focused_attack_is_a_wedge_not_a_needle() {
    // Cephe tick başına en çok bir katman ilerler: 20 tickte uç 20 kareden
    // fazla ilerleyemez ve uç kalın kalır.
    let (mut g, f) = wedge_game(30);
    g.attack_toward(0, None, 1.0, Some(f)).unwrap();
    for _ in 0..20 {
        g.tick();
    }
    let reach = (0..160u32)
        .rev()
        .find(|&x| (0..60).any(|y| g.owner_at(g.map.idx(x, y)) == Some(0)))
        .unwrap();
    assert!(reach <= 2 + 20, "uç {reach}. sütunda");
    let tip_width = (0..60)
        .filter(|&y| g.owner_at(g.map.idx(reach - 3, y)) == Some(0))
        .count();
    assert!(
        tip_width >= 4,
        "ucun 3 kare gerisi yalnız {tip_width} kare eninde"
    );
}

#[test]
fn finished_attack_leaves_no_holes() {
    let (mut g, f) = wedge_game(30);
    g.attack_toward(0, None, 0.1, Some(f)).unwrap();
    for _ in 0..600 {
        g.tick();
    }
    assert!(
        g.attacks().is_empty(),
        "saldırı askeri tükenip bitmeli: {} kare, {:?} asker kaldı",
        g.player(0).unwrap().tiles,
        g.attacks().first().map(|a| a.troops)
    );
    let mut buf = [0u32; 4];
    let holes = (0..g.map.len() as u32)
        .filter(|&t| g.owner_at(t).is_none())
        .filter(|&t| {
            let n = g.map.neighbors4(t, &mut buf);
            buf[..n].iter().all(|&b| g.owner_at(b) == Some(0))
        })
        .count();
    assert_eq!(holes, 0, "kuşatılmış boş kare kaldı");
}

fn flat_game_with(w: u32, h: u32, rules: Rules, tile: impl Fn(u32, u32) -> u8) -> Game {
    let mut data = vec![0u8; (w * h) as usize];
    for y in 0..h {
        for x in 0..w {
            data[(y * w + x) as usize] = LAND_BIT | tile(x, y);
        }
    }
    let map = Map::from_terrain(w, h, data).unwrap();
    let mut g = Game::new(map, "Oyuncu".into(), 1, 0, rules, 7);
    g.phase = GamePhase::Playing;
    g
}

/// Batıdan doğuya tarafsız yayılma `ticks` sonunda nehrin (x=20) ötesinde
/// kaç kare aldı.
fn beyond_river(river: bool) -> usize {
    let rules = Rules {
        win_land_ratio: 2.0,
        ..Rules::default()
    };
    let mut g = flat_game_with(60, 20, rules, |x, _| {
        2 | if river && x == 20 { RIVER_BIT } else { 0 }
    });
    for y in 0..20 {
        for x in 0..2 {
            let t = g.map.idx(x, y);
            g.conquer(t, 0);
        }
    }
    g.player_mut(0).unwrap().troops = 200_000.0;
    g.attack_toward(0, None, 0.4, None).unwrap();
    for _ in 0..60 {
        g.tick();
    }
    g.tiles_of(0).filter(|&t| g.map.x(t) > 20).count()
}

#[test]
fn rivers_slow_crossings_and_feed_their_owners() {
    let dry = beyond_river(false);
    let wet = beyond_river(true);
    assert!(dry > 0, "nehirsiz harita yayılmalı");
    assert!(
        (wet as f64) < dry as f64 * 0.9,
        "nehir geçişi yavaşlatmalı: nehirli {wet}, nehirsiz {dry}"
    );

    let rules = Rules {
        win_land_ratio: 2.0,
        ..Rules::default()
    };
    let mut g = flat_game_with(30, 10, rules, |x, _| {
        2 | if x == 15 { RIVER_BIT } else { 0 }
    });
    assert_eq!(g.river_tiles().len(), 10);
    // İki oyuncunun da toprağı olsun; yoksa tek kalan kazanır, oyun biter.
    for y in 0..10 {
        let t = g.map.idx(0, y);
        g.conquer(t, 0);
        let t = g.map.idx(29, y);
        g.conquer(t, 1);
    }
    g.player_mut(0).unwrap().spawned = true;
    g.player_mut(1).unwrap().spawned = true;
    g.tick();
    let g0 = g.player(0).unwrap().gold;
    g.tick();
    let base = g.player(0).unwrap().gold - g0;
    let land_before = g.income(0).land;
    for y in 0..10 {
        let t = g.map.idx(15, y);
        g.conquer(t, 0);
    }
    assert_eq!(g.river_count_of(0), 10);
    let land_gain = g.income(0).land - land_before;
    let g1 = g.player(0).unwrap().gold;
    g.tick();
    let income = g.player(0).unwrap().gold - g1;
    assert!(
        (income - base - land_gain - 10.0 * g.rules.river_gold_per_tile).abs() < 1e-6,
        "gelir {income}, taban {base}"
    );
}

/// Batıdaki oyuncu doğudaki ulusa saldırır; `(ilerleme, harcanan asker)`.
const ATTACKER: f64 = 200_000.0;

fn deep_push(supply_range: u32, town_at: Option<u32>) -> (u32, f64, u32) {
    let rules = Rules {
        supply_range,
        site_density: 0.0,
        win_land_ratio: 2.0,
        ..Rules::default()
    };
    let (w, h) = (200u32, 12u32);
    let mut g = flat_game_with(w, h, rules, |_, _| 2);
    for y in 0..h {
        for x in 0..w {
            let t = g.map.idx(x, y);
            g.conquer(t, if x < 2 { 0 } else { 1 });
        }
    }
    if let Some(x) = town_at {
        g.add_site(SiteKind::Town, g.map.idx(x, h / 2));
    }
    g.player_mut(1).unwrap().troops = 60_000.0;
    g.player_mut(0).unwrap().troops = ATTACKER;
    let before = g.player(0).unwrap().troops;
    g.attack_toward(0, Some(1), 0.5, None).unwrap();
    let sent = before - g.player(0).unwrap().troops;
    let mut depth = 0;
    for _ in 0..400 {
        g.tick();
        if let Some((d, _)) = g.supply_status(0, 1) {
            depth = depth.max(d);
        }
        if g.attacks().is_empty() {
            break;
        }
    }
    let reach = g.tiles_of(0).map(|t| g.map.x(t)).max().unwrap();
    let left: f64 = g
        .attacks()
        .iter()
        .filter(|a| a.attacker == 0)
        .map(|a| a.troops)
        .sum();
    (reach, sent - left, depth)
}

#[test]
fn supply_lines_make_deep_pushes_costly() {
    assert_eq!(Rules::default().supply_factor(10), 1.0);
    assert!(Rules::default().supply_factor(70) > 1.9);
    assert_eq!(
        Rules {
            supply_range: 0,
            ..Rules::default()
        }
        .supply_factor(500),
        1.0
    );

    // Aynı asker: ikmal açıkken cephe daha kısa mesafede tükenir.
    let (reach_free, _, _) = deep_push(0, None);
    let (reach_supply, _, depth) = deep_push(35, None);
    assert!(depth > 35, "ikmal derinliği izlenmeli: {depth}");
    assert!(
        (reach_supply as f64) < reach_free as f64 * 0.9,
        "ikmalli {reach_supply}, ikmalsiz {reach_free}"
    );
    // Yol üstündeki kasaba ileri üs olur: cephe daha uzağa gider.
    let (reach_town, _, _) = deep_push(35, Some(40));
    assert!(
        reach_town > reach_supply,
        "kasabayla {reach_town}, kasabasız {reach_supply}"
    );
}

/// Fetih parıltısı için her el değiştiren kare o tickin damgasını alır.
#[test]
fn conquered_tiles_carry_the_tick_stamp() {
    let rules = Rules {
        win_land_ratio: 2.0,
        ..Rules::default()
    };
    let mut g = flat_game_with(40, 10, rules, |_, _| 2);
    assert!(g.change_stamps().is_empty());
    for y in 0..10 {
        let t = g.map.idx(0, y);
        g.conquer(t, 0);
    }
    g.player_mut(0).unwrap().troops = 50_000.0;
    g.attack_toward(0, None, 0.5, None).unwrap();
    for _ in 0..5 {
        g.tick();
    }
    let stamps = g.change_stamps();
    assert_eq!(stamps.len(), 400);
    let newest = Game::stamp(g.tick - 1);
    assert!(
        stamps.contains(&newest),
        "son tickte alınan karenin damgası olmalı"
    );
    let untouched = g.map.idx(39, 9);
    assert_eq!(stamps[untouched as usize], 0);
    assert_eq!(Game::stamp(65_535), 1, "damga 16 bitte döner, 0'a düşmez");
}

/// Oyuncu 0 batı şeridinde, (isteğe bağlı) oyuncu 1 doğu yarıda.
fn plan_game(enemy: bool) -> Game {
    let rules = Rules {
        win_land_ratio: 2.0,
        ..Rules::default()
    };
    let mut g = flat_game_with(60, 30, rules, |_, _| 2);
    for y in 0..30 {
        for x in 0..3 {
            let t = g.map.idx(x, y);
            g.conquer(t, 0);
        }
        if enemy {
            for x in 3..60 {
                let t = g.map.idx(x, y);
                g.conquer(t, 1);
            }
        }
    }
    g.player_mut(0).unwrap().spawned = true;
    g.player_mut(1).unwrap().spawned = true;
    if !enemy {
        // Tek doğmuş oyuncu kalırsa oyun biter; ikinciye uzakta bir kare ver.
        let t = g.map.idx(59, 29);
        g.conquer(t, 1);
    }
    g.player_mut(0).unwrap().troops = 60_000.0;
    g.player_mut(1).unwrap().troops = 20_000.0;
    g
}

fn run_until_idle(g: &mut Game, attacker: u16) -> u32 {
    let mut ticks = 0;
    while g.attacks().iter().any(|a| a.attacker == attacker) && ticks < 3000 {
        g.tick();
        ticks += 1;
    }
    ticks
}

#[test]
fn zone_plan_takes_the_region_and_stops() {
    for enemy in [false, true] {
        let mut g = plan_game(enemy);
        let target = enemy.then_some(1);
        let center = g.map.idx(22, 15);
        let est = g
            .estimate_plan(0, target, Plan::Zone, center, 5)
            .expect("tahmin");
        assert!(est.reaches && est.affordable, "{enemy}: {est:?}");
        assert!(est.tiles >= 78, "daire + koridor alınmalı: {est:?}");
        g.attack_plan(0, target, Plan::Zone, center, 5, est.troops)
            .unwrap();
        let ticks = run_until_idle(&mut g, 0);
        assert!(ticks < 3000, "plan bitmeli");
        let mine = |g: &Game, x, y| g.owner_at(g.map.idx(x, y)) == Some(0);
        for (x, y) in [(22, 15), (26, 15), (22, 11), (18, 18)] {
            assert!(mine(&g, x, y), "{enemy}: bölge içi ({x},{y}) alınmalı");
        }
        for (x, y) in [(22, 2), (40, 15), (22, 28), (8, 2)] {
            assert!(!mine(&g, x, y), "{enemy}: bölge dışı ({x},{y}) alınmamalı");
        }
    }
}

#[test]
fn strike_plan_reaches_the_target_through_a_narrow_corridor() {
    let mut g = plan_game(true);
    let center = g.map.idx(40, 15);
    let est = g
        .estimate_plan(0, Some(1), Plan::Strike, center, 0)
        .expect("tahmin");
    assert!(est.reaches && est.affordable, "{est:?}");
    let before = g.player(0).unwrap().tiles;
    g.attack_plan(0, Some(1), Plan::Strike, center, 0, est.troops)
        .unwrap();
    run_until_idle(&mut g, 0);
    assert_eq!(g.owner_at(center), Some(0), "hedef alınmalı");
    let gained = g.player(0).unwrap().tiles - before;
    // 37 karelik koridor (5 geniş) ve hedef çevresi: yayılmadan çok dar.
    assert!(gained < 320, "hücum dar kalmalı, {gained} kare aldı");
    assert_eq!(g.owner_at(g.map.idx(10, 2)), Some(1), "kanat alınmamalı");
}

#[test]
fn front_arrows_point_outward_along_the_front() {
    let rules = Rules {
        win_land_ratio: 2.0,
        ..Rules::default()
    };
    let mut g = flat_game_with(60, 60, rules, |_, _| 2);
    // Ortada 12×12 ülke; tarafsız yayılmanın cephesi dört yanı sarar. Eski
    // ok tek ortalamayla ülkenin ortasına düşüyordu.
    for y in 24..36 {
        for x in 24..36 {
            let t = g.map.idx(x, y);
            g.conquer(t, 0);
        }
    }
    g.player_mut(0).unwrap().troops = 50_000.0;
    g.attack_toward(0, None, 0.5, None).unwrap();
    for _ in 0..3 {
        g.tick();
    }
    let a = g.attacks().iter().find(|a| a.attacker == 0).unwrap();
    let arrows = a.front_arrows(&g, 8);
    assert!(arrows.len() >= 4, "her yanda ok olmalı: {}", arrows.len());
    for ar in &arrows {
        let (ox, oy) = (ar.x - 30.0, ar.y - 30.0);
        let out = (ox * ar.dx + oy * ar.dy) / (ox * ox + oy * oy).sqrt();
        assert!(out > 0.5, "ok dışarı bakmalı: {ar:?}");
    }
}

#[test]
fn colorblind_palette_is_cosmetic_and_reversible() {
    let mut a = small_game(9);
    let mut b = small_game(9);
    let normal: Vec<u32> = a.players().iter().map(|p| p.color).collect();
    b.recolor(true);
    let cvd: Vec<u32> = b.players().iter().map(|p| p.color).collect();
    assert_ne!(normal, cvd);
    let mut seen = cvd.clone();
    seen.sort_unstable();
    seen.dedup();
    assert_eq!(seen.len(), cvd.len(), "renk körü paletinde tekrar");
    spawn_now(&mut a);
    spawn_now(&mut b);
    for _ in 0..300 {
        a.tick();
        b.tick();
    }
    assert_eq!(a.owner_list(), b.owner_list());
    b.recolor(false);
    let back: Vec<u32> = b.players().iter().map(|p| p.color).collect();
    assert_eq!(back, normal);
}
