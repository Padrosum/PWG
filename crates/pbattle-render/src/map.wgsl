struct Cam {
    center: vec2<f32>,
    pixels_per_tile: f32,
    time: f32,
    viewport: vec2<f32>,
    map_size: vec2<f32>,
    palette: array<vec4<f32>, 32>,
};

@group(0) @binding(0) var<uniform> cam: Cam;
@group(0) @binding(1) var owner_tex: texture_2d<u32>;
@group(0) @binding(2) var terrain_tex: texture_2d<u32>;

const LAND: u32 = 0x80u;
const SHORE: u32 = 0x40u;
const OCEAN: u32 = 0x20u;
const MAG: u32 = 0x1fu;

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

fn texel(w: vec2<f32>) -> vec2<i32> {
    let m = vec2<i32>(i32(cam.map_size.x) - 1, i32(cam.map_size.y) - 1);
    return clamp(vec2<i32>(floor(w)), vec2<i32>(0), m);
}

fn terr(t: vec2<i32>) -> u32 {
    return textureLoad(terrain_tex, t, 0).r;
}

fn own(t: vec2<i32>) -> u32 {
    return textureLoad(owner_tex, t, 0).r;
}

/// OpenFront'un arazi paleti (render-settings.json varsayılanları).
/// sRGB (0-1) girdiyi doğrusal uzana çevirir; yüzey sRGB kodlamayı yapar.
fn srgb(c: vec3<f32>) -> vec3<f32> {
    return pow(c, vec3<f32>(2.2));
}

fn land_color(mag: f32) -> vec3<f32> {
    if (mag < 10.0) {
        let base = srgb(vec3<f32>(190.0, 220.0, 138.0) / 255.0);
        return base - vec3<f32>(0.0, 2.0 * mag / 255.0, 0.0);
    } else if (mag < 20.0) {
        let m = mag - 10.0;
        return srgb(vec3<f32>(200.0, 183.0, 138.0) / 255.0) + vec3<f32>(2.0 * m / 255.0) * 0.25;
    } else if (mag < 30.0) {
        let m = floor(mag / 2.0);
        return srgb(vec3<f32>(230.0, 230.0, 230.0) / 255.0) + vec3<f32>(m / 255.0) * 0.25;
    }
    return srgb(vec3<f32>(0.235, 0.235, 0.235));
}

@fragment
fn fs_main(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let world = cam.center + (pos.xy - cam.viewport * 0.5) / cam.pixels_per_tile;
    let t = texel(world);
    let bits = terr(t);
    let o = own(t);
    let mag = f32(bits & MAG);
    let is_land = (bits & LAND) != 0u;
    let block = hash2(vec2<u32>(t / 6)) - 0.5;
    let micro = hash2(vec2<u32>(t)) - 0.5;
    let h = (block * 0.7 + micro * 0.5) * smoothstep(0.35, 2.5, cam.pixels_per_tile);

    // Dört komşu: sınır, kıyı ve gölgelendirme için.
    let n0 = t + vec2<i32>(0, -1);
    let n1 = t + vec2<i32>(0, 1);
    let n2 = t + vec2<i32>(-1, 0);
    let n3 = t + vec2<i32>(1, 0);
    let b0 = terr(n0);
    let b1 = terr(n1);
    let b2 = terr(n2);
    let b3 = terr(n3);
    let near_water = ((b0 & LAND) == 0u) || ((b1 & LAND) == 0u) || ((b2 & LAND) == 0u) || ((b3 & LAND) == 0u);
    let near_land = ((b0 & LAND) != 0u) || ((b1 & LAND) != 0u) || ((b2 & LAND) != 0u) || ((b3 & LAND) != 0u);

    var col: vec3<f32>;

    if (!is_land) {
        let ocean = srgb(vec3<f32>(71.0, 133.0, 181.0) / 255.0);
        let depth = min(mag, 10.0);
        col = ocean - vec3<f32>(depth / 255.0);
        col *= 0.97 + h * 0.08;
        if ((bits & SHORE) != 0u) {
            col = ocean * 0.7 + vec3<f32>(0.30);
        }
        if (near_land) {
            col = mix(col, ocean * 0.7 + vec3<f32>(0.30), 0.5);
        }
    } else {
        col = land_color(mag);
        if ((bits & SHORE) != 0u) {
            col = srgb(vec3<f32>(204.0, 203.0, 158.0) / 255.0);
        }
        col *= 0.97 + h * 0.06;

        if (o != 0u) {
            let pc = cam.palette[min(o - 1u, 31u)].rgb;
            let lum = dot(col, vec3<f32>(0.3, 0.6, 0.1));
            col = pc * (0.60 + lum * 1.6);

            // Komşu sahiplik farkı → sınır çizgisi.
            let diff = (own(n0) != o) || (own(n1) != o) || (own(n2) != o) || (own(n3) != o);
            if (diff) {
                let strength = smoothstep(1.5, 8.0, cam.pixels_per_tile);
                col = mix(col, vec3<f32>(0.98), 0.55 * strength);
            }
            // Kıyıdaki ordu rengi kumsu görünsün.
            if (near_water) {
                col = mix(col, srgb(vec3<f32>(204.0, 203.0, 158.0) / 255.0), 0.35);
            }
        }
    }

    // Yakınlaşınca ince kare ızgarası.
    if (cam.pixels_per_tile > 16.0) {
        let f = abs(fract(world) - 0.5);
        let line = 1.0 - smoothstep(0.42, 0.5, max(f.x, f.y));
        let a = clamp((cam.pixels_per_tile - 16.0) / 20.0, 0.0, 0.28);
        col = mix(col, vec3<f32>(1.0), line * a);
    }

    // Ekran kenarlarında hafif karartma.
    let uv = pos.xy / cam.viewport;
    let v = smoothstep(0.0, 0.09, uv.x) * smoothstep(0.0, 0.09, 1.0 - uv.x)
        * smoothstep(0.0, 0.09, uv.y) * smoothstep(0.0, 0.09, 1.0 - uv.y);
    col *= 0.75 + 0.25 * v;

    return vec4<f32>(clamp(col, vec3<f32>(0.0), vec3<f32>(1.0)), 1.0);
}
