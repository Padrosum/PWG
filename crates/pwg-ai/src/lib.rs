//! Yapay zekâ. `think` her tick dışarıdan çağrılır; çekirdek AI'yı tanımaz.
//! Tüm rastgelelik oyunun PRNG'sinden gelir, böylece kayıtlar deterministiktir.

use pwg_core::{Buildable, Difficulty, Game, GamePhase, PlayerId, PlayerKind, UnitKind};

mod diplomacy;
mod nuclear;

/// Zorluğun ulus davranışına etkisi. Asker ve büyüme çarpanları çekirdekte
/// (`Difficulty`); burada yalnız karar verme biçimi değişir.
#[derive(Clone, Copy, Debug)]
pub struct Profile {
    /// Kaç tickte bir düşünür.
    pub period: u64,
    /// Saldırmadan önce elde tutulan ordu oranı (barışta, saldırı altında).
    pub reserve: f64,
    pub reserve_attacked: f64,
    /// Düşman/kendi asker oranı bunun altındaysa saldırır.
    pub eager: f64,
    /// Gönderilen ordu oranı (tarafsız toprak; düşmana +0,1).
    pub ratio: f64,
    /// Stratejik noktalara yönelir.
    pub seeks_sites: bool,
    /// Fırsatçı deniz çıkarması şansı (yüzde).
    pub naval_roll: u32,
    /// Saldırı altındayken savunma noktası kurar.
    pub builds_posts: bool,
    /// İnsan oyuncunun gücüne çarpan: <1 onu daha cazip hedef yapar.
    pub human_bias: f64,
    /// Müttefikin ordusu kendi ordusunun bu oranının altına düşerse ihanete
    /// açıktır. 0: asla ihanet etmez.
    pub treachery: f64,
    /// Nükleer silah: 0 hiç, 1 atom, 2 + hidrojen, 3 + MIRV.
    pub nukes: u8,
}

impl Profile {
    pub fn for_difficulty(d: Difficulty) -> Self {
        match d {
            Difficulty::Easy => Self {
                period: 8,
                reserve: 0.45,
                reserve_attacked: 0.6,
                eager: 0.6,
                ratio: 0.2,
                seeks_sites: false,
                naval_roll: 5,
                builds_posts: false,
                human_bias: 1.25,
                treachery: 0.0,
                nukes: 0,
            },
            Difficulty::Normal => Self {
                period: 4,
                reserve: 0.30,
                reserve_attacked: 0.45,
                eager: 0.9,
                ratio: 0.25,
                seeks_sites: true,
                naval_roll: 14,
                builds_posts: true,
                human_bias: 1.0,
                treachery: 0.2,
                nukes: 1,
            },
            Difficulty::Hard => Self {
                period: 3,
                reserve: 0.26,
                reserve_attacked: 0.40,
                eager: 1.05,
                ratio: 0.28,
                seeks_sites: true,
                naval_roll: 18,
                builds_posts: true,
                human_bias: 0.9,
                treachery: 0.3,
                nukes: 2,
            },
            Difficulty::Brutal => Self {
                period: 2,
                reserve: 0.22,
                reserve_attacked: 0.35,
                eager: 1.25,
                ratio: 0.32,
                seeks_sites: true,
                naval_roll: 22,
                builds_posts: true,
                human_bias: 0.75,
                treachery: 0.45,
                nukes: 3,
            },
        }
    }

    /// Kabileler zorluktan etkilenmez.
    fn tribe() -> Self {
        Self {
            period: 8,
            reserve: 0.30,
            reserve_attacked: 0.45,
            eager: 0.5,
            ratio: 0.15,
            seeks_sites: false,
            naval_roll: 0,
            builds_posts: false,
            human_bias: 1.0,
            treachery: 0.0,
            nukes: 0,
        }
    }
}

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
    let nation = Profile::for_difficulty(game.rules.difficulty);
    for (id, kind) in ids {
        // Her oyuncu kendi ritminde düşünür; ulusların ritmi zorluğa bağlı.
        let prof = if kind == PlayerKind::Bot {
            Profile::tribe()
        } else {
            nation
        };
        if (game.tick + id as u64).is_multiple_of(prof.period) {
            think_player(game, id, kind, &prof);
        }
        // Diplomasi daha seyrek: 3 sn'de bir; kabileler katılmaz.
        if kind == PlayerKind::Nation && (game.tick + id as u64 * 3).is_multiple_of(30) {
            diplomacy::think(game, id, &prof);
        }
        // Stratejik silahlar 5 sn'de bir.
        if kind == PlayerKind::Nation && (game.tick + id as u64 * 7).is_multiple_of(50) {
            nuclear::think(game, id, &prof);
        }
    }
}

