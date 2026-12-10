//! Ses efektleri: hepsi kodda sentezlenir, dosya yoktur.
//!
//! Her efekt bir kez, oyun açılırken ayrı iş parçacığında tek kanallı
//! tampona çizilir (`render_all`). Çalıcı (`Sfx`) tamponu konum ve düzeye göre
//! stereo yapıp karıştırıcıya ekler. Ton dili müziğe uyar: ahşap vurmalı,
//! pirinç, timpani; çınlamalar kısa tutulur ki müziğin üstüne binmesin.

use std::f32::consts::TAU;

use crate::compose::SAMPLE_RATE;

/// Oyundaki ses efektleri.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Cue {
    /// Doğma: yükselen iki nota.
    Spawn,
    /// Saldırı emri: kısa trampet ve pirinç vuruşu.
    Order,
    /// Yapı kuruldu: iki metal vuruş.
    Build,
    /// Eylem reddedildi: kısa, boğuk iki vuruş.
    Deny,
    /// Gemi suya indi.
    Launch,
    /// Füze kalktı: yükselen hışırtı ve gürleme.
    Missile,
    /// SAM önledi: keskin çatırtı.
    Intercept,
    /// Atom bombası patlaması.
    Blast,
    /// Hidrojen ya da MIRV: daha derin ve uzun.
    BigBlast,
    /// Stratejik nokta bizim oldu.
    SiteWon,
    /// Stratejik nokta elden çıktı.
    SiteLost,
    /// İttifak teklifi geldi.
    Request,
    /// İttifak kuruldu.
    Alliance,
    /// İhanet.
    Betrayal,
    /// Altın ya da asker bağışı, ticaret.
    Coins,
    /// Gemi battı.
    Sunk,
    /// Bir ulus haritadan silindi.
    Eliminated,
    /// Zafer.
    Victory,
    /// Yenilgi.
    Defeat,
}

impl Cue {
    pub const ALL: [Cue; 19] = [
        Cue::Spawn,
        Cue::Order,
        Cue::Build,
        Cue::Deny,
        Cue::Launch,
        Cue::Missile,
        Cue::Intercept,
        Cue::Blast,
        Cue::BigBlast,
        Cue::SiteWon,
        Cue::SiteLost,
        Cue::Request,
        Cue::Alliance,
        Cue::Betrayal,
        Cue::Coins,
        Cue::Sunk,
        Cue::Eliminated,
        Cue::Victory,
        Cue::Defeat,
    ];

    pub fn index(self) -> usize {
        Self::ALL.iter().position(|&c| c == self).unwrap_or(0)
    }

    /// Aynı efektin iki çalınışı arasındaki en kısa süre (sn); art arda gelen
    /// olaylar (ör. MIRV başlıkları) sesi doldurmasın.
    pub fn min_gap(self) -> f32 {
        match self {
            Cue::Blast | Cue::BigBlast => 0.25,
            Cue::Intercept | Cue::Coins | Cue::Sunk => 0.15,
            Cue::Order | Cue::Build | Cue::Deny => 0.06,
            _ => 0.4,
        }
    }
}

fn hz(midi: f32) -> f32 {
    440.0 * 2f32.powf((midi - 69.0) / 12.0)
}

fn at(secs: f32) -> usize {
    (secs * SAMPLE_RATE as f32).round() as usize
}

fn lp_coef(cutoff: f32) -> f32 {
    1.0 - (-TAU * cutoff.max(1.0) / SAMPLE_RATE as f32).exp()
}

struct Noise(u32);

impl Noise {
    fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0 as f32 / u32::MAX as f32 * 2.0 - 1.0
    }
}

/// Tek kanallı çizim tamponu.
struct Buf(Vec<f32>);

impl Buf {
    fn new(secs: f32) -> Self {
        Self(vec![0.0; at(secs)])
    }

    fn add(&mut self, i: usize, v: f32) {
        if let Some(s) = self.0.get_mut(i) {
            *s += v;
        }
    }

    /// Tepe değeri `peak`'e çeker; sessiz kuyruğu kırpar.
    fn finish(mut self, peak: f32) -> Vec<f32> {
        let max = self.0.iter().fold(0f32, |m, &v| m.max(v.abs()));
        if max > 0.0 {
            let k = peak / max;
            self.0.iter_mut().for_each(|v| *v *= k);
        }
        while self.0.last().is_some_and(|v| v.abs() < 1e-4) {
            self.0.pop();
        }
        // Tık olmasın diye son 5 ms sönümlenir.
        let n = self.0.len();
        let fade = at(0.005).min(n);
        for k in 0..fade {
            self.0[n - fade + k] *= 1.0 - k as f32 / fade as f32;
        }
        self.0
    }
}

