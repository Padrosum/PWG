//! Deniz seyrüseferi: su/kara bileşenleri, kıyı uzaklığı, deniz A*'sı ve kıyı
//! yumuşatma.
//!
//! Bütün aramalar deterministiktir (öncelik kuyruğunda kare diziniyle bağ
//! kırılır, hash tablosu sırası kullanılmaz).

use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap, VecDeque};

use crate::Map;

/// Gezilebilir deniz sayılması için en az su karesi.
pub const MIN_NAVIGABLE_WATER: u32 = 64;

/// Haritanın önceden hesaplanmış deniz ve kara bağlantı bilgisi.
#[derive(Clone, Debug)]
pub struct SeaNav {
    width: u32,
    height: u32,
    /// Her kare için su bileşeni (`u32::MAX` = kara).
    water_comp: Vec<u32>,
    water_comp_size: Vec<u32>,
    /// Her kare için sahiplenilebilir kara bileşeni (`u32::MAX` = su/kaya).
    land_comp: Vec<u32>,
    land_comp_size: Vec<u32>,
    /// Karaya uzaklık (0 = kara, 1..=31 = su karesinin kıyıya BFS uzaklığı).
    dist_to_land: Vec<u8>,
    /// Gezilebilir suya komşu sahiplenilebilir kıyı kareleri.
    shore_tiles: Vec<u32>,
    /// Kaba ızgara (COARSE × COARSE hücre): hücredeki en derin su karesi
    /// (`u32::MAX` = su yok) ve derinliği. Bileşen gözetmez; kaba aramada
    /// temsilcinin bileşeni uymazsa hücre yerinde yeniden taranır.
    coarse_rep: Vec<u32>,
    coarse_depth: Vec<u8>,
    /// Hücre temsilcisinden komşu hücrenin temsilcisine, iki hücrenin
    /// kapladığı alan içinde su yolu var mı (bit i = `COARSE_DIRS[i]`).
    /// Yalnız aynı bileşenden bakılınca bitişik sayılmak yetmez: arada bir
    /// kıstak varsa ince arama büyük bir dolambaç ister.
    coarse_link: Vec<u8>,
}

const COARSE_DIRS: [(i32, i32, u32); 8] = [
    (1, 0, 10),
    (-1, 0, 10),
    (0, 1, 10),
    (0, -1, 10),
    (1, 1, 14),
    (1, -1, 14),
    (-1, 1, 14),
    (-1, -1, 14),
];

/// Kaba deniz aramasının hücre kenarı (kare).
const COARSE: u32 = 4;

