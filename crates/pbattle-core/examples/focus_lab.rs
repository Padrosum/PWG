//! Geliştirme aracı: hedefli saldırının şeklini ve maliyetini ölçer.
//! `cargo run --release -p pbattle-core --example focus_lab -- <çıktı-klasörü>`
//! Her senaryo için PPM kareleri ve tick başına ölçüm satırları yazar.

use pbattle_core::{Game, GamePhase, Rules};
use pbattle_map::{LAND_BIT, Map};
use std::io::Write;

struct Metrics {
    tiles: u32,
    attack_troops: f64,
    spent: f64,
    holes: u32,
    front: u32,
    dist: f64,
    width_at_mid: u32,
}

fn metrics(g: &Game, me: u16, focus: u32, sent: f64) -> Metrics {
    let m = &g.map;
    let mut holes = 0;
    let mut front = 0;
    let mut buf = [0u32; 4];
    let fx = m.x(focus) as f64;
    let fy = m.y(focus) as f64;
    let mut dist = f64::MAX;
    for t in 0..m.len() as u32 {
        if !g.is_conquerable(t) {
            continue;
        }
        let n = m.neighbors4(t, &mut buf);
        let mine_n = buf[..n]
            .iter()
            .filter(|&&b| g.owner_at(b) == Some(me))
            .count();
        if g.owner_at(t) == Some(me) {
            let d = ((m.x(t) as f64 - fx).powi(2) + (m.y(t) as f64 - fy).powi(2)).sqrt();
            dist = dist.min(d);
        } else {
            if mine_n == n {
                holes += 1;
            }
            if mine_n > 0 {
                front += 1;
            }
        }
    }
    // Orta sütunda (x = genişlik/2) sahip olunan kare sayısı: kamanın eni.
    let cx = m.width() / 2;
    let width_at_mid = (0..m.height())
        .filter(|&y| g.owner_at(m.idx(cx, y)) == Some(me))
        .count() as u32;
    let at = g
        .attacks()
        .iter()
        .filter(|a| a.attacker == me)
        .map(|a| a.troops)
        .sum::<f64>();
    Metrics {
        tiles: g.player(me).unwrap().tiles,
        attack_troops: at,
        spent: sent - at,
        holes,
        front,
        dist,
        width_at_mid,
    }
}

fn ppm(g: &Game, me: u16, focus: Option<u32>, path: &std::path::Path) {
    let m = &g.map;
    let (w, h) = (m.width(), m.height());
    let s = 4u32;
    let mut px = format!("P6 {} {} 255\n", w * s, h * s).into_bytes();
    for y in 0..h * s {
        for x in 0..w * s {
            let t = m.idx(x / s, y / s);
            let mag = m.magnitude(t) as u32;
            let mut c = match g.owner_at(t) {
                Some(o) if o == me => [220, 80, 60],
                Some(_) => [70, 120, 200],
                None if m.is_impassable(t) => [230, 230, 225],
                None => [
                    (150 + mag * 3).min(255) as u8,
                    (160 + mag * 2).min(255) as u8,
                    120,
                ],
            };
            if focus == Some(t) {
                c = [20, 20, 20];
            }
            px.extend_from_slice(&c);
        }
    }
    std::fs::write(path, px).unwrap();
}

fn flat(w: u32, h: u32, mag: impl Fn(u32, u32) -> u8) -> Game {
    let mut data = vec![0u8; (w * h) as usize];
    for y in 0..h {
        for x in 0..w {
            data[(y * w + x) as usize] = LAND_BIT | mag(x, y);
        }
    }
    let map = Map::from_terrain(w, h, data).unwrap();
    let mut g = Game::new(map, "O".into(), 1, 0, Rules::default(), 7);
    g.phase = GamePhase::Playing;
    g
}

