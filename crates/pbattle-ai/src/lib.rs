//! Yapay zekâ. `think` her tick dışarıdan çağrılır; çekirdek AI'yı tanımaz.
//! Tüm rastgelelik oyunun PRNG'sinden gelir, böylece kayıtlar deterministiktir.

use pbattle_core::{Buildable, Game, GamePhase, PlayerId, PlayerKind, UnitKind};

pub fn think(game: &mut Game) {
    if game.phase != GamePhase::Playing {
        return;
    }
    let ids: Vec<(PlayerId, PlayerKind)> = game
        .players()
        .iter()
        .filter(|p| p.kind.is_ai() && p.alive && p.spawned)
        .map(|p| (p.id, p.kind))
        .collect();
    for (id, kind) in ids {
        // Her oyuncu kendi ritminde düşünür: uluslar 0,4 sn, kabileler 0,8 sn.
        let period = if kind == PlayerKind::Bot { 8 } else { 4 };
        if (game.tick + id as u64).is_multiple_of(period) {
            think_player(game, id, kind);
        }
    }
}

fn think_player(game: &mut Game, id: PlayerId, kind: PlayerKind) {
    let Some(p) = game.player(id) else { return };
    let troops = p.troops;
    let gold = p.gold;
    let built_cities = p.built_cities;
    let built_posts = p.built_defense_posts;
    let built_ports = p.built_ports;
    let cap = game.max_troops(id);

    if kind == PlayerKind::Nation {
        build(game, id, gold, built_cities, built_posts, built_ports);
    }

    let under_attack = game.attacks().iter().any(|a| a.target == Some(id));
    let reserve = if under_attack { 0.45 } else { 0.30 };
    if troops < cap * reserve {
        return;
    }

    // En zayıf komşu: toprağına göre asker yoğunluğu en düşük olan.
    let mut best: Option<(PlayerId, f64)> = None;
    let mut seen = Vec::new();
    for (other, _) in game.enemy_contacts(id) {
        if seen.contains(&other) {
            continue;
        }
        seen.push(other);
        let Some(o) = game.player(other) else {
            continue;
        };
        if o.is_immune(game.tick) {
            continue;
        }
        // Elinde yakın bir stratejik nokta olan komşu daha cazip hedeftir.
        let lure = if game.nearest_site_for(id, Some(other), 60).is_some() {
            0.8
        } else {
            1.0
        };
        let strength = o.troops / troops.max(1.0) * lure;
        if best.is_none_or(|(_, s)| strength < s) {
            best = Some((other, strength));
        }
    }

    let roll = game.rng.below(100);
    let ratio = if kind == PlayerKind::Bot { 0.15 } else { 0.25 };
    // Sahipsiz bir maden, kale ya da kasaba yakınsa yayılma ona yönelir.
    let neutral_focus = if kind == PlayerKind::Nation {
        game.nearest_site_for(id, None, 80)
    } else {
        None
    };
    let neutral_first = game.attack_toward(id, None, ratio, neutral_focus).is_ok();
    if neutral_first && roll < 70 {
        return;
    }
    if let Some((target, strength)) = best {
        let eager = if kind == PlayerKind::Nation { 0.9 } else { 0.5 };
        if strength < eager || roll < 8 {
            let focus = game.nearest_site_for(id, Some(target), 60);
            let _ = game.attack_toward(id, Some(target), ratio + 0.1, focus);
            return;
        }
    }

    // Deniz aşırı çıkarma: kara komşusu kalmadıysa ya da fırsatçı amfibi akın.
    if kind == PlayerKind::Nation
        && troops >= cap * 0.38
        && game.transport_count(id) < 2
        && game.shore_tiles_of(id).next().is_some()
        && ((!neutral_first && best.is_none()) || roll < 14)
    {
        try_naval_landing(game, id, troops, ratio);
    }
}