impl SeaNav {
    pub fn build(map: &Map) -> Self {
        let len = map.len();
        let width = map.width();
        let height = map.height();

        let mut water_comp = vec![u32::MAX; len];
        let mut water_comp_size = Vec::new();
        let mut land_comp = vec![u32::MAX; len];
        let mut land_comp_size = Vec::new();
        let mut stack = Vec::new();
        let mut buf = [0u32; 4];

        for start in 0..len as u32 {
            if map.is_water(start) {
                if water_comp[start as usize] != u32::MAX {
                    continue;
                }
                let id = water_comp_size.len() as u32;
                let mut size = 0u32;
                water_comp[start as usize] = id;
                stack.push(start);
                while let Some(i) = stack.pop() {
                    size += 1;
                    let n = map.neighbors4(i, &mut buf);
                    for &nb in &buf[..n] {
                        if map.is_water(nb) && water_comp[nb as usize] == u32::MAX {
                            water_comp[nb as usize] = id;
                            stack.push(nb);
                        }
                    }
                }
                water_comp_size.push(size);
            } else if !map.is_impassable(start) && land_comp[start as usize] == u32::MAX {
                let id = land_comp_size.len() as u32;
                let mut size = 0u32;
                land_comp[start as usize] = id;
                stack.push(start);
                while let Some(i) = stack.pop() {
                    size += 1;
                    let n = map.neighbors4(i, &mut buf);
                    for &nb in &buf[..n] {
                        if map.is_land(nb)
                            && !map.is_impassable(nb)
                            && land_comp[nb as usize] == u32::MAX
                        {
                            land_comp[nb as usize] = id;
                            stack.push(nb);
                        }
                    }
                }
                land_comp_size.push(size);
            }
        }

        // Çok kaynaklı BFS: karaya uzaklık (kıyı yumuşatma ve açık deniz tercihi için).
        let mut dist_to_land = vec![u8::MAX; len];
        let mut queue = VecDeque::new();
        for i in 0..len as u32 {
            if map.is_land(i) {
                dist_to_land[i as usize] = 0;
                let n = map.neighbors4(i, &mut buf);
                if buf[..n].iter().any(|&nb| map.is_water(nb)) {
                    queue.push_back(i);
                }
            }
        }
        while let Some(i) = queue.pop_front() {
            let d = dist_to_land[i as usize];
            if d >= 31 {
                continue;
            }
            let next_d = d + 1;
            let n = map.neighbors4(i, &mut buf);
            for &nb in &buf[..n] {
                if map.is_water(nb) && dist_to_land[nb as usize] > next_d {
                    dist_to_land[nb as usize] = next_d;
                    queue.push_back(nb);
                }
            }
        }
        for d in &mut dist_to_land {
            if *d == u8::MAX {
                *d = 31;
            }
        }

        let mut shore_tiles = Vec::new();
        for i in 0..len as u32 {
            if !map.is_land(i) || map.is_impassable(i) || !map.is_shoreline(i) {
                continue;
            }
            let n = map.neighbors4(i, &mut buf);
            let navigable = buf[..n].iter().any(|&nb| {
                if !map.is_water(nb) {
                    return false;
                }
                if map.is_ocean(nb) {
                    return true;
                }
                let c = water_comp[nb as usize];
                c != u32::MAX && water_comp_size[c as usize] >= MIN_NAVIGABLE_WATER
            });
            if navigable {
                shore_tiles.push(i);
            }
        }

        let mut nav = Self {
            width,
            height,
            water_comp,
            water_comp_size,
            land_comp,
            land_comp_size,
            dist_to_land,
            shore_tiles,
            coarse_rep: Vec::new(),
            coarse_depth: Vec::new(),
            coarse_link: Vec::new(),
        };
        let cw = width.div_ceil(COARSE);
        let ch = height.div_ceil(COARSE);
        let mut reps = Vec::with_capacity((cw * ch) as usize);
        for cy in 0..ch {
            for cx in 0..cw {
                reps.push(nav.cell_rep(map, cx, cy, None));
            }
        }
        (nav.coarse_rep, nav.coarse_depth) = reps.into_iter().unzip();
        let mut links = vec![0u8; nav.coarse_rep.len()];
        for cy in 0..ch {
            for cx in 0..cw {
                let ci = (cy * cw + cx) as usize;
                let a = nav.coarse_rep[ci];
                if a == u32::MAX {
                    continue;
                }
                // Bağlantı simetrik: yalnız ileri yönler sınanır, karşı yön
                // aynı bitle işaretlenir (bit, karşı yönün biti).
                for (bit, back) in [(0usize, 1usize), (2, 3), (4, 7), (6, 5)] {
                    let (dx, dy, _) = COARSE_DIRS[bit];
                    let (nx, ny) = (cx as i32 + dx, cy as i32 + dy);
                    if nx < 0 || ny < 0 || nx >= cw as i32 || ny >= ch as i32 {
                        continue;
                    }
                    let ni = (ny as u32 * cw + nx as u32) as usize;
                    let b = nav.coarse_rep[ni];
                    if b != u32::MAX && nav.local_link(map, a, b) {
                        links[ci] |= 1 << bit;
                        links[ni] |= 1 << back;
                    }
                }
            }
        }
        nav.coarse_link = links;
        nav
    }

