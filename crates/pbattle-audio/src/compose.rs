//! "Cephe Hattı": Pbattle'ın arka plan müziği. Tümüyle kodda bestelenip
//! sentezlenir; örnek, kayıt ya da üçüncü taraf malzemesi yoktur ve projenin
//! kendi lisansını taşır.
//!
//! Re minör, 84 BPM, 4/4, 32 ölçü (~91 sn), dikişsiz döngü.
//!
//! - A bölümü (1-16. ölçü): alçak yaylı ostinatosu, korno pedi, timpani.
//!   9. ölçüden sonra fırça trampet tıkırtıları girer.
//! - B bölümü (17-32. ölçü): trampet marşı, iki vuruşlu timpani ve fifre
//!   melodisi. Son ölçüdeki La majör, başa dönüşteki Re minöre çözülür.
//!
//! Notaların taşan kuyrukları ve yankı döngünün başına sarılır; yankı
//! tampon üzerinde iki tur çalıştırılıp ikinci tur tutulur. Böylece döngü
//! noktasında tık ya da boşluk olmaz.

use std::f32::consts::TAU;

pub const SAMPLE_RATE: u32 = 32_000;
const BPM: f32 = 84.0;
const BEAT: f32 = 60.0 / BPM;
const BAR: f32 = BEAT * 4.0;
const BARS: usize = 32;

/// Döngünün saniye cinsinden uzunluğu.
pub fn loop_secs() -> f32 {
    BAR * BARS as f32
}

#[derive(Clone, Copy)]
struct Chord {
    /// Ostinatonun kök notası (MIDI, ikinci oktav civarı).
    root: f32,
    /// Korno pedinin üç sesi.
    horn: [f32; 3],
}

const DM: Chord = Chord {
    root: 38.0,
    horn: [57.0, 62.0, 65.0],
};
const BB: Chord = Chord {
    root: 34.0,
    horn: [58.0, 62.0, 65.0],
};
const GM: Chord = Chord {
    root: 43.0,
    horn: [58.0, 62.0, 67.0],
};
const A: Chord = Chord {
    root: 45.0,
    horn: [57.0, 61.0, 64.0],
};
const ASUS: Chord = Chord {
    root: 45.0,
    horn: [57.0, 62.0, 64.0],
};
const C: Chord = Chord {
    root: 36.0,
    horn: [55.0, 60.0, 64.0],
};
const F: Chord = Chord {
    root: 41.0,
    horn: [57.0, 60.0, 65.0],
};

/// Ölçü başına akor.
const SCORE: [Chord; BARS] = [
    // A
    DM, DM, BB, BB, GM, GM, A, A, //
    DM, DM, BB, BB, GM, C, A, A, //
    // B
    DM, F, C, GM, BB, F, GM, A, //
    DM, F, C, GM, BB, GM, ASUS, A,
];

/// Fifre melodisi: (ölçü içi vuruş, süre vuruş, MIDI). B bölümünün sekiz
/// ölçüsü; ikinci turda son iki ölçü değişir.
const TUNE: [&[(f32, f32, f32)]; 8] = [
    &[
        (0.0, 1.0, 74.0),
        (1.0, 0.5, 69.0),
        (1.5, 0.5, 74.0),
        (2.0, 2.0, 77.0),
    ],
    &[
        (0.0, 1.5, 76.0),
        (1.5, 0.5, 74.0),
        (2.0, 1.0, 72.0),
        (3.0, 1.0, 69.0),
    ],
    &[(0.0, 2.0, 67.0), (2.0, 1.0, 72.0), (3.0, 1.0, 76.0)],
    &[(0.0, 3.0, 74.0)],
    &[
        (0.0, 1.0, 77.0),
        (1.0, 0.5, 77.0),
        (1.5, 0.5, 79.0),
        (2.0, 1.0, 81.0),
        (3.0, 1.0, 77.0),
    ],
    &[(0.0, 2.0, 76.0), (2.0, 2.0, 72.0)],
    &[
        (0.0, 1.0, 74.0),
        (1.0, 1.0, 70.0),
        (2.0, 1.0, 67.0),
        (3.0, 1.0, 70.0),
    ],
    &[(0.0, 3.5, 69.0)],
];
const TUNE_END: [&[(f32, f32, f32)]; 2] = [
    &[(0.0, 1.0, 74.0), (1.0, 1.0, 70.0), (2.0, 2.0, 79.0)],
    &[(0.0, 2.0, 76.0), (2.0, 1.0, 73.0), (3.0, 1.0, 76.0)],
];

