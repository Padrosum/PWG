//! Harita küçük resmi: arazi baytlarından, oyundaki paletle RGBA görüntü.
//!
//! Renkler `pbattle-render`'ın `map.wgsl` dosyasındaki kuşak renkleriyle aynıdır;
//! küçük resim oyun ekranındaki haritaya benzesin diye kabartma gölgesi de
//! kaba biçimde uygulanır.

use crate::{LAND_BIT, MAGNITUDE_MASK, OCEAN_BIT};

/// Gama uzayında renk karışımı yeterli; küçük resim için doğrusal uzay gerekmez.
fn mix(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    let t = t.clamp(0.0, 1.0);
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
    ]
}

fn land_color(mag: f32) -> [f32; 3] {
    if mag < 10.0 {
        mix([170.0, 178.0, 138.0], [160.0, 164.0, 124.0], mag / 10.0)
    } else if mag < 20.0 {
        mix(
            [182.0, 166.0, 128.0],
            [166.0, 146.0, 110.0],
            (mag - 10.0) / 10.0,
        )
    } else if mag < 31.0 {
        mix(
            [142.0, 130.0, 116.0],
            [176.0, 168.0, 158.0],
            (mag - 20.0) / 11.0,
        )
    } else {
        [214.0, 208.0, 198.0]
    }
}

fn water_color(byte: u8) -> [f32; 3] {
    let depth = (byte & MAGNITUDE_MASK) as f32;
    let c = mix([46.0, 74.0, 92.0], [24.0, 38.0, 52.0], depth / 14.0);
    if byte & OCEAN_BIT == 0 {
        mix(c, [62.0, 92.0, 108.0], 0.45)
    } else {
        c
    }
}

/// `width × height` arazi baytından en çok `max_w × max_h` boyunda, en-boy oranı
/// korunmuş RGBA küçük resim üretir. Dönen değer `(genişlik, yükseklik, piksel)`.
///
/// Her çıktı pikseli kendi kaynak dikdörtgeninden örneklenir: kara çoğunluktaysa
/// kara rengi, değilse su rengi. Böylece ince adalar ve boğazlar kaybolmaz.
pub fn thumbnail(
    raw: &[u8],
    width: u32,
    height: u32,
    max_w: u32,
    max_h: u32,
) -> (u32, u32, Vec<u8>) {
    if width == 0 || height == 0 || raw.len() < width as usize * height as usize {
        return (0, 0, Vec::new());
    }
    let scale = (max_w as f32 / width as f32).min(max_h as f32 / height as f32);
    let tw = ((width as f32 * scale).round() as u32).clamp(1, max_w.max(1));
    let th = ((height as f32 * scale).round() as u32).clamp(1, max_h.max(1));

    // Önce her çıktı pikseli için ortalama yükseklik ve kara oranı.
    let mut mag = vec![0f32; (tw * th) as usize];
    let mut land = vec![0f32; (tw * th) as usize];
    let mut water = vec![[0f32; 3]; (tw * th) as usize];
    for ty in 0..th {
        let y0 = (ty as u64 * height as u64 / th as u64) as u32;
        let y1 = (((ty + 1) as u64 * height as u64 / th as u64) as u32).max(y0 + 1);
        for tx in 0..tw {
            let x0 = (tx as u64 * width as u64 / tw as u64) as u32;
            let x1 = (((tx + 1) as u64 * width as u64 / tw as u64) as u32).max(x0 + 1);
            // Büyük haritalarda her kareyi okumak gereksiz; en çok 4×4 örnek.
            let sx = ((x1 - x0) / 4).max(1);
            let sy = ((y1 - y0) / 4).max(1);
            let (mut n, mut nl, mut m) = (0f32, 0f32, 0f32);
            let mut w = [0f32; 3];
            let mut y = y0;
            while y < y1.min(height) {
                let mut x = x0;
                while x < x1.min(width) {
                    let b = raw[(y * width + x) as usize];
                    n += 1.0;
                    if b & LAND_BIT != 0 {
                        nl += 1.0;
                        m += (b & MAGNITUDE_MASK) as f32;
                    } else {
                        let c = water_color(b);
                        w[0] += c[0];
                        w[1] += c[1];
                        w[2] += c[2];
                    }
                    x += sx;
                }
                y += sy;
            }
            let i = (ty * tw + tx) as usize;
            land[i] = nl / n.max(1.0);
            mag[i] = if nl > 0.0 { m / nl } else { 0.0 };
            let nw = (n - nl).max(1.0);
            water[i] = [w[0] / nw, w[1] / nw, w[2] / nw];
        }
    }

    let mut out = Vec::with_capacity((tw * th * 4) as usize);
    for ty in 0..th {
        for tx in 0..tw {
            let i = (ty * tw + tx) as usize;
            let col = if land[i] >= 0.5 {
                // Kuzeybatıdan ışık: komşu yükseklik farkıyla kaba gölge.
                let at = |x: i64, y: i64| {
                    let x = x.clamp(0, tw as i64 - 1) as u32;
                    let y = y.clamp(0, th as i64 - 1) as u32;
                    mag[(y * tw + x) as usize]
                };
                let (x, y) = (tx as i64, ty as i64);
                let slope = (at(x - 1, y - 1) - at(x + 1, y + 1)) * 0.5;
                let shade = (1.0 + slope * 0.035).clamp(0.72, 1.18);
                let c = land_color(mag[i]);
                [c[0] * shade, c[1] * shade, c[2] * shade]
            } else if land[i] > 0.0 {
                // Kıyı pikseli: suya açık kumsal tonu karışır.
                mix(water[i], [84.0, 110.0, 120.0], 0.35 + land[i] * 0.6)
            } else {
                water[i]
            };
            out.extend_from_slice(&[
                col[0].clamp(0.0, 255.0) as u8,
                col[1].clamp(0.0, 255.0) as u8,
                col[2].clamp(0.0, 255.0) as u8,
                255,
            ]);
        }
    }
    (tw, th, out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_aspect_and_colors_land() {
        // 8×4: sol yarı kara, sağ yarı okyanus.
        let mut raw = vec![OCEAN_BIT; 32];
        for y in 0..4 {
            for x in 0..4 {
                raw[y * 8 + x] = LAND_BIT | 3;
            }
        }
        let (w, h, px) = thumbnail(&raw, 8, 4, 100, 100);
        assert_eq!((w, h), (100, 50));
        assert_eq!(px.len(), 100 * 50 * 4);
        let left = &px[(25 * 100 + 10) * 4..][..3];
        let right = &px[(25 * 100 + 90) * 4..][..3];
        assert!(left[1] > 150, "kara açık yeşil olmalı: {left:?}");
        assert!(right[2] < 110, "okyanus koyu olmalı: {right:?}");
    }

    #[test]
    fn bad_input_is_empty() {
        assert_eq!(thumbnail(&[0; 3], 2, 2, 10, 10).0, 0);
    }
}