fn try_naval_landing(game: &mut Game, id: PlayerId, troops: f64, ratio: f64) {
    let my_spawn_comp = game
        .player(id)
        .and_then(|p| p.spawn_tile)
        .and_then(|t| game.map.sea_nav().land_component(t));
    let candidates = game.sample_sea_targets(id, 48);
    if candidates.is_empty() {
        return;
    }

    // Önce başka adadaki tarafsız kıyılar, sonra herhangi bir tarafsız kıyı, sonra zayıf düşman.
    let mut picked: Option<u32> = None;
    for &(owner, tile) in &candidates {
        if owner.is_none() {
            let other_island = game.map.sea_nav().land_component(tile) != my_spawn_comp;
            if other_island {
                picked = Some(tile);
                break;
            }
            if picked.is_none() {
                picked = Some(tile);
            }
        }
    }
    if picked.is_none() {
        let mut best_enemy: Option<(f64, u32)> = None;
        for &(owner, tile) in &candidates {
            if let Some(o) = owner
                && let Some(op) = game.player(o)
            {
                let strength = op.troops / troops.max(1.0);
                if strength < 0.85 && best_enemy.is_none_or(|(s, _)| strength < s) {
                    best_enemy = Some((strength, tile));
                }
            }
        }
        picked = best_enemy.map(|(_, t)| t);
    }

    if let Some(dest) = picked {
        let _ = game.launch_transport(id, dest, ratio);
    }
}

fn build(game: &mut Game, id: PlayerId, gold: f64, cities: u32, posts: u32, ports: u32) {
    let city_cost = Buildable::City.gold_cost(cities);
    let post_cost = Buildable::DefensePost.gold_cost(posts);
    let port_cost = Buildable::Port.gold_cost(ports);

    // Kıyıya sahip uluslar ilk şehirden sonra liman ve savaş gemisine yatırım yapar.
    let has_shore = game.shore_tiles_of(id).next().is_some();
    let active_ports = game.port_count(id);
    let active_warships = game.warship_count(id);
    let warship_cost = game.warship_cost(id);

    if active_ports > 0
        && active_warships < active_ports.min(3).min(game.rules.max_warships)
        && gold >= warship_cost
        && let Some(patrol) = pick_warship_patrol(game, id)
    {
        let _ = game.build_warship(id, patrol);
        return;
    }

    if has_shore
        && cities >= 1
        && ports < cities.min(3).min(game.rules.max_ports)
        && gold >= port_cost
        && let Some(t) = game.auto_build_tile(id, Buildable::Port)
    {
        let _ = game.build_at(id, Buildable::Port, t);
        return;
    }

    if cities < game.rules.max_cities && gold >= city_cost {
        if let Some(t) = game.auto_build_tile(id, Buildable::City) {
            let _ = game.build_at(id, Buildable::City, t);
        }
        return;
    }

    let threatened = game.attacks().iter().any(|a| a.target == Some(id));
    if threatened
        && posts < game.rules.max_defense_posts
        && gold >= post_cost + city_cost * 0.5
        && let Some(t) = game.auto_build_tile(id, Buildable::DefensePost)
    {
        let _ = game.build_at(id, Buildable::DefensePost, t);
    }
}

fn pick_warship_patrol(game: &mut Game, id: PlayerId) -> Option<u32> {
    let port_waters: Vec<(u32, u32)> = {
        let nav = game.map.sea_nav();
        game.units()
            .iter()
            .filter(|u| u.owner == id && u.kind == UnitKind::Port && !u.is_under_construction())
            .filter_map(|u| {
                let w = nav.adjacent_water(&game.map, u.tile)?;
                let c = nav.water_component(w)?;
                Some((w, c))
            })
            .collect()
    };
    if port_waters.is_empty() {
        return None;
    }

    // Aynı denizde düşman gemisi varsa onun bölgesini devriye merkezi yap.
    for s in game.ships() {
        if s.owner == id {
            continue;
        }
        let t = s.current_tile(&game.map);
        let comp = game.map.sea_nav().water_component(t);
        if port_waters.iter().any(|&(_, c)| Some(c) == comp) {
            return Some(t);
        }
    }

    let &(base_w, comp) = &port_waters[game.rng.below(port_waters.len() as u32) as usize];
    let bx = game.map.x(base_w) as i32;
    let by = game.map.y(base_w) as i32;
    let w = game.map.width() as i32;
    let h = game.map.height() as i32;
    for _ in 0..24 {
        let dx = game.rng.below(49) as i32 - 24;
        let dy = game.rng.below(49) as i32 - 24;
        if dx * dx + dy * dy < 64 {
            continue;
        }
        let x = bx + dx;
        let y = by + dy;
        if x < 0 || y < 0 || x >= w || y >= h {
            continue;
        }
        let t = game.map.idx(x as u32, y as u32);
        let nav = game.map.sea_nav();
        if nav.water_component(t) == Some(comp) && nav.dist_to_land(t) >= 3 {
            return Some(t);
        }
    }
    Some(base_w)
}