    /// İki kaba hücre temsilcisi, iki hücrenin kapladığı dikdörtgen içinde
    /// 4 komşulu su yoluyla bağlı mı (ince A*'nın hamle kuralıyla aynı).
    fn local_link(&self, map: &Map, a: u32, b: u32) -> bool {
        if self.water_comp[a as usize] != self.water_comp[b as usize] {
            return false;
        }
        let (ax, ay, bx, by) = (map.x(a), map.y(a), map.x(b), map.y(b));
        let x0 = (ax.min(bx) / COARSE) * COARSE;
        let y0 = (ay.min(by) / COARSE) * COARSE;
        let x1 = ((ax.max(bx) / COARSE + 1) * COARSE).min(self.width);
        let y1 = ((ay.max(by) / COARSE + 1) * COARSE).min(self.height);
        let w = (x1 - x0) as usize;
        let mut seen = [false; (2 * COARSE * 2 * COARSE) as usize];
        let mut stack = [0u32; (2 * COARSE * 2 * COARSE) as usize];
        let mut top = 0;
        let local = |t: u32| ((map.y(t) - y0) as usize) * w + (map.x(t) - x0) as usize;
        seen[local(a)] = true;
        stack[0] = a;
        top += 1;
        while top > 0 {
            top -= 1;
            let t = stack[top];
            if t == b {
                return true;
            }
            let (x, y) = (map.x(t), map.y(t));
            let near = [
                (x > x0).then(|| t - 1),
                (x + 1 < x1).then(|| t + 1),
                (y > y0).then(|| t - self.width),
                (y + 1 < y1).then(|| t + self.width),
            ];
            for n in near.into_iter().flatten() {
                let l = local(n);
                if !seen[l] && map.is_water(n) {
                    seen[l] = true;
                    stack[top] = n;
                    top += 1;
                }
            }
        }
        false
    }

    /// Kaba hücredeki en derin su karesi; `comp` verilirse yalnız o bileşen.
    /// Eşitlikte tarama sırasında ilk kare kazanır.
    fn cell_rep(&self, map: &Map, cx: u32, cy: u32, comp: Option<u32>) -> (u32, u8) {
        let (x0, y0) = (cx * COARSE, cy * COARSE);
        let (x1, y1) = (
            (x0 + COARSE).min(self.width),
            (y0 + COARSE).min(self.height),
        );
        let mut best_t = u32::MAX;
        let mut best_d = 0u8;
        for y in y0..y1 {
            for x in x0..x1 {
                let t = map.idx(x, y);
                let c = self.water_comp[t as usize];
                if c == u32::MAX || comp.is_some_and(|k| k != c) {
                    continue;
                }
                let d = self.dist_to_land[t as usize];
                if best_t == u32::MAX || d > best_d {
                    best_t = t;
                    best_d = d;
                }
            }
        }
        (best_t, best_d)
    }

    pub fn water_component(&self, tile: u32) -> Option<u32> {
        let c = *self.water_comp.get(tile as usize)?;
        (c != u32::MAX).then_some(c)
    }

    pub fn water_component_size(&self, comp: u32) -> u32 {
        self.water_comp_size
            .get(comp as usize)
            .copied()
            .unwrap_or(0)
    }

    pub fn land_component(&self, tile: u32) -> Option<u32> {
        let c = *self.land_comp.get(tile as usize)?;
        (c != u32::MAX).then_some(c)
    }

    pub fn land_component_size(&self, comp: u32) -> u32 {
        self.land_comp_size.get(comp as usize).copied().unwrap_or(0)
    }

    pub fn land_component_count(&self) -> usize {
        self.land_comp_size.len()
    }

    pub fn same_water(&self, a: u32, b: u32) -> bool {
        match (self.water_component(a), self.water_component(b)) {
            (Some(ca), Some(cb)) => ca == cb,
            _ => false,
        }
    }

    pub fn same_land(&self, a: u32, b: u32) -> bool {
        match (self.land_component(a), self.land_component(b)) {
            (Some(ca), Some(cb)) => ca == cb,
            _ => false,
        }
    }

    pub fn dist_to_land(&self, tile: u32) -> u8 {
        self.dist_to_land.get(tile as usize).copied().unwrap_or(0)
    }

    /// Gezilebilir suya bakan tüm sahiplenilebilir kıyı kareleri.
    pub fn shore_tiles(&self) -> &[u32] {
        &self.shore_tiles
    }