/// Perdesi düşen sinüs gövdesi (timpani, gümbürtü).
fn thump(b: &mut Buf, start: f32, f0: f32, f1: f32, dur: f32, gain: f32) {
    let sr = SAMPLE_RATE as f32;
    let s0 = at(start);
    let mut ph = 0.0f32;
    for k in 0..at(dur) {
        let t = k as f32 / sr;
        let f = f1 + (f0 - f1) * (-t * 9.0).exp();
        ph = (ph + f / sr).fract();
        let env = (t / 0.003).min(1.0) * (-t * 4.5 / dur).exp();
        b.add(s0 + k, (TAU * ph).sin() * env * gain);
    }
}

/// Süzülmüş gürültü patlaması; `cut` başlangıç ve bitiş kesim frekansı.
fn burst(b: &mut Buf, start: f32, dur: f32, cut: (f32, f32), decay: f32, gain: f32, n: &mut Noise) {
    let sr = SAMPLE_RATE as f32;
    let s0 = at(start);
    let (mut y1, mut y2) = (0.0f32, 0.0f32);
    for k in 0..at(dur) {
        let t = k as f32 / sr;
        let c = cut.0 * (cut.1 / cut.0).powf((t / dur).min(1.0));
        let a = lp_coef(c);
        y1 += a * (n.next() - y1);
        y2 += a * (y1 - y2);
        let env = (t / 0.002).min(1.0) * (-t * decay).exp();
        b.add(s0 + k, y2 * env * gain);
    }
}

/// Pirinç: süzgeci zarfla açılan testere, hafif titreşim.
fn brass(b: &mut Buf, start: f32, dur: f32, midi: f32, gain: f32) {
    let sr = SAMPLE_RATE as f32;
    let f = hz(midi);
    let s0 = at(start);
    let release = 0.12;
    let mut ph = [0.0f32, 0.37];
    let mut y = 0.0f32;
    for k in 0..at(dur + release) {
        let t = k as f32 / sr;
        let env = if t < 0.03 {
            t / 0.03
        } else if t < dur {
            0.8 + 0.2 * (-(t - 0.03) * 6.0).exp()
        } else {
            0.8 * (1.0 - (t - dur) / release)
        };
        let vib = 1.0 + 0.004 * (TAU * 5.5 * t).sin() * (t / 0.2).min(1.0);
        let mut x = 0.0;
        for (v, p) in ph.iter_mut().enumerate() {
            let det = if v == 0 { 1.0 } else { 1.003 };
            *p = (*p + f * det * vib / sr).fract();
            x += 2.0 * *p - 1.0;
        }
        y += lp_coef(500.0 + 2600.0 * env) * (x * 0.5 - y);
        b.add(s0 + k, y * env * gain);
    }
}

/// Çan: akortsuz kısmilerle sönen sinüsler.
fn bell(b: &mut Buf, start: f32, midi: f32, dur: f32, gain: f32) {
    let sr = SAMPLE_RATE as f32;
    let f = hz(midi);
    let s0 = at(start);
    let partials = [
        (1.0, 1.0, 1.0),
        (2.76, 0.45, 1.8),
        (5.4, 0.22, 3.0),
        (0.5, 0.25, 0.7),
    ];
    for k in 0..at(dur) {
        let t = k as f32 / sr;
        let mut x = 0.0;
        for &(m, a, d) in &partials {
            x += (TAU * f * m * t).sin() * a * (-t * d * 4.0 / dur).exp();
        }
        let atk = (t / 0.002).min(1.0);
        b.add(s0 + k, x * atk * gain);
    }
}

/// Metal vuruş: yüksek, akortsuz kısmiler ve kısa gürültü.
fn clank(b: &mut Buf, start: f32, f: f32, gain: f32, n: &mut Noise) {
    let sr = SAMPLE_RATE as f32;
    let s0 = at(start);
    for k in 0..at(0.35) {
        let t = k as f32 / sr;
        let x = (TAU * f * t).sin() * 0.6
            + (TAU * f * 2.41 * t).sin() * 0.35
            + (TAU * f * 3.93 * t).sin() * 0.25;
        let env = (-t * 16.0).exp();
        b.add(
            s0 + k,
            (x + n.next() * 0.5 * (-t * 60.0).exp()) * env * gain,
        );
    }
}

