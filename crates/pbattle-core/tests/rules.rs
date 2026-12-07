use pbattle_core::{Game, GamePhase, Rules};
use pbattle_map::Map;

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
    assert_eq!(g.build_warship(0, strait), Err(pbattle_core::ActionError::NoPort));

    // Kıyıya liman kur ve tamamlanmasını bekle.
    g.build_at(0, pbattle_core::Buildable::Port, west_shore).unwrap();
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
    assert!(east_owned > 10, "çıkarma sonrası doğu adasında {east_owned} kare alındı");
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

    g.build_at(0, pbattle_core::Buildable::Port, west_shore).unwrap();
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
        g.build_at(0, pbattle_core::Buildable::Port, west_shore).unwrap();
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