    /// Bir kıyı karesine bitişik okyanus (`OCEAN_BIT`) karesi varsa döndürür.
    pub fn adjacent_ocean(&self, map: &Map, land_tile: u32) -> Option<u32> {
        let mut buf = [0u32; 4];
        let n = map.neighbors4(land_tile, &mut buf);
        buf[..n]
            .iter()
            .copied()
            .filter(|&nb| map.is_water(nb) && map.is_ocean(nb))
            .max_by_key(|&nb| (self.dist_to_land(nb), Reverse(nb)))
    }

    /// Küçük iç göletler hariç gemilerin seyredebileceği su karesi mi.
    pub fn is_navigable_water(&self, map: &Map, tile: u32) -> bool {
        if !map.is_water(tile) {
            return false;
        }
        if map.is_ocean(tile) {
            return true;
        }
        self.water_component(tile)
            .is_some_and(|c| self.water_component_size(c) >= MIN_NAVIGABLE_WATER)
    }

    /// Bir kıyı karesine bitişik, gezilebilir en derin su karesini bulur.
    pub fn adjacent_water(&self, map: &Map, land_tile: u32) -> Option<u32> {
        let mut buf = [0u32; 4];
        let n = map.neighbors4(land_tile, &mut buf);
        buf[..n]
            .iter()
            .copied()
            .filter(|&nb| self.is_navigable_water(map, nb))
            .max_by_key(|&nb| (self.dist_to_land(nb), Reverse(nb)))
    }

    /// Belirli bir su bileşeninde, kıyı karesine bitişik su karesini bulur.
    pub fn adjacent_water_in(&self, map: &Map, land_tile: u32, comp: u32) -> Option<u32> {
        let mut buf = [0u32; 4];
        let n = map.neighbors4(land_tile, &mut buf);
        buf[..n]
            .iter()
            .copied()
            .filter(|&nb| {
                self.water_component(nb) == Some(comp) && self.is_navigable_water(map, nb)
            })
            .max_by_key(|&nb| (self.dist_to_land(nb), Reverse(nb)))
    }

    /// Verilen karenin yakınındaki en yakın gezilebilir su karesini bulur.
    pub fn nearest_navigable_water(&self, map: &Map, start: u32, max_radius: u32) -> Option<u32> {
        if self.is_navigable_water(map, start) {
            return Some(start);
        }
        let sx = map.x(start) as i32;
        let sy = map.y(start) as i32;
        let r = max_radius as i32;
        let mut best: Option<(i32, u32)> = None;
        for dy in -r..=r {
            let y = sy + dy;
            if y < 0 || y >= self.height as i32 {
                continue;
            }
            for dx in -r..=r {
                let x = sx + dx;
                if x < 0 || x >= self.width as i32 {
                    continue;
                }
                let d2 = dx * dx + dy * dy;
                if d2 > r * r {
                    continue;
                }
                let t = map.idx(x as u32, y as u32);
                if self.is_navigable_water(map, t) && best.is_none_or(|(bd, bt)| (d2, t) < (bd, bt))
                {
                    best = Some((d2, t));
                }
            }
        }
        best.map(|(_, t)| t)
    }

    /// Verilen kara/su karesi çevresinde `(kıyı_kara, komşu_su)` çiftini bulur.
    pub fn nearest_shore(
        &self,
        map: &Map,
        center: u32,
        water_comp: Option<u32>,
        max_radius: u32,
    ) -> Option<(u32, u32)> {
        let sx = map.x(center) as i32;
        let sy = map.y(center) as i32;
        let r = max_radius as i32;
        let mut best: Option<(i32, u32, u32)> = None;
        for dy in -r..=r {
            let y = sy + dy;
            if y < 0 || y >= self.height as i32 {
                continue;
            }
            for dx in -r..=r {
                let x = sx + dx;
                if x < 0 || x >= self.width as i32 {
                    continue;
                }
                let d2 = dx * dx + dy * dy;
                if d2 > r * r {
                    continue;
                }
                let t = map.idx(x as u32, y as u32);
                if !map.is_land(t) || map.is_impassable(t) || !map.is_shoreline(t) {
                    continue;
                }
                let water = match water_comp {
                    Some(c) => self.adjacent_water_in(map, t, c),
                    None => self.adjacent_water(map, t),
                };
                if let Some(w) = water
                    && best.is_none_or(|(bd, bt, _)| (d2, t) < (bd, bt))
                {
                    best = Some((d2, t, w));
                }
            }
        }
        best.map(|(_, shore, water)| (shore, water))
    }