fn render(cue: Cue) -> Vec<f32> {
    let mut n = Noise(0x9e37_79b9 ^ (cue.index() as u32 + 1).wrapping_mul(0x85eb_ca6b));
    match cue {
        Cue::Spawn => {
            let mut b = Buf::new(1.2);
            thump(&mut b, 0.0, hz(43.0) * 1.6, hz(43.0), 0.9, 0.6);
            brass(&mut b, 0.02, 0.18, 62.0, 0.5);
            brass(&mut b, 0.2, 0.45, 69.0, 0.55);
            b.finish(0.8)
        }
        Cue::Order => {
            let mut b = Buf::new(0.5);
            burst(&mut b, 0.0, 0.18, (6000.0, 2500.0), 28.0, 0.9, &mut n);
            burst(&mut b, 0.07, 0.16, (5000.0, 2000.0), 30.0, 0.6, &mut n);
            brass(&mut b, 0.02, 0.12, 57.0, 0.45);
            b.finish(0.6)
        }
        Cue::Build => {
            let mut b = Buf::new(0.7);
            clank(&mut b, 0.0, 820.0, 0.7, &mut n);
            clank(&mut b, 0.16, 760.0, 0.55, &mut n);
            thump(&mut b, 0.0, 180.0, 110.0, 0.25, 0.4);
            b.finish(0.55)
        }
        Cue::Deny => {
            let mut b = Buf::new(0.35);
            thump(&mut b, 0.0, 160.0, 120.0, 0.12, 0.7);
            thump(&mut b, 0.11, 140.0, 100.0, 0.14, 0.7);
            b.finish(0.45)
        }
        Cue::Launch => {
            let mut b = Buf::new(1.0);
            burst(&mut b, 0.0, 0.9, (300.0, 1400.0), 3.5, 0.8, &mut n);
            thump(&mut b, 0.0, 90.0, 55.0, 0.6, 0.6);
            b.finish(0.5)
        }
        Cue::Missile => {
            let mut b = Buf::new(2.2);
            burst(&mut b, 0.0, 2.1, (400.0, 5000.0), 1.4, 1.0, &mut n);
            thump(&mut b, 0.0, 70.0, 38.0, 1.6, 0.9);
            b.finish(0.7)
        }
        Cue::Intercept => {
            let mut b = Buf::new(0.9);
            burst(&mut b, 0.0, 0.06, (9000.0, 6000.0), 40.0, 1.0, &mut n);
            burst(&mut b, 0.04, 0.8, (2500.0, 300.0), 6.0, 0.7, &mut n);
            thump(&mut b, 0.03, 140.0, 70.0, 0.5, 0.5);
            b.finish(0.7)
        }
        Cue::Blast | Cue::BigBlast => {
            let big = cue == Cue::BigBlast;
            let len = if big { 4.2 } else { 2.8 };
            let mut b = Buf::new(len);
            burst(&mut b, 0.0, 0.12, (8000.0, 3000.0), 20.0, 0.9, &mut n);
            burst(
                &mut b,
                0.0,
                len,
                (1800.0, 90.0),
                if big { 1.1 } else { 1.6 },
                1.0,
                &mut n,
            );
            thump(
                &mut b,
                0.0,
                if big { 70.0 } else { 90.0 },
                if big { 28.0 } else { 36.0 },
                len * 0.8,
                1.2,
            );
            // Uzak yankı: gecikmiş, süzülmüş ikinci gümbürtü.
            burst(
                &mut b,
                if big { 0.55 } else { 0.4 },
                len * 0.6,
                (600.0, 80.0),
                2.0,
                0.45,
                &mut n,
            );
            b.finish(if big { 0.95 } else { 0.85 })
        }
        Cue::SiteWon => {
            let mut b = Buf::new(1.1);
            bell(&mut b, 0.0, 76.0, 0.9, 0.5);
            bell(&mut b, 0.11, 83.0, 0.9, 0.45);
            b.finish(0.45)
        }
        Cue::SiteLost => {
            let mut b = Buf::new(1.1);
            bell(&mut b, 0.0, 79.0, 0.9, 0.45);
            bell(&mut b, 0.14, 73.0, 0.9, 0.5);
            thump(&mut b, 0.14, 110.0, 70.0, 0.4, 0.3);
            b.finish(0.45)
        }
        Cue::Request => {
            let mut b = Buf::new(1.2);
            bell(&mut b, 0.0, 81.0, 0.8, 0.5);
            bell(&mut b, 0.28, 81.0, 0.8, 0.4);
            b.finish(0.4)
        }
        Cue::Alliance => {
            let mut b = Buf::new(1.4);
            for (i, m) in [62.0, 66.0, 69.0, 74.0].iter().enumerate() {
                brass(&mut b, i as f32 * 0.09, 0.5 - i as f32 * 0.06, *m, 0.4);
            }
            b.finish(0.55)
        }
        Cue::Betrayal => {
            let mut b = Buf::new(1.4);
            brass(&mut b, 0.0, 0.6, 50.0, 0.5);
            brass(&mut b, 0.0, 0.6, 56.0, 0.45);
            brass(&mut b, 0.0, 0.6, 61.0, 0.35);
            thump(&mut b, 0.0, 110.0, 50.0, 1.0, 0.8);
            b.finish(0.6)
        }
        Cue::Coins => {
            let mut b = Buf::new(0.8);
            for (i, m) in [88.0, 91.0, 95.0].iter().enumerate() {
                bell(&mut b, i as f32 * 0.06, *m, 0.4, 0.35);
            }
            b.finish(0.35)
        }
        Cue::Sunk => {
            let mut b = Buf::new(1.4);
            thump(&mut b, 0.0, 120.0, 45.0, 0.8, 0.8);
            burst(&mut b, 0.02, 1.3, (1500.0, 200.0), 3.0, 0.7, &mut n);
            b.finish(0.55)
        }
        Cue::Eliminated => {
            let mut b = Buf::new(1.6);
            thump(&mut b, 0.0, hz(38.0) * 1.5, hz(38.0), 1.2, 0.9);
            thump(&mut b, 0.32, hz(38.0) * 1.5, hz(38.0), 1.2, 0.7);
            // Uzak davul: yapay zekâ ulusları sık elenir, öne çıkmasın.
            b.finish(0.35)
        }
        Cue::Victory => {
            let mut b = Buf::new(3.0);
            let notes = [
                (0.0, 0.2, 62.0),
                (0.22, 0.2, 66.0),
                (0.44, 0.2, 69.0),
                (0.66, 1.4, 74.0),
            ];
            for &(s, d, m) in &notes {
                brass(&mut b, s, d, m, 0.5);
                brass(&mut b, s, d, m - 12.0, 0.3);
            }
            thump(&mut b, 0.66, hz(38.0) * 1.5, hz(38.0), 1.5, 0.8);
            b.finish(0.8)
        }
        Cue::Defeat => {
            let mut b = Buf::new(3.0);
            let notes = [(0.0, 0.5, 69.0), (0.5, 0.5, 65.0), (1.0, 1.3, 62.0)];
            for &(s, d, m) in &notes {
                brass(&mut b, s, d, m - 12.0, 0.5);
            }
            thump(&mut b, 1.0, hz(38.0) * 1.4, hz(38.0), 1.6, 0.8);
            b.finish(0.7)
        }
    }
}

/// Bütün efektleri `Cue::ALL` sırasıyla çizer (tek kanal, `SAMPLE_RATE`).
pub fn render_all() -> Vec<Vec<f32>> {
    Cue::ALL.iter().map(|&c| render(c)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_cue_is_short_bounded_and_audible() {
        let all = render_all();
        assert_eq!(all.len(), Cue::ALL.len());
        for (cue, s) in Cue::ALL.iter().zip(&all) {
            let secs = s.len() as f32 / SAMPLE_RATE as f32;
            assert!(secs > 0.05 && secs < 4.5, "{cue:?}: {secs} sn");
            let peak = s.iter().fold(0f32, |m, v| m.max(v.abs()));
            assert!(peak > 0.3 && peak <= 1.0, "{cue:?}: tepe {peak}");
            assert!(s.iter().all(|v| v.is_finite()), "{cue:?}");
            // Başında ve sonunda tık yok.
            assert!(s[0].abs() < 0.2 && s[s.len() - 1].abs() < 0.01, "{cue:?}");
        }
    }

    #[test]
    fn index_matches_all() {
        for (i, c) in Cue::ALL.iter().enumerate() {
            assert_eq!(c.index(), i);
        }
    }
}