/// Tek bir oyuncuyu türünden bağımsız, verilen profille düşündürür. Denge
/// ölçümünde insan oyuncunun yerine "referans oyuncu" koymak için: oyuncu
/// insan kalır (çekirdekteki insan çarpanları değişmez), kararları ulus gibi
/// verir. `think` ile aynı ritmi kullanır.
pub fn think_for(game: &mut Game, id: PlayerId, prof: &Profile) {
    if game.phase != GamePhase::Playing || !game.player(id).is_some_and(|p| p.alive && p.spawned) {
        return;
    }
    if (game.tick + id as u64).is_multiple_of(prof.period) {
        think_player(game, id, PlayerKind::Nation, prof);
    }
    if (game.tick + id as u64 * 3).is_multiple_of(30) {
        diplomacy::think(game, id, prof);
    }
    if (game.tick + id as u64 * 7).is_multiple_of(50) {
        nuclear::think(game, id, prof);
    }
}

fn think_player(game: &mut Game, id: PlayerId, kind: PlayerKind, prof: &Profile) {
    let Some(p) = game.player(id) else { return };
    let troops = p.troops;
    let gold = p.gold;
    let built_cities = p.built_cities;
    let built_posts = p.built_defense_posts;
    let built_ports = p.built_ports;
    let cap = game.max_troops(id);

    if kind == PlayerKind::Nation {
        build(game, id, gold, built_cities, built_posts, built_ports, prof);
    }

    let under_attack = game.attacks().iter().any(|a| a.target == Some(id));
    let reserve = if under_attack {
        prof.reserve_attacked
    } else {
        prof.reserve
    };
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
        if o.is_immune(game.tick) || game.allied(id, other) {
            continue;
        }
        // Elinde yakın bir stratejik nokta olan komşu daha cazip hedeftir.
        let lure = if game.nearest_site_for(id, Some(other), 60).is_some() {
            0.8
        } else {
            1.0
        };
        let bias = if other == game.human {
            prof.human_bias
        } else {
            1.0
        };
        // Sevilen komşu az, nefret edilen çok cazip; hain herkesin hedefi.
        let opinion = game.diplomacy().opinion(id, other) as f64;
        let mood = if opinion >= 0.0 {
            1.0 + opinion / 100.0
        } else {
            1.0 + opinion / 200.0
        };
        let traitor = if game.is_traitor(other) { 0.7 } else { 1.0 };
        let strength = o.troops / troops.max(1.0) * lure * bias * mood * traitor;
        if best.is_none_or(|(_, s)| strength < s) {
            best = Some((other, strength));
        }
    }

    let roll = game.rng.below(100);
    let ratio = prof.ratio;
    // Sahipsiz bir maden, kale ya da kasaba yakınsa yayılma ona yönelir.
    let neutral_focus = if prof.seeks_sites {
        game.nearest_site_for(id, None, 80)
    } else {
        None
    };
    let neutral_first = game.attack_toward(id, None, ratio, neutral_focus).is_ok();
    if neutral_first && roll < 70 {
        return;
    }
    if let Some((target, strength)) = best
        && (strength < prof.eager || roll < 8)
    {
        let focus = if prof.seeks_sites {
            game.nearest_site_for(id, Some(target), 60)
        } else {
            None
        };
        let _ = game.attack_toward(id, Some(target), ratio + 0.1, focus);
        return;
    }

    // Deniz aşırı çıkarma: kara komşusu kalmadıysa ya da fırsatçı amfibi akın.
    if kind == PlayerKind::Nation
        && troops >= cap * 0.38
        && game.transport_count(id) < 2
        && game.shore_tiles_of(id).next().is_some()
        && ((!neutral_first && best.is_none()) || roll < prof.naval_roll)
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
    let candidates: Vec<_> = candidates
        .into_iter()
        .filter(|&(owner, _)| owner.is_none_or(|o| !game.allied(id, o)))
        .collect();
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

fn build(
    game: &mut Game,
    id: PlayerId,
    gold: f64,
    cities: u32,
    posts: u32,
    ports: u32,
    prof: &Profile,
) {
    // Nükleer birikimi bozmayan harcama: yalnız birikim üstündeki altın.
    let gold = gold - nuclear::saving_for(game, id, prof);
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
        && prof.builds_posts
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