    /// İki su karesi arasında kıyıdan uzak duran, yumuşatılmış deniz rotası bulur.
    /// Bileşenler farklıysa arama yapmadan hemen `None` döner.
    pub fn find_path(&self, map: &Map, start: u32, goal: u32) -> Option<Vec<u32>> {
        if !self.is_navigable_water(map, start) || !self.is_navigable_water(map, goal) {
            return None;
        }
        if !self.same_water(start, goal) {
            return None;
        }
        if start == goal {
            return Some(vec![start]);
        }
        // Açık denizde doğrudan görüş hattı varsa A*'ya gerek yok.
        if self.water_line_clear(map, start, goal, true) {
            return Some(vec![start, goal]);
        }

        let cheb = map
            .x(start)
            .abs_diff(map.x(goal))
            .max(map.y(start).abs_diff(map.y(goal)));
        let raw = if cheb > 110 && map.len() > 200_000 {
            self.find_coarse_then_fine(map, start, goal)
                .or_else(|| self.astar_fine(map, start, goal, 90_000))
        } else {
            self.astar_fine(map, start, goal, 90_000)
        }?;

        Some(self.smooth_path(map, &raw))
    }

    /// Büyük haritalarda önce 4×4 kaba ızgarada A* arar, sonra parçaları ince
    /// görüş hattı veya kısa A* ile birleştirir.
    fn find_coarse_then_fine(&self, map: &Map, start: u32, goal: u32) -> Option<Vec<u32>> {
        const STEP: u32 = COARSE;
        let comp = self.water_component(start)?;
        let cw = self.width.div_ceil(STEP);
        let ch = self.height.div_ceil(STEP);

        // Her kaba hücre için bu bileşendeki en derin su karesi. Önceden
        // hesaplanmış temsilci bu bileşendeyse aynı kare olur (bkz.
        // `cell_rep`); değilse hücrenin 16 karesi yeniden taranır.
        let mut rep = self.coarse_rep.clone();
        let mut rep_depth = self.coarse_depth.clone();
        // Temsilcisi yeniden seçilen hücrelerin bağlantısı yerinde sınanır.
        let mut own = vec![false; rep.len()];
        for ci in 0..rep.len() {
            let t = rep[ci];
            if t != u32::MAX && self.water_comp[t as usize] != comp {
                let (cx, cy) = (ci as u32 % cw, ci as u32 / cw);
                (rep[ci], rep_depth[ci]) = self.cell_rep(map, cx, cy, Some(comp));
                own[ci] = true;
            }
        }
        let clen = rep.len();

        let sc = ((map.y(start) / STEP) * cw + (map.x(start) / STEP)) as usize;
        let gc = ((map.y(goal) / STEP) * cw + (map.x(goal) / STEP)) as usize;
        if rep[sc] == u32::MAX || rep[gc] == u32::MAX {
            return None;
        }
        let gx = (gc as u32 % cw) as i32;
        let gy = (gc as u32 / cw) as i32;

        let mut g_score = vec![u32::MAX; clen];
        let mut came_from = vec![u32::MAX; clen];
        let mut open: BinaryHeap<Reverse<(u32, u32, usize)>> = BinaryHeap::new();
        g_score[sc] = 0;
        let h0 = octile((sc as u32 % cw) as i32, (sc as u32 / cw) as i32, gx, gy);
        open.push(Reverse((h0, h0, sc)));

        let mut found = false;
        while let Some(Reverse((f, h, cur))) = open.pop() {
            if cur == gc {
                found = true;
                break;
            }
            if f.saturating_sub(h) > g_score[cur] {
                continue;
            }
            let cx = (cur as u32 % cw) as i32;
            let cy = (cur as u32 / cw) as i32;
            let cur_g = g_score[cur];
            for (bit, &(dx, dy, step_cost)) in COARSE_DIRS.iter().enumerate() {
                let nx = cx + dx;
                let ny = cy + dy;
                if nx < 0 || ny < 0 || nx >= cw as i32 || ny >= ch as i32 {
                    continue;
                }
                let ni = (ny as u32 * cw + nx as u32) as usize;
                if rep[ni] == u32::MAX {
                    continue;
                }
                let linked = if own[cur] || own[ni] {
                    self.local_link(map, rep[cur], rep[ni])
                } else {
                    self.coarse_link[cur] & (1 << bit) != 0
                };
                if !linked {
                    continue;
                }
                let coast_pen = match rep_depth[ni] {
                    0..=1 => 14,
                    2 => 5,
                    3 => 2,
                    _ => 0,
                };
                let ng = cur_g + step_cost + coast_pen;
                if ng < g_score[ni] {
                    g_score[ni] = ng;
                    came_from[ni] = cur as u32;
                    let nh = octile(nx, ny, gx, gy);
                    open.push(Reverse((ng + nh, nh, ni)));
                }
            }
        }
        if !found {
            return None;
        }

        let mut coarse_pts = Vec::new();
        let mut c = gc;
        while c != sc {
            coarse_pts.push(rep[c]);
            c = came_from[c] as usize;
        }
        coarse_pts.push(start);
        coarse_pts.reverse();
        if let Some(last) = coarse_pts.last_mut() {
            *last = goal;
        }

        // Kaba noktaları gerçek su bağlantısıyla doğrula; kopuk parça varsa ince A* ile bağla.
        let mut out = vec![start];
        for pair in coarse_pts.windows(2) {
            let a = pair[0];
            let b = pair[1];
            if a == b {
                continue;
            }
            if self.water_line_clear(map, a, b, false) {
                out.push(b);
            } else {
                let seg = self.astar_fine(map, a, b, 12_000)?;
                out.extend_from_slice(&seg[1..]);
            }
        }
        Some(out)
    }

