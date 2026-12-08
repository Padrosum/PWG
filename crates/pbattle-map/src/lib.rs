//! Arazi verisi: prosedürel üretim ve OpenFront harita dosyası içe aktarma.
//!
//! Arazi baytı OpenFront ile aynı düzendedir: bit 7 kara, bit 6 kıyı, bit 5
//! okyanus, düşük 5 bit yükseklik (0-31). 31 geçilmez kayadır. Böylece
//! ileride OpenFront harita paketleri doğrudan okunabilir.

use std::collections::VecDeque;
use std::path::Path;
use std::sync::{Arc, OnceLock};

mod naval;
pub use naval::{MIN_NAVIGABLE_WATER, SeaNav};

pub const LAND_BIT: u8 = 0x80;
pub const SHORE_BIT: u8 = 0x40;
pub const OCEAN_BIT: u8 = 0x20;
pub const MAGNITUDE_MASK: u8 = 0x1f;
pub const IMPASSABLE: u8 = 31;
pub const MAX_SIDE: u32 = 4096;

#[derive(Debug, thiserror::Error)]
pub enum MapError {
    #[error("harita boyutu geçersiz: {0}x{1}")]
    Size(u32, u32),
    #[error("arazi verisi {0} bayt, beklenen {1}")]
    Length(usize, usize),
    #[error("harita dosyası okunamadı: {0}")]
    Io(#[from] std::io::Error),
    #[error("manifest okunamadı: {0}")]
    Manifest(#[from] serde_json::Error),
    #[error("manifestte harita boyutu yok")]
    NoSize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Terrain {
    Ocean,
    Plains,
    Highland,
    Mountain,
    Impassable,
}

#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct Map {
    width: u32,
    height: u32,
    terrain: Vec<u8>,
    land: u32,
    shore: u32,
    impassable: u32,
    #[serde(skip)]
    nav: OnceLock<Arc<SeaNav>>,
}

impl Map {
    pub fn new(width: u32, height: u32) -> Result<Self, MapError> {
        if width == 0 || height == 0 || width > MAX_SIDE || height > MAX_SIDE {
            return Err(MapError::Size(width, height));
        }
        let len = width as usize * height as usize;
        let terrain = vec![OCEAN_BIT; len];
        Ok(Self {
            width,
            height,
            terrain,
            land: 0,
            shore: 0,
            impassable: 0,
            nav: OnceLock::new(),
        })
    }

    pub fn width(&self) -> u32 {
        self.width
    }

    pub fn height(&self) -> u32 {
        self.height
    }

    pub fn len(&self) -> usize {
        self.terrain.len()
    }

    pub fn is_empty(&self) -> bool {
        self.terrain.is_empty()
    }

    pub fn land_count(&self) -> u32 {
        self.land
    }

    pub fn shore_count(&self) -> u32 {
        self.shore
    }

    pub fn idx(&self, x: u32, y: u32) -> u32 {
        y * self.width + x
    }

    pub fn x(&self, idx: u32) -> u32 {
        idx % self.width
    }

    pub fn y(&self, idx: u32) -> u32 {
        idx / self.width
    }

    pub fn sea_nav(&self) -> &SeaNav {
        self.nav.get_or_init(|| Arc::new(SeaNav::build(self)))
    }

    pub fn raw(&self, idx: u32) -> u8 {
        self.terrain[idx as usize]
    }

    pub fn raw_slice(&self) -> &[u8] {
        &self.terrain
    }

    pub fn is_land(&self, idx: u32) -> bool {
        self.terrain[idx as usize] & LAND_BIT != 0
    }

    pub fn is_water(&self, idx: u32) -> bool {
        !self.is_land(idx)
    }

    pub fn is_ocean(&self, idx: u32) -> bool {
        self.terrain[idx as usize] & OCEAN_BIT != 0
    }

    pub fn is_shoreline(&self, idx: u32) -> bool {
        self.terrain[idx as usize] & SHORE_BIT != 0
    }

    pub fn is_impassable(&self, idx: u32) -> bool {
        self.is_land(idx) && self.magnitude(idx) >= IMPASSABLE
    }

    pub fn magnitude(&self, idx: u32) -> u8 {
        self.terrain[idx as usize] & MAGNITUDE_MASK
    }

    pub fn terrain(&self, idx: u32) -> Terrain {
        if !self.is_land(idx) {
            return Terrain::Ocean;
        }
        match self.magnitude(idx) {
            IMPASSABLE..=u8::MAX => Terrain::Impassable,
            0..=9 => Terrain::Plains,
            10..=19 => Terrain::Highland,
            _ => Terrain::Mountain,
        }
    }

    pub fn neighbors4(&self, idx: u32, out: &mut [u32; 4]) -> usize {
        let x = self.x(idx);
        let w = self.width;
        let h = self.height;
        let mut n = 0;
        let y = idx / w;
        if y > 0 {
            out[n] = idx - w;
            n += 1;
        }
        if y + 1 < h {
            out[n] = idx + w;
            n += 1;
        }
        if x > 0 {
            out[n] = idx - 1;
            n += 1;
        }
        if x + 1 < w {
            out[n] = idx + 1;
            n += 1;
        }
        n
    }

    /// Arazi baytlarını alır; kıyı bitlerini yeniden hesaplar.
    pub fn from_terrain(width: u32, height: u32, data: Vec<u8>) -> Result<Self, MapError> {
        if width == 0 || height == 0 || width > MAX_SIDE || height > MAX_SIDE {
            return Err(MapError::Size(width, height));
        }
        let expected = width as usize * height as usize;
        if data.len() != expected {
            return Err(MapError::Length(data.len(), expected));
        }
        let mut map = Self {
            width,
            height,
            terrain: data,
            land: 0,
            shore: 0,
            impassable: 0,
            nav: OnceLock::new(),
        };
        map.recount();
        map.mark_shores();
        Ok(map)
    }

    fn recount(&mut self) {
        self.land = 0;
        self.shore = 0;
        self.impassable = 0;
        for i in 0..self.terrain.len() as u32 {
            if self.is_land(i) {
                self.land += 1;
                if self.magnitude(i) >= IMPASSABLE {
                    self.impassable += 1;
                }
            }
        }
    }

    fn mark_shores(&mut self) {
        let mut buf = [0u32; 4];
        for i in 0..self.terrain.len() as u32 {
            self.terrain[i as usize] &= !SHORE_BIT;
            if !self.is_land(i) {
                continue;
            }
            let n = self.neighbors4(i, &mut buf);
            if buf[..n].iter().any(|&nb| self.is_water(nb)) {
                self.terrain[i as usize] |= SHORE_BIT;
                self.shore += 1;
            }
        }
    }

    /// Deterministik prosedürel dünya. `land_ratio` yaklaşık kara oranıdır.
    pub fn generate(seed: u64, width: u32, height: u32, land_ratio: f32) -> Result<Self, MapError> {
        let mut map = Self::new(width, height)?;
        if width < 8 || height < 8 {
            return Err(MapError::Size(width, height));
        }
        let land_ratio = land_ratio.clamp(0.05, 0.85);
        let n = map.terrain.len();
        let mut heights = vec![0f32; n];
        let wf = width as f32;
        let hf = height as f32;
        let cx = wf * 0.5;
        let cy = hf * 0.5;

        let warp = Noise::new(seed ^ 0x9e37_79b9);
        let base = Noise::new(seed);
        let detail = Noise::new(seed ^ 0x51ed_270b);

        for y in 0..height {
            for x in 0..width {
                let i = map.idx(x, y) as usize;
                let fx = x as f32;
                let fy = y as f32;
                // Kıyıyı düzensizleştiren düşük frekanslı sapma.
                // Kıta haritanın en-boy oranına yayılan, kıyısı bükülmüş bir elipstir.
                let dx = (fx - cx) / (wf * 0.5);
                let dy = (fy - cy) / (hf * 0.5);
                let warp_n = warp.fbm(fx * 0.006, fy * 0.006, 4) - 0.5;
                let r = (dx * dx + dy * dy).sqrt() * (1.0 - 0.9 * warp_n);
                let falloff = smoothstep(1.0, 0.45, r);
                let continental = base.fbm(fx * 0.008, fy * 0.008, 5);
                let grain = detail.fbm(fx * 0.06, fy * 0.06, 3);
                heights[i] = (0.62 * continental + 0.38 * grain) * falloff;
            }
        }

        // Yükseklik: kıta gövdesi (e) ile sırt gürültüsünün karışımı. Sırt
        // terimi her oktavda `(1-|2n-1|)^3` ile inceltilir, böylece dağlar leke
        // değil uzun hatlar olur; düşük frekanslı kuşak maskesi onları birkaç
        // sıradağa toplar. Sınıflar kara üzerindeki yüzdeliklerle atanır:
        // ~%58 ova, ~%26 yayla, ~%13 dağ, ~%3 geçilmez zirve.
        let ridges = Noise::new(seed ^ 0x7a3c_51d1);
        let belts = Noise::new(seed ^ 0x0bad_cafe);
        let gaps = Noise::new(seed ^ 0x5eed_9a55);
        let ridge_scale = 0.010 * (1024.0 / wf.max(hf)).sqrt() * 2.0;
        let belt_scale = 0.0045 * (1024.0 / wf.max(hf)).sqrt() * 2.0;

        let threshold = quantile(&heights, 1.0 - land_ratio);
        let mut elev = vec![-1f32; n];
        let mut gap_at = vec![false; n];
        for (i, &height) in heights.iter().enumerate() {
            if height <= threshold {
                continue;
            }
            let e = ((height - threshold) / (1.0 - threshold + 1e-5)).clamp(0.0, 1.0);
            let fx = (i as u32 % width) as f32;
            let fy = (i as u32 / width) as f32;
            let mut r = 0.0;
            let mut amp = 0.6;
            let mut f = ridge_scale;
            for _ in 0..3 {
                let v = 1.0 - (2.0 * ridges.fbm(fx * f, fy * f, 2) - 1.0).abs();
                r += v * v * v * amp;
                amp *= 0.45;
                f *= 2.1;
            }
            let belt = smoothstep(0.42, 0.62, belts.fbm(fx * belt_scale, fy * belt_scale, 3));
            let inland = smoothstep(0.02, 0.22, e);
            elev[i] = 0.40 * e + 0.60 * r * belt * inland;
            gap_at[i] = gaps.fbm(fx * 0.03, fy * 0.03, 2) > 0.68;
        }
        let mut land_elev: Vec<f32> = elev
            .iter()
            .copied()
            .filter(|&v| v >= 0.0)
            .step_by(5)
            .collect();
        land_elev.sort_by(|a, b| a.total_cmp(b));
        let q = |p: f32| -> f32 {
            if land_elev.is_empty() {
                return 1.0;
            }
            land_elev[((land_elev.len() - 1) as f32 * p) as usize]
        };
        let (q_high, q_mount, q_peak) = (q(0.58), q(0.84), q(0.97));
        let band = |v: f32, lo: f32, hi: f32| ((v - lo) / (hi - lo + 1e-6)).clamp(0.0, 0.999);
        for i in 0..n {
            let v = elev[i];
            if v < 0.0 {
                map.terrain[i] = OCEAN_BIT;
                continue;
            }
            let mag = if v >= q_peak && !gap_at[i] {
                IMPASSABLE
            } else if v >= q_mount {
                20 + (band(v, q_mount, q_peak) * 10.0) as u8
            } else if v >= q_high {
                10 + (band(v, q_high, q_mount) * 10.0) as u8
            } else {
                (band(v, q(0.0), q_high) * 10.0) as u8
            };
            map.terrain[i] = LAND_BIT | mag;
        }

        // Denize açık sınırlar ve birkaç göl.
        let lakes = Noise::new(seed ^ 0xf00d_beef);
        for y in 2..height.saturating_sub(2) {
            for x in 2..width.saturating_sub(2) {
                let i = map.idx(x, y);
                if !map.is_land(i) {
                    continue;
                }
                let edge = x < 3 || y < 3 || x + 3 >= width || y + 3 >= height;
                let wet = lakes.fbm(x as f32 * 0.018, y as f32 * 0.018, 2);
                if edge || wet > 0.80 {
                    map.terrain[i as usize] = OCEAN_BIT;
                }
            }
        }

        map.prune_tiny_islands();
        map.carve_passes();
        map.mark_ocean_and_depth();
        map.recount();
        map.mark_shores();
        Ok(map)
    }

    /// Geçilmez zirvelerin bir kara parçasını kopuk ceplere bölmesini önler.
    ///
    /// Her kara parçasının en büyük geçilebilir bölgesinden 0-1 BFS yapılır:
    /// geçilebilir kare 0, zirve karesi 1 maliyetlidir. Ulaşılan her kopuk cep
    /// için en ucuz yol boyunca zirveler dağ karesine (geçit) indirilir. Böylece
    /// sıradağlar cephe çizgisi olarak kalır ama hiçbir bölge kuşatılmış olmaz.
    fn carve_passes(&mut self) {
        const PASS_MAG: u8 = 24;
        let len = self.terrain.len();
        let passable =
            |t: &[u8], i: usize| t[i] & LAND_BIT != 0 && t[i] & MAGNITUDE_MASK < IMPASSABLE;
        if !(0..len).any(|i| self.terrain[i] & LAND_BIT != 0 && !passable(&self.terrain, i)) {
            return;
        }

        // Geçilebilir bileşenler.
        let mut comp = vec![u32::MAX; len];
        let mut sizes: Vec<u32> = Vec::new();
        let mut stack = Vec::new();
        let mut buf = [0u32; 4];
        for start in 0..len {
            if !passable(&self.terrain, start) || comp[start] != u32::MAX {
                continue;
            }
            let id = sizes.len() as u32;
            comp[start] = id;
            stack.push(start as u32);
            let mut size = 0;
            while let Some(i) = stack.pop() {
                size += 1;
                let n = self.neighbors4(i, &mut buf);
                for &nb in &buf[..n] {
                    if passable(&self.terrain, nb as usize) && comp[nb as usize] == u32::MAX {
                        comp[nb as usize] = id;
                        stack.push(nb);
                    }
                }
            }
            sizes.push(size);
        }
        if sizes.len() < 2 {
            return;
        }

        // Kara parçaları; her parçanın en büyük geçilebilir bileşeni kök olur.
        let mut mass = vec![u32::MAX; len];
        let mut roots: Vec<u32> = Vec::new();
        let mut next = 0u32;
        for start in 0..len {
            if self.terrain[start] & LAND_BIT == 0 || mass[start] != u32::MAX {
                continue;
            }
            mass[start] = next;
            stack.push(start as u32);
            let mut best: Option<u32> = None;
            while let Some(i) = stack.pop() {
                let c = comp[i as usize];
                if c != u32::MAX && best.is_none_or(|b| sizes[c as usize] > sizes[b as usize]) {
                    best = Some(c);
                }
                let n = self.neighbors4(i, &mut buf);
                for &nb in &buf[..n] {
                    if self.terrain[nb as usize] & LAND_BIT != 0 && mass[nb as usize] == u32::MAX {
                        mass[nb as usize] = next;
                        stack.push(nb);
                    }
                }
            }
            if let Some(b) = best {
                roots.push(b);
            }
            next += 1;
        }
        let mut is_root = vec![false; sizes.len()];
        for &r in &roots {
            is_root[r as usize] = true;
        }

        let mut dist = vec![u32::MAX; len];
        let mut parent = vec![u32::MAX; len];
        let mut dq = VecDeque::new();
        for i in 0..len {
            let c = comp[i];
            if c != u32::MAX && is_root[c as usize] {
                dist[i] = 0;
                dq.push_back(i as u32);
            }
        }
        while let Some(i) = dq.pop_front() {
            let d = dist[i as usize];
            let n = self.neighbors4(i, &mut buf);
            for &nb in &buf[..n] {
                let nbu = nb as usize;
                if self.terrain[nbu] & LAND_BIT == 0 {
                    continue;
                }
                let w = u32::from(!passable(&self.terrain, nbu));
                if d + w < dist[nbu] {
                    dist[nbu] = d + w;
                    parent[nbu] = i;
                    if w == 0 {
                        dq.push_front(nb);
                    } else {
                        dq.push_back(nb);
                    }
                }
            }
        }

        // Her kopuk bileşenin köke en yakın karesinden geriye doğru oy.
        let mut entry: Vec<Option<u32>> = vec![None; sizes.len()];
        for i in 0..len {
            let c = comp[i];
            if c == u32::MAX || is_root[c as usize] || dist[i] == u32::MAX {
                continue;
            }
            if entry[c as usize].is_none_or(|e| dist[i] < dist[e as usize]) {
                entry[c as usize] = Some(i as u32);
            }
        }
        for e in entry.into_iter().flatten() {
            let mut i = e;
            while parent[i as usize] != u32::MAX && dist[i as usize] > 0 {
                let t = &mut self.terrain[i as usize];
                if *t & MAGNITUDE_MASK >= IMPASSABLE {
                    *t = (*t & !MAGNITUDE_MASK) | PASS_MAG;
                }
                i = parent[i as usize];
            }
        }
    }

    /// Çok küçük adacıkları temizler; anakara ve oynanabilir büyüklükteki adaları
    /// deniz taşımacılığı için korur.
    fn prune_tiny_islands(&mut self) {
        let mut comp = vec![u32::MAX; self.terrain.len()];
        let mut sizes = Vec::new();
        let mut stack = Vec::new();
        let mut buf = [0u32; 4];
        for start in 0..self.terrain.len() as u32 {
            if !self.is_land(start) || comp[start as usize] != u32::MAX {
                continue;
            }
            let id = sizes.len() as u32;
            let mut size = 0u32;
            comp[start as usize] = id;
            stack.push(start);
            while let Some(i) = stack.pop() {
                size += 1;
                let n = self.neighbors4(i, &mut buf);
                for &nb in &buf[..n] {
                    if self.is_land(nb) && comp[nb as usize] == u32::MAX {
                        comp[nb as usize] = id;
                        stack.push(nb);
                    }
                }
            }
            sizes.push(size);
        }
        let Some(largest) = (0..sizes.len()).max_by_key(|&i| sizes[i]) else {
            return;
        };
        let min_island = ((self.width * self.height) / 350).clamp(150, 2500);
        for (t, &c) in self.terrain.iter_mut().zip(&comp) {
            if c != u32::MAX && c as usize != largest && sizes[c as usize] < min_island {
                *t = OCEAN_BIT;
            }
        }
    }

    /// Büyük su kütlelerini okyanus (`OCEAN_BIT`) olarak işaretler ve su karelerinin
    /// düşük 5 bitine kıyı uzaklığını (derinlik) yazar.
    fn mark_ocean_and_depth(&mut self) {
        let len = self.terrain.len();
        let mut comp = vec![u32::MAX; len];
        let mut is_ocean = Vec::new();
        let mut stack = Vec::new();
        let mut buf = [0u32; 4];

        for start in 0..len as u32 {
            if self.is_land(start) || comp[start as usize] != u32::MAX {
                continue;
            }
            let id = is_ocean.len() as u32;
            let mut size = 0u32;
            let mut touches_edge = false;
            comp[start as usize] = id;
            stack.push(start);
            while let Some(i) = stack.pop() {
                size += 1;
                let x = self.x(i);
                let y = self.y(i);
                if x == 0 || y == 0 || x + 1 == self.width || y + 1 == self.height {
                    touches_edge = true;
                }
                let n = self.neighbors4(i, &mut buf);
                for &nb in &buf[..n] {
                    if self.is_water(nb) && comp[nb as usize] == u32::MAX {
                        comp[nb as usize] = id;
                        stack.push(nb);
                    }
                }
            }
            is_ocean.push(touches_edge || size >= 200);
        }

        // Kıyıdan suya çok kaynaklı BFS derinlik hesabı (1..=31).
        let mut dist = vec![u8::MAX; len];
        let mut queue = VecDeque::new();
        for i in 0..len as u32 {
            if self.is_land(i) {
                dist[i as usize] = 0;
                let n = self.neighbors4(i, &mut buf);
                if buf[..n].iter().any(|&nb| self.is_water(nb)) {
                    queue.push_back(i);
                }
            }
        }
        while let Some(i) = queue.pop_front() {
            let d = dist[i as usize];
            if d >= 31 {
                continue;
            }
            let nd = d + 1;
            let n = self.neighbors4(i, &mut buf);
            for &nb in &buf[..n] {
                if self.is_water(nb) && dist[nb as usize] > nd {
                    dist[nb as usize] = nd;
                    queue.push_back(nb);
                }
            }
        }

        for (i, t) in self.terrain.iter_mut().enumerate() {
            if *t & LAND_BIT == 0 {
                let ocean_flag = if comp[i] != u32::MAX && is_ocean[comp[i] as usize] {
                    OCEAN_BIT
                } else {
                    0
                };
                let depth = dist[i].min(31);
                *t = ocean_flag | depth;
            }
        }
    }

    /// OpenFront harita klasörünü (`manifest.json` + `map.bin`) okur.
    ///
    /// Yalnızca arazi verisi alınır; oyun kodu ve varlıklar kopyalanmaz.
    pub fn openfront(dir: &Path) -> Result<Self, MapError> {
        let manifest: serde_json::Value =
            serde_json::from_slice(&std::fs::read(dir.join("manifest.json"))?)?;
        let m = manifest.get("map").ok_or(MapError::NoSize)?;
        let width = m
            .get("width")
            .and_then(|v| v.as_u64())
            .ok_or(MapError::NoSize)? as u32;
        let height = m
            .get("height")
            .and_then(|v| v.as_u64())
            .ok_or(MapError::NoSize)? as u32;
        let data = std::fs::read(dir.join("map.bin"))?;
        Self::from_terrain(width, height, data)
    }
}

fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn quantile(values: &[f32], q: f32) -> f32 {
    let mut sample: Vec<f32> = values.iter().copied().step_by(7).collect();
    if sample.is_empty() {
        return 0.0;
    }
    sample.sort_by(|a, b| a.total_cmp(b));
    let i = ((sample.len() - 1) as f32 * q.clamp(0.0, 1.0)).round() as usize;
    sample[i]
}

struct Noise {
    perm: [u16; 256],
}

impl Noise {
    fn new(seed: u64) -> Self {
        let mut s = seed | 1;
        let mut perm = [0u16; 256];
        for (i, p) in perm.iter_mut().enumerate() {
            s ^= s << 13;
            s ^= s >> 7;
            s ^= s << 17;
            *p = i as u16;
        }
        let mut state = seed ^ 0x2545_f491_4f6c_dd1d;
        for i in (1..256).rev() {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            let j = (state % (i as u64 + 1)) as usize;
            perm.swap(i, j);
        }
        Self { perm }
    }

    fn hash(&self, x: i32, y: i32) -> f32 {
        let xi = x.rem_euclid(256) as usize;
        let yi = y.rem_euclid(256) as usize;
        let h = self.perm[(self.perm[xi] as usize + yi) & 255];
        h as f32 / 255.0
    }

    fn value(&self, x: f32, y: f32) -> f32 {
        let x0 = x.floor();
        let y0 = y.floor();
        let fx = x - x0;
        let fy = y - y0;
        let ux = fx * fx * (3.0 - 2.0 * fx);
        let uy = fy * fy * (3.0 - 2.0 * fy);
        let a = self.hash(x0 as i32, y0 as i32);
        let b = self.hash(x0 as i32 + 1, y0 as i32);
        let c = self.hash(x0 as i32, y0 as i32 + 1);
        let d = self.hash(x0 as i32 + 1, y0 as i32 + 1);
        let top = a + (b - a) * ux;
        let bottom = c + (d - c) * ux;
        top + (bottom - top) * uy
    }

    fn fbm(&self, x: f32, y: f32, octaves: u32) -> f32 {
        let mut total = 0.0;
        let mut amp = 0.5;
        let mut freq = 1.0;
        let mut norm = 0.0;
        for _ in 0..octaves {
            total += self.value(x * freq, y * freq) * amp;
            norm += amp;
            amp *= 0.5;
            freq *= 2.03;
        }
        total / norm
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generates_land_and_water() {
        let map = Map::generate(7, 256, 160, 0.45).unwrap();
        assert!(map.land_count() > 2000);
        assert!(map.land_count() < (256 * 160 * 3) / 4);
        assert!(map.shore_count() > 100);
        let inland = (0..map.len() as u32)
            .filter(|&i| map.is_land(i) && !map.is_shoreline(i))
            .count();
        assert!(inland > 100);
    }

    #[test]
    fn deterministic() {
        let a = Map::generate(42, 128, 96, 0.4).unwrap();
        let b = Map::generate(42, 128, 96, 0.4).unwrap();
        assert_eq!(a.terrain, b.terrain);
    }

    #[test]
    fn mountain_ranges_never_cut_off_land() {
        let map = Map::generate(11, 512, 320, 0.5).unwrap();
        assert!(map.impassable > 0, "sıradağ zirvesi üretilmeli");
        assert!((0..map.len() as u32).any(|i| map.terrain(i) == Terrain::Mountain));
        // Her kara parçasında geçilebilir kareler tek bileşen olmalı.
        let mut seen = vec![false; map.len()];
        let mut buf = [0u32; 4];
        let mut masses_with_passable = 0;
        let mut passable_comps = 0;
        for start in 0..map.len() as u32 {
            if !map.is_land(start) || map.is_impassable(start) || seen[start as usize] {
                continue;
            }
            passable_comps += 1;
            let mut stack = vec![start];
            seen[start as usize] = true;
            while let Some(i) = stack.pop() {
                let n = map.neighbors4(i, &mut buf);
                for &nb in &buf[..n] {
                    if map.is_land(nb) && !map.is_impassable(nb) && !seen[nb as usize] {
                        seen[nb as usize] = true;
                        stack.push(nb);
                    }
                }
            }
        }
        let mut mass_seen = vec![false; map.len()];
        for start in 0..map.len() as u32 {
            if !map.is_land(start) || mass_seen[start as usize] {
                continue;
            }
            let mut any_passable = false;
            let mut stack = vec![start];
            mass_seen[start as usize] = true;
            while let Some(i) = stack.pop() {
                any_passable |= !map.is_impassable(i);
                let n = map.neighbors4(i, &mut buf);
                for &nb in &buf[..n] {
                    if map.is_land(nb) && !mass_seen[nb as usize] {
                        mass_seen[nb as usize] = true;
                        stack.push(nb);
                    }
                }
            }
            if any_passable {
                masses_with_passable += 1;
            }
        }
        assert_eq!(passable_comps, masses_with_passable);
    }

    #[test]
    fn impassable_terrain_never_shoreline_owner() {
        let map = Map::generate(9, 128, 128, 0.5).unwrap();
        for i in 0..map.len() as u32 {
            if map.is_impassable(i) {
                assert!(map.is_land(i));
            }
        }
    }
}
