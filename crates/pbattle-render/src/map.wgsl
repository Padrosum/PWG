struct Cam {
    center: vec2<f32>,
    pixels_per_tile: f32,
    time: f32,
    viewport: vec2<f32>,
    map_size: vec2<f32>,
    hover: u32,
    me: u32,
    _pad: vec2<u32>,
    palette: array<vec4<f32>, 32>,
};

@group(0) @binding(0) var<uniform> cam: Cam;
@group(0) @binding(1) var owner_tex: texture_2d<u32>;
@group(0) @binding(2) var terrain_tex: texture_2d<u32>;

const LAND: u32 = 0x80u;
const SHORE: u32 = 0x40u;
const OCEAN: u32 = 0x20u;
const MAG: u32 = 0x1fu;
const NONE: u32 = 0xffffu;

@vertex
fn vs_main(@builtin(vertex_index) vi: u32) -> @builtin(position) vec4<f32> {
    var p = array<vec2<f32>, 3>(
        vec2<f32>(-1.0, -1.0),
        vec2<f32>(3.0, -1.0),
        vec2<f32>(-1.0, 3.0),
    );
    return vec4<f32>(p[vi], 0.0, 1.0);
}

fn hash2(p: vec2<u32>) -> f32 {
    var h = p.x * 374761393u + p.y * 668265263u;
    h = (h ^ (h >> 13u)) * 1274126177u;
    return f32(h & 0xffffu) / 65535.0;
}

fn inside(t: vec2<i32>) -> bool {
    return t.x >= 0 && t.y >= 0 && t.x < i32(cam.map_size.x) && t.y < i32(cam.map_size.y);
}

fn clamp_tile(t: vec2<i32>) -> vec2<i32> {
    let m = vec2<i32>(i32(cam.map_size.x) - 1, i32(cam.map_size.y) - 1);
    return clamp(t, vec2<i32>(0), m);
}

fn terr(t: vec2<i32>) -> u32 {
    return textureLoad(terrain_tex, clamp_tile(t), 0).r;
}

fn own(t: vec2<i32>) -> u32 {
    return textureLoad(owner_tex, clamp_tile(t), 0).r;
}

fn lin(c: vec3<f32>) -> vec3<f32> {
    return pow(c / 255.0, vec3<f32>(2.2));
}

/// Kara rengi yüksekliğe göre: ova adaçayı, yayla toprak, dağ taş grisi.
/// Kabartma gölgesi ayrıca çarpılır; buradaki renk yalnızca kuşak rengidir.
fn land_color(mag: f32) -> vec3<f32> {
    if (mag < 10.0) {
        return mix(lin(vec3<f32>(170.0, 178.0, 138.0)), lin(vec3<f32>(160.0, 164.0, 124.0)), mag / 10.0);
    } else if (mag < 20.0) {
        return mix(lin(vec3<f32>(182.0, 166.0, 128.0)), lin(vec3<f32>(166.0, 146.0, 110.0)), (mag - 10.0) / 10.0);
    } else if (mag < 31.0) {
        return mix(lin(vec3<f32>(142.0, 130.0, 116.0)), lin(vec3<f32>(176.0, 168.0, 158.0)), (mag - 20.0) / 11.0);
    }
    return lin(vec3<f32>(214.0, 208.0, 198.0));
}

/// Kabartma için yükseklik: su 0, kara yüksekliği, zirve biraz daha dik.
fn height_at(t: vec2<i32>) -> f32 {
    let b = terr(t);
    if ((b & LAND) == 0u) {
        return 0.0;
    }
    let m = f32(b & MAG);
    if (m >= 31.0) {
        return 38.0;
    }
    return m;
}

fn slope_at(t: vec2<i32>) -> vec2<f32> {
    let dx = height_at(t + vec2<i32>(1, 0)) - height_at(t - vec2<i32>(1, 0));
    let dy = height_at(t + vec2<i32>(0, 1)) - height_at(t - vec2<i32>(0, 1));
    return vec2<f32>(dx, dy) * 0.5;
}

/// Kuzeybatıdan ışıkla kabartma gölgesi (1 = düz). Eğim, dört kare
/// merkezinden çift doğrusal karıştırılır; yakınlaşınca basamak görünmez.
fn hillshade(world: vec2<f32>) -> f32 {
    let p = world - 0.5;
    let b = vec2<i32>(floor(p));
    let f = fract(p);
    let g00 = slope_at(b);
    let g10 = slope_at(b + vec2<i32>(1, 0));
    let g01 = slope_at(b + vec2<i32>(0, 1));
    let g11 = slope_at(b + vec2<i32>(1, 1));
    let g = mix(mix(g00, g10, f.x), mix(g01, g11, f.x), f.y);
    let n = normalize(vec3<f32>(-g.x * 0.22, -g.y * 0.22, 1.0));
    let l = normalize(vec3<f32>(-0.6, -0.8, 1.1));
    let flat_l = l.z;
    return clamp(dot(n, l) / flat_l, 0.45, 1.35);
}

fn band(t: vec2<i32>) -> i32 {
    let b = terr(t);
    if ((b & LAND) == 0u) {
        return -1;
    }
    return i32(min(b & MAG, 30u)) / 10;
}