    fn astar_fine(
        &self,
        map: &Map,
        start: u32,
        goal: u32,
        max_expansions: usize,
    ) -> Option<Vec<u32>> {
        let sx = map.x(start) as i32;
        let sy = map.y(start) as i32;
        let gx = map.x(goal) as i32;
        let gy = map.y(goal) as i32;
        let w = self.width as i32;
        let h = self.height as i32;

        let mut g_score: HashMap<u32, u32> = HashMap::with_capacity(1024);
        let mut came_from: HashMap<u32, u32> = HashMap::with_capacity(1024);
        let mut open: BinaryHeap<Reverse<(u32, u32, u32)>> = BinaryHeap::new();

        g_score.insert(start, 0);
        let h0 = weighted_octile(sx, sy, gx, gy);
        open.push(Reverse((h0, h0, start)));

        const DIRS: [(i32, i32, u32); 8] = [
            (1, 0, 10),
            (-1, 0, 10),
            (0, 1, 10),
            (0, -1, 10),
            (1, 1, 14),
            (1, -1, 14),
            (-1, 1, 14),
            (-1, -1, 14),
        ];

        let mut expanded = 0usize;
        while let Some(Reverse((_, _, cur))) = open.pop() {
            if cur == goal {
                let mut path = Vec::new();
                let mut t = goal;
                path.push(t);
                while let Some(&prev) = came_from.get(&t) {
                    path.push(prev);
                    t = prev;
                    if t == start {
                        break;
                    }
                }
                path.reverse();
                return Some(path);
            }
            expanded += 1;
            if expanded > max_expansions {
                return None;
            }
            let cur_g = g_score[&cur];
            let cx = map.x(cur) as i32;
            let cy = map.y(cur) as i32;

            for &(dx, dy, step_cost) in &DIRS {
                let nx = cx + dx;
                let ny = cy + dy;
                if nx < 0 || ny < 0 || nx >= w || ny >= h {
                    continue;
                }
                let nt = map.idx(nx as u32, ny as u32);
                if !map.is_water(nt) {
                    continue;
                }
                // Çapraz hamlede iki dikey/yatay komşu da su olmalı (kıyı köşesini kesme).
                if dx != 0 && dy != 0 {
                    let a = map.idx(nx as u32, cy as u32);
                    let b = map.idx(cx as u32, ny as u32);
                    if !map.is_water(a) || !map.is_water(b) {
                        continue;
                    }
                }

                // Başlangıç ve varış yakını hariç kıyıya sürtünmeyi pahalılaştır.
                let near_end = (nx - sx).abs() + (ny - sy).abs() <= 4
                    || (nx - gx).abs() + (ny - gy).abs() <= 4;
                let coast_pen = if near_end {
                    0
                } else {
                    match self.dist_to_land[nt as usize] {
                        0..=1 => 18,
                        2 => 6,
                        3 => 2,
                        _ => 0,
                    }
                };
                let ng = cur_g + step_cost + coast_pen;
                if g_score.get(&nt).is_none_or(|&old| ng < old) {
                    g_score.insert(nt, ng);
                    came_from.insert(nt, cur);
                    let nh = weighted_octile(nx, ny, gx, gy);
                    open.push(Reverse((ng + nh, nh, nt)));
                }
            }
        }
        None
    }