fn scenario(
    out: &std::path::Path,
    name: &str,
    mut g: Game,
    focus_on: bool,
    target: Option<u16>,
    focus: u32,
    ticks: u32,
) {
    let send = 200_000.0;
    g.player_mut(0).unwrap().troops = send / 0.5;
    if let Some(t) = target {
        g.player_mut(t).unwrap().immunity_until = 0;
    }
    g.attack_toward(0, target, 0.5, focus_on.then_some(focus))
        .unwrap();
    let mut log = std::fs::File::create(out.join(format!("{name}.tsv"))).unwrap();
    writeln!(
        log,
        "tick\ttiles\tattack_troops\tspent\tholes\tfront\tdist_to_focus\twidth_mid\tfocus_alive"
    )
    .unwrap();
    let mut reached = None;
    for t in 0..=ticks {
        if t % 10 == 0 {
            let m = metrics(&g, 0, focus, send);
            let alive = g
                .attacks()
                .iter()
                .any(|a| a.attacker == 0 && a.focus.is_some());
            writeln!(
                log,
                "{t}\t{}\t{:.0}\t{:.0}\t{}\t{}\t{:.1}\t{}\t{}",
                m.tiles, m.attack_troops, m.spent, m.holes, m.front, m.dist, m.width_at_mid, alive
            )
            .unwrap();
        }
        if t % 40 == 0 {
            ppm(&g, 0, Some(focus), &out.join(format!("{name}-{t:04}.ppm")));
        }
        if reached.is_none() && g.owner_at(focus) == Some(0) {
            reached = Some(t);
        }
        g.tick();
    }
    let m = metrics(&g, 0, focus, send);
    println!(
        "{name:<26} varış={:<6} kare={:<6} harcanan={:<8.0} delik={:<4} cephe={:<4} orta_en={}",
        reached.map_or("-".into(), |r| r.to_string()),
        m.tiles,
        m.spent,
        m.holes,
        m.front,
        m.width_at_mid
    );
}

fn main() {
    let out = std::path::PathBuf::from(std::env::args().nth(1).unwrap_or_else(|| "focus".into()));
    std::fs::create_dir_all(&out).unwrap();
    if std::env::args().nth(2).as_deref() == Some("real") {
        real(&out);
        return;
    }
    let (w, h) = (200u32, 120u32);

    // A: tarafsız düz ova, odak sağ üstte.
    for f in [false, true] {
        let mut g = flat(w, h, |_, _| 2);
        for y in 0..h {
            for x in 0..3 {
                let t = g.map.idx(x, y);
                g.conquer(t, 0);
            }
        }
        let focus = g.map.idx(180, 20);
        scenario(
            &out,
            if f {
                "A-tarafsiz-odak"
            } else {
                "A-tarafsiz-duz"
            },
            g,
            f,
            None,
            focus,
            320,
        );
    }

    // B: düşman ülkeye (sağ yarı, aynı asker yoğunluğu) odaklı saldırı.
    for f in [false, true] {
        let mut g = flat(w, h, |_, _| 2);
        for y in 0..h {
            for x in 0..w {
                let t = g.map.idx(x, y);
                g.conquer(t, if x < 60 { 0 } else { 1 });
            }
        }
        g.player_mut(1).unwrap().troops = 150_000.0;
        let focus = g.map.idx(170, 25);
        scenario(
            &out,
            if f { "B-dusman-odak" } else { "B-dusman-duz" },
            g,
            f,
            Some(1),
            focus,
            400,
        );
    }

    // C: tarafsız, arada dağ sırası ve tek geçit; odak geçidin ardında.
    for f in [false, true] {
        let mut g = flat(w, h, |x, y| {
            if (95..105).contains(&x) {
                if (55..65).contains(&y) {
                    12
                } else if (97..103).contains(&x) {
                    31
                } else {
                    24
                }
            } else {
                2
            }
        });
        for y in 0..h {
            for x in 0..3 {
                let t = g.map.idx(x, y);
                g.conquer(t, 0);
            }
        }
        let focus = g.map.idx(170, 60);
        scenario(
            &out,
            if f { "C-gecit-odak" } else { "C-gecit-duz" },
            g,
            f,
            None,
            focus,
            400,
        );
    }
}

/// Gerçek harita: oyuncunun komşusuna, komşunun gerisindeki bir noktaya
/// odaklı ve odaksız saldırı. `real` alt komutuyla çalışır.
#[allow(dead_code)]
pub fn real(out: &std::path::Path) {
    use pbattle_core::SiteKind;
    let map = Map::generate(2026, 512, 320, 0.5).unwrap();
    for f in [false, true] {
        let mut g = Game::new(map.clone(), "O".into(), 1, 0, Rules::default(), 5);
        // İnsan batıda, ulus doğuda geniş toprak.
        let w = g.map.width();
        let land: Vec<u32> = (0..g.map.len() as u32)
            .filter(|&t| g.is_conquerable(t))
            .collect();
        for &t in &land {
            let x = g.map.x(t);
            if x < w * 2 / 5 {
                g.conquer(t, 0);
            } else if x < w * 3 / 4 {
                g.conquer(t, 1);
            }
        }
        g.phase = GamePhase::Playing;
        g.player_mut(1).unwrap().troops = 200_000.0;
        let fort = g
            .sites()
            .iter()
            .filter(|s| g.owner_at(s.tile) == Some(1))
            .max_by_key(|s| (s.kind == SiteKind::Fort, g.map.x(s.tile)))
            .map(|s| s.tile)
            .unwrap();
        let name = if f { "R-gercek-odak" } else { "R-gercek-duz" };
        scenario(out, name, g, f, Some(1), fort, 300);
    }
}