@fragment
fn fs_main(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let world = cam.center + (pos.xy - cam.viewport * 0.5) / cam.pixels_per_tile;
    let t = vec2<i32>(floor(world));
    let deep = lin(vec3<f32>(24.0, 38.0, 52.0));
    if (!inside(t)) {
        return vec4<f32>(pow(deep * 0.8, vec3<f32>(1.0 / 2.2)), 1.0);
    }

    let bits = terr(t);
    let o = own(t);
    let mag = f32(bits & MAG);
    let grain = (hash2(vec2<u32>(t / 5)) - 0.5) * 0.6 + (hash2(vec2<u32>(t)) - 0.5) * 0.4;
    let detail = smoothstep(0.4, 3.0, cam.pixels_per_tile);

    let n0 = t + vec2<i32>(0, -1);
    let n1 = t + vec2<i32>(0, 1);
    let n2 = t + vec2<i32>(-1, 0);
    let n3 = t + vec2<i32>(1, 0);

    var col: vec3<f32>;
    if ((bits & LAND) == 0u) {
        let shallow = lin(vec3<f32>(46.0, 74.0, 92.0));
        col = mix(shallow, deep, clamp(mag / 14.0, 0.0, 1.0));
        if ((bits & OCEAN) == 0u) {
            // Küçük iç göller biraz daha açık tonla gezilebilir denizden ayrılır.
            col = mix(col, lin(vec3<f32>(62.0, 92.0, 108.0)), 0.45);
        }
        if ((terr(n0) & LAND) != 0u || (terr(n1) & LAND) != 0u || (terr(n2) & LAND) != 0u || (terr(n3) & LAND) != 0u) {
            col = mix(col, lin(vec3<f32>(84.0, 110.0, 120.0)), 0.35);
        }
        col *= 1.0 + grain * 0.05 * detail;
    } else {
        col = land_color(mag);
        let peak = mag >= 31.0;
        if (peak) {
            // Zirve: açık kaya üstüne yamaç taraması (haşür). Uzaktan açık
            // bir sırt, yakından taranmış kaya; delik ya da göl gibi okunmaz.
            let h = fract((world.x - world.y) * 1.6);
            col *= 1.0 - 0.30 * smoothstep(0.50, 0.58, h) * (1.0 - smoothstep(0.86, 0.94, h)) * detail;
        }
        if ((bits & SHORE) != 0u && !peak) {
            col = mix(col, lin(vec3<f32>(198.0, 190.0, 158.0)), 0.45);
        }
        col *= 1.0 + grain * 0.06 * detail;

        if (o != NONE) {
            let pc = cam.palette[min(o, 31u)].rgb;
            let edge = (own(n0) != o) || (own(n1) != o) || (own(n2) != o) || (own(n3) != o);
            if (edge) {
                // Sınır: oyuncu renginin koyusu; imleçteki ülke açık tonla vurgulanır.
                col = pc * 0.45;
                if (o == cam.me) {
                    col = mix(pc, vec3<f32>(0.96, 0.94, 0.90), 0.8);
                } else if (o == cam.hover) {
                    col = mix(pc, vec3<f32>(0.96, 0.94, 0.90), 0.55);
                }
            } else {
                // Ülke rengi araziyi örter ama kuşak tonunu taşır; kabartma
                // aşağıda yine çarpılır, böylece dağlar ülke içinde de okunur.
                let lum = dot(col, vec3<f32>(0.3, 0.6, 0.1));
                col = mix(col, pc * (0.6 + lum * 0.8), 0.68);
                if (o == cam.hover) {
                    col = mix(col, vec3<f32>(0.96, 0.94, 0.90), 0.10);
                }
            }
        }

        // Kabartma gölgesi: ova düz kalır, sırtların güneydoğusu kararır.
        col *= mix(1.0, hillshade(world), 0.85);

        // Eş yükselti çizgileri: ova/yayla/dağ kuşak sınırları, yaklaşınca.
        let topo = smoothstep(2.5, 6.0, cam.pixels_per_tile);
        if (topo > 0.0) {
            let me_band = band(t);
            let f = fract(world);
            let w = clamp(1.2 / cam.pixels_per_tile, 0.04, 0.2);
            var line = 0.0;
            if (band(n2) >= 0 && band(n2) < me_band && f.x < w) { line = 1.0; }
            if (band(n3) >= 0 && band(n3) < me_band && f.x > 1.0 - w) { line = 1.0; }
            if (band(n0) >= 0 && band(n0) < me_band && f.y < w) { line = 1.0; }
            if (band(n1) >= 0 && band(n1) < me_band && f.y > 1.0 - w) { line = 1.0; }
            col *= 1.0 - line * 0.28 * topo;
        }
    }

    // Yakınlaşınca ince kare ızgarası.
    if (cam.pixels_per_tile > 14.0) {
        let f = abs(fract(world) - 0.5);
        let line = smoothstep(0.46, 0.5, max(f.x, f.y));
        col *= 1.0 - line * clamp((cam.pixels_per_tile - 14.0) / 30.0, 0.0, 0.18);
    }

    return vec4<f32>(pow(clamp(col, vec3<f32>(0.0), vec3<f32>(1.0)), vec3<f32>(1.0 / 2.2)), 1.0);
}