    /// Kıyı yumuşatma: gereksiz zikzakları görüş hattı (string pulling) ile temizler.
    fn smooth_path(&self, map: &Map, raw: &[u32]) -> Vec<u32> {
        if raw.len() <= 2 {
            return raw.to_vec();
        }
        let mut out = Vec::with_capacity(raw.len() / 4 + 2);
        out.push(raw[0]);
        let mut i = 0;
        let last = raw.len() - 1;
        while i < last {
            let max_j = (i + 96).min(last);
            let mut best = i + 1;
            for j in (i + 2..=max_j).rev() {
                let offshore = i > 2 && j + 2 < last;
                if self.water_line_clear(map, raw[i], raw[j], offshore) {
                    best = j;
                    break;
                }
            }
            out.push(raw[best]);
            i = best;
        }
        out
    }

    /// İki su karesi arasındaki çizginin tamamı sudan geçiyor mu (supercover kontrolü).
    /// `keep_margin` doğruysa iç noktalar kıyıdan en az 2 kare açıkta kalır.
    pub fn water_line_clear(&self, map: &Map, a: u32, b: u32, keep_margin: bool) -> bool {
        let mut x0 = map.x(a) as i32;
        let mut y0 = map.y(a) as i32;
        let x1 = map.x(b) as i32;
        let y1 = map.y(b) as i32;
        let dx = (x1 - x0).abs();
        let dy = (y1 - y0).abs();
        let sx = if x0 < x1 { 1 } else { -1 };
        let sy = if y0 < y1 { 1 } else { -1 };
        let mut err = dx - dy;
        let total = dx.max(dy);
        let mut step = 0;

        while x0 != x1 || y0 != y1 {
            let e2 = err * 2;
            let step_x = e2 > -dy;
            let step_y = e2 < dx;
            let nx = if step_x { x0 + sx } else { x0 };
            let ny = if step_y { y0 + sy } else { y0 };
            // Çapraz geçişte her iki ortogonal komşu da su olmalı.
            if step_x && step_y {
                let c1 = map.idx(nx as u32, y0 as u32);
                let c2 = map.idx(x0 as u32, ny as u32);
                if !map.is_water(c1) || !map.is_water(c2) {
                    return false;
                }
            }
            if step_x {
                err -= dy;
                x0 = nx;
            }
            if step_y {
                err += dx;
                y0 = ny;
            }
            step += 1;
            let t = map.idx(x0 as u32, y0 as u32);
            if !map.is_water(t) {
                return false;
            }
            if keep_margin && step > 2 && step + 2 < total && self.dist_to_land[t as usize] < 2 {
                return false;
            }
        }
        true
    }
}