fn hz(midi: f32) -> f32 {
    440.0 * 2f32.powf((midi - 69.0) / 12.0)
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

fn lp_coef(cutoff: f32) -> f32 {
    1.0 - (-TAU * cutoff / SAMPLE_RATE as f32).exp()
}

/// Döngüye sarılan stereo tampon.
struct Track {
    l: Vec<f32>,
    r: Vec<f32>,
}

impl Track {
    fn new(len: usize) -> Self {
        Self {
            l: vec![0.0; len],
            r: vec![0.0; len],
        }
    }

    fn len(&self) -> usize {
        self.l.len()
    }

    /// `pan`: -1 sol, +1 sağ; eşit güçlü yasa.
    fn add(&mut self, i: usize, v: f32, pan: f32) {
        let n = self.len();
        let a = (pan.clamp(-1.0, 1.0) + 1.0) * 0.25 * std::f32::consts::PI;
        self.l[i % n] += v * a.cos();
        self.r[i % n] += v * a.sin();
    }
}

fn at(secs: f32) -> usize {
    (secs * SAMPLE_RATE as f32).round() as usize
}

/// Alçak yaylı: üç hafif akortsuz testere, notaya özel alçak geçiren.
fn strings(t: &mut Track, start: f32, dur: f32, midi: f32, gain: f32, pan: f32) {
    let sr = SAMPLE_RATE as f32;
    let f = hz(midi);
    let detune = [1.0, 2f32.powf(6.0 / 1200.0), 2f32.powf(-7.0 / 1200.0)];
    let mut ph = [0.0f32, 0.33, 0.71];
    let a = lp_coef(1500.0);
    let mut y = 0.0;
    let release = 0.16;
    let n = at(dur + release);
    let s0 = at(start);
    for k in 0..n {
        let tt = k as f32 / sr;
        let mut x = 0.0;
        for v in 0..3 {
            ph[v] = (ph[v] + f * detune[v] / sr).fract();
            x += 2.0 * ph[v] - 1.0;
        }
        y += a * (x / 3.0 - y);
        let env = if tt < 0.012 {
            tt / 0.012
        } else if tt < dur {
            0.55 + 0.45 * (-(tt - 0.012) * 9.0).exp()
        } else {
            let base = 0.55 + 0.45 * (-(dur - 0.012) * 9.0).exp();
            base * (1.0 - (tt - dur) / release)
        };
        t.add(s0 + k, y * env * gain, pan);
    }
}

/// Timpani: perdesi düşen sinüs, üst kısmi ve gövde vuruşu.
fn timpani(t: &mut Track, start: f32, midi: f32, gain: f32, noise: &mut Noise) {
    let sr = SAMPLE_RATE as f32;
    let f0 = hz(midi);
    let n = at(1.8);
    let s0 = at(start);
    let (mut p1, mut p2) = (0.0f32, 0.0f32);
    let a = lp_coef(500.0);
    let mut thump = 0.0;
    for k in 0..n {
        let tt = k as f32 / sr;
        let f = f0 * (1.0 + 0.4 * (-tt * 28.0).exp());
        p1 += TAU * f / sr;
        p2 += TAU * f * 1.51 / sr;
        thump += a * (noise.next() - thump);
        let v = p1.sin() * (-tt * 3.6).exp()
            + 0.35 * p2.sin() * (-tt * 5.0).exp()
            + 0.9 * thump * (-tt * 45.0).exp();
        let attack = (tt / 0.003).min(1.0);
        t.add(s0 + k, v * attack * gain, 0.0);
    }
}

/// Fırça trampet: yumuşatılmış gürültü ve kısa gövde tonu.
fn snare(t: &mut Track, start: f32, gain: f32, noise: &mut Noise) {
    let sr = SAMPLE_RATE as f32;
    let n = at(0.25);
    let s0 = at(start);
    let a = lp_coef(4200.0);
    let (mut y, mut prev) = (0.0f32, 0.0f32);
    let mut ph = 0.0f32;
    for k in 0..n {
        let tt = k as f32 / sr;
        let x = noise.next();
        // Birinci fark alçak frekansı atar; alçak geçiren cızırtıyı yumuşatır.
        y += a * ((x - prev) - y);
        prev = x;
        ph += TAU * 185.0 / sr;
        let v = y * (-tt * 24.0).exp() + 0.35 * ph.sin() * (-tt * 38.0).exp();
        t.add(s0 + k, v * gain, 0.18);
    }
}

/// Korno pedi: testere ve kare karışımı, yavaş atak, hafif titreşim.
fn horn(t: &mut Track, start: f32, dur: f32, midi: f32, gain: f32, pan: f32) {
    let sr = SAMPLE_RATE as f32;
    let f = hz(midi);
    let (attack, release) = (0.7, 0.9);
    let n = at(dur + release);
    let s0 = at(start);
    let a = lp_coef(1150.0);
    let (mut ph, mut y) = (0.0f32, 0.0f32);
    for k in 0..n {
        let tt = k as f32 / sr;
        let vib = 1.0 + 0.0017 * (TAU * 4.6 * tt).sin() * (tt / 1.2).min(1.0);
        ph = (ph + f * vib / sr).fract();
        let saw = 2.0 * ph - 1.0;
        let sq = if ph < 0.5 { 1.0 } else { -1.0 };
        y += a * ((0.7 * saw + 0.3 * sq) - y);
        let env = if tt < attack {
            (tt / attack).powf(1.5)
        } else if tt < dur {
            1.0
        } else {
            1.0 - (tt - dur) / release
        };
        t.add(s0 + k, y * env * gain, pan);
    }
}

/// Fifre: sinüs ve iki üst harmonik, gecikmeli titreşim.
fn fife(t: &mut Track, start: f32, dur: f32, midi: f32, gain: f32) {
    let sr = SAMPLE_RATE as f32;
    let f = hz(midi);
    let release = 0.22;
    let n = at(dur + release);
    let s0 = at(start);
    let mut ph = 0.0f32;
    for k in 0..n {
        let tt = k as f32 / sr;
        let vib = 1.0 + 0.004 * (TAU * 5.4 * tt).sin() * ((tt - 0.25) / 0.4).clamp(0.0, 1.0);
        ph += TAU * f * vib / sr;
        let v = ph.sin() + 0.22 * (2.0 * ph).sin() + 0.08 * (3.0 * ph).sin();
        let env = if tt < 0.035 {
            tt / 0.035
        } else if tt < dur {
            0.85 + 0.15 * (-(tt - 0.035) * 6.0).exp()
        } else {
            0.85 * (1.0 - (tt - dur) / release)
        };
        t.add(s0 + k, v * env * gain, 0.08);
    }
}

/// Bir kanal için hafif Schroeder yankısı: paralel tarak + seri tüm geçiren.
struct Reverb {
    combs: Vec<(Vec<f32>, usize, f32)>,
    alls: Vec<(Vec<f32>, usize)>,
}

impl Reverb {
    fn new(spread: usize) -> Self {
        let combs = [1557, 1617, 1491, 1422, 1277, 1356]
            .iter()
            .map(|&d| (vec![0.0; d + spread], 0, 0.0))
            .collect();
        let alls = [556, 441, 341]
            .iter()
            .map(|&d| (vec![0.0; d + spread], 0))
            .collect();
        Self { combs, alls }
    }

    fn process(&mut self, x: f32) -> f32 {
        const FEEDBACK: f32 = 0.83;
        const DAMP: f32 = 0.3;
        let mut out = 0.0;
        for (buf, i, store) in &mut self.combs {
            let y = buf[*i];
            *store = y * (1.0 - DAMP) + *store * DAMP;
            buf[*i] = x + *store * FEEDBACK;
            *i = (*i + 1) % buf.len();
            out += y;
        }
        out /= self.combs.len() as f32;
        for (buf, i) in &mut self.alls {
            let b = buf[*i];
            buf[*i] = out + b * 0.5;
            out = b - out;
            *i = (*i + 1) % buf.len();
        }
        out
    }
}

/// Döngüyü sentezler. Dönen dizi iç içe stereo (`L R L R ...`), `[-1, 1]`.
pub fn render() -> Vec<f32> {
    let len = at(loop_secs());
    let mut t = Track::new(len);
    let mut noise = Noise(0x2545_f491);

    for (bar, chord) in SCORE.iter().enumerate() {
        let b0 = bar as f32 * BAR;
        let section_b = bar >= 16;
        let late_a = (8..16).contains(&bar);

        // Yaylı ostinatosu (çello bölgesi): sekizlik nabız, kök, oktav ve beşli.
        // Bas rolü timpanide; ostinato bir oktav yukarıda çamurlaşmaz.
        let pattern = [0.0, 0.0, 12.0, 0.0, 7.0, 0.0, 12.0, 7.0];
        for (k, &iv) in pattern.iter().enumerate() {
            let accent = if k % 4 == 0 { 1.0 } else { 0.72 };
            let g = if section_b { 0.1 } else { 0.085 } * accent;
            strings(
                &mut t,
                b0 + k as f32 * BEAT * 0.5,
                BEAT * 0.42,
                chord.root + 12.0 + iv,
                g,
                -0.25,
            );
        }

        // Korno pedi: ölçü boyunca, akor değişmiyorsa bir sonrakine bağlanır.
        let same_as_prev =
            bar > 0 && SCORE[bar - 1].root == chord.root && SCORE[bar - 1].horn == chord.horn;
        if !same_as_prev {
            let mut span = 1;
            while bar + span < BARS
                && SCORE[bar + span].root == chord.root
                && SCORE[bar + span].horn == chord.horn
            {
                span += 1;
            }
            let g = if section_b { 0.085 } else { 0.07 };
            for (v, &m) in chord.horn.iter().enumerate() {
                horn(
                    &mut t,
                    b0,
                    BAR * span as f32 - 0.1,
                    m,
                    g,
                    0.3 - v as f32 * 0.15,
                );
            }
        }

        // Timpani: her ölçü başı; B'de üçüncü vuruş da. A'nın son ölçülerinde
        // dördüncü vuruşa doğru tremolo.
        let timp = chord.root.clamp(33.0, 43.0) + if chord.root < 36.0 { 12.0 } else { 0.0 };
        timpani(
            &mut t,
            b0,
            timp,
            if section_b { 0.16 } else { 0.12 },
            &mut noise,
        );
        if section_b {
            timpani(&mut t, b0 + 2.0 * BEAT, timp, 0.085, &mut noise);
        }
        if bar == 7 || bar == 15 {
            for k in 0..8 {
                let g = 0.025 + 0.01 * k as f32;
                timpani(
                    &mut t,
                    b0 + 2.0 * BEAT + k as f32 * BEAT / 4.0,
                    timp,
                    g,
                    &mut noise,
                );
            }
        }

        // Trampet: A'nın ikinci yarısında 2 ve 4'te fırça, B'de marş deseni.
        if late_a {
            for beat in [1.0, 3.0] {
                snare(&mut t, b0 + beat * BEAT, 0.07, &mut noise);
            }
        }
        if section_b {
            let sixteenths: [(usize, f32); 7] = [
                (0, 0.11),
                (4, 0.16),
                (6, 0.07),
                (7, 0.08),
                (8, 0.11),
                (12, 0.17),
                (14, 0.08),
            ];
            for &(s, g) in &sixteenths {
                snare(&mut t, b0 + s as f32 * BEAT / 4.0, g, &mut noise);
            }
        }

        // Fifre: B bölümü boyunca.
        if section_b {
            let i = bar - 16;
            let phrase = if i >= 14 {
                TUNE_END[i - 14]
            } else {
                TUNE[i % 8]
            };
            let g = if i >= 8 { 0.075 } else { 0.065 };
            for &(beat, dur, m) in phrase {
                fife(&mut t, b0 + beat * BEAT, dur * BEAT * 0.92, m, g);
            }
        }
    }

    // Yankı: tampon üzerinde iki tur; ikinci tur döngü başının kuyruklarını da taşır.
    let mut rl = Reverb::new(0);
    let mut rr = Reverb::new(23);
    let mut wet_l = vec![0.0; len];
    let mut wet_r = vec![0.0; len];
    for pass in 0..2 {
        for i in 0..len {
            let m = (t.l[i] + t.r[i]) * 0.5;
            let l = rl.process(m);
            let r = rr.process(m);
            if pass == 1 {
                wet_l[i] = l;
                wet_r[i] = r;
            }
        }
    }

    // Karışım, 30 Hz yüksek geçiren (iki tur, döngüye oturur) ve yumuşak tavan.
    const WET: f32 = 0.32;
    let hp = 1.0 - lp_coef(30.0);
    let mut out = vec![0.0f32; len * 2];
    let (mut lo_l, mut lo_r) = (0.0f32, 0.0f32);
    for pass in 0..2 {
        for i in 0..len {
            let l = t.l[i] + wet_l[i] * WET;
            let r = t.r[i] + wet_r[i] * WET;
            lo_l += (1.0 - hp) * (l - lo_l);
            lo_r += (1.0 - hp) * (r - lo_r);
            if pass == 1 {
                out[2 * i] = l - lo_l;
                out[2 * i + 1] = r - lo_r;
            }
        }
    }
    let peak = out.iter().fold(0.0f32, |m, &v| m.max(v.abs())).max(1e-6);
    let norm = 0.9 / peak;
    for v in &mut out {
        *v = (*v * norm * 1.15).tanh() / 1.15f32.tanh() * 0.97;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_a_clean_seamless_loop() {
        let s = render();
        let frames = s.len() / 2;
        assert_eq!(frames, at(loop_secs()));
        assert!(s.iter().all(|v| v.is_finite() && v.abs() <= 1.0));
        let rms = (s.iter().map(|v| v * v).sum::<f32>() / s.len() as f32).sqrt();
        assert!(rms > 0.05 && rms < 0.5, "rms {rms}");
        // Döngü noktası: son kare ile ilk kare arasındaki sıçrama, parça
        // içindeki tipik kare farkından büyük olmamalı.
        let seam = (s[0] - s[s.len() - 2])
            .abs()
            .max((s[1] - s[s.len() - 1]).abs());
        let typical = s
            .chunks(2)
            .collect::<Vec<_>>()
            .windows(2)
            .map(|w| (w[1][0] - w[0][0]).abs())
            .fold(0.0f32, f32::max);
        assert!(
            seam <= typical,
            "döngü sıçraması {seam}, en büyük iç fark {typical}"
        );
    }
}