fn octile(x0: i32, y0: i32, x1: i32, y1: i32) -> u32 {
    let dx = (x0 - x1).unsigned_abs();
    let dy = (y0 - y1).unsigned_abs();
    let (mn, mx) = if dx < dy { (dx, dy) } else { (dy, dx) };
    mx * 10 + mn * 4
}

fn weighted_octile(x0: i32, y0: i32, x1: i32, y1: i32) -> u32 {
    // 1.15× hafif ağırlık açık denizde aramayı birkaç kat hızlandırır.
    (octile(x0, y0, x1, y1) * 23) / 20
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{LAND_BIT, OCEAN_BIT};

    #[test]
    fn water_components_and_astar_route_around_peninsula() {
        // 64×48 harita: ortada kuzeyden güneye uzanan bir yarımada, güneyde açık boğaz.
        let w = 64u32;
        let h = 48u32;
        let mut data = vec![OCEAN_BIT; (w * h) as usize];
        for y in 4..34 {
            for x in 28..36 {
                data[(y * w + x) as usize] = LAND_BIT | 5;
            }
        }
        let map = Map::from_terrain(w, h, data).unwrap();
        let nav = map.sea_nav();

        let start = map.idx(12, 16);
        let goal = map.idx(52, 16);
        assert!(nav.same_water(start, goal));
        assert!(!nav.water_line_clear(&map, start, goal, false));

        let path = nav
            .find_path(&map, start, goal)
            .expect("deniz rotası bulunmalı");
        assert_eq!(*path.first().unwrap(), start);
        assert_eq!(*path.last().unwrap(), goal);
        // Yumuşatılmış rota tüm segmentlerde sudan geçmeli ve çok az ara nokta içermeli.
        assert!(
            path.len() < 16,
            "yumuşatılmış rota kısa olmalı: {}",
            path.len()
        );
        for pair in path.windows(2) {
            assert!(
                nav.water_line_clear(&map, pair[0], pair[1], false),
                "rota karayı kesmemeli"
            );
        }
    }

    #[test]
    fn disconnected_lakes_fail_component_check_immediately() {
        // Tamamı kara, içinde iki ayrı göl.
        let w = 48u32;
        let h = 32u32;
        let mut data = vec![LAND_BIT | 5; (w * h) as usize];
        for y in 4..18 {
            for x in 4..16 {
                data[(y * w + x) as usize] = OCEAN_BIT;
            }
            for x in 30..44 {
                data[(y * w + x) as usize] = OCEAN_BIT;
            }
        }
        let map = Map::from_terrain(w, h, data).unwrap();
        let nav = map.sea_nav();
        let a = map.idx(10, 10);
        let b = map.idx(36, 10);
        assert!(!nav.same_water(a, b));
        assert!(nav.find_path(&map, a, b).is_none());
    }

    #[test]
    fn pathfinding_is_deterministic_on_generated_map() {
        let map = Map::generate(42, 256, 160, 0.42).unwrap();
        let nav = map.sea_nav();
        let start = nav
            .nearest_navigable_water(&map, map.idx(10, 10), 20)
            .unwrap();
        let goal = nav
            .nearest_navigable_water(&map, map.idx(245, 150), 20)
            .unwrap();
        let p1 = nav.find_path(&map, start, goal).unwrap();
        let p2 = nav.find_path(&map, start, goal).unwrap();
        assert_eq!(p1, p2);
    }

    #[test]
    fn coarse_to_fine_route_works_on_large_map() {
        let map = Map::generate(2026, 640, 400, 0.42).unwrap();
        let nav = map.sea_nav();
        let start = nav
            .nearest_navigable_water(&map, map.idx(12, 12), 20)
            .unwrap();
        let goal = nav
            .nearest_navigable_water(&map, map.idx(628, 388), 20)
            .unwrap();
        let path = nav
            .find_path(&map, start, goal)
            .expect("büyük haritada deniz rotası bulunmalı");
        assert_eq!(*path.first().unwrap(), start);
        assert_eq!(*path.last().unwrap(), goal);
        for pair in path.windows(2) {
            assert!(
                nav.water_line_clear(&map, pair[0], pair[1], false),
                "kaba-ince rota karayı kesmemeli"
            );
        }
    }
}
