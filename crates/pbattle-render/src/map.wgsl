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

/// Kara rengi yüksekliğe göre: ova, yayla, dağ, kaya.
fn land_color(mag: f32) -> vec3<f32> {
    if (mag < 10.0) {
        return mix(lin(vec3<f32>(176.0, 186.0, 140.0)), lin(vec3<f32>(160.0, 168.0, 124.0)), mag / 10.0);
    } else if (mag < 20.0) {
        return mix(lin(vec3<f32>(178.0, 164.0, 128.0)), lin(vec3<f32>(160.0, 144.0, 112.0)), (mag - 10.0) / 10.0);
    } else if (mag < 31.0) {
        return mix(lin(vec3<f32>(196.0, 192.0, 182.0)), lin(vec3<f32>(228.0, 226.0, 220.0)), (mag - 20.0) / 11.0);
    }
    return lin(vec3<f32>(72.0, 70.0, 66.0));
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
            col = mix(col, lin(vec3<f32>(92.0, 120.0, 128.0)), 0.6);
        }
        col *= 1.0 + grain * 0.05 * detail;
    } else {
        col = land_color(mag);
        if ((bits & SHORE) != 0u) {
            col = mix(col, lin(vec3<f32>(206.0, 196.0, 160.0)), 0.6);
        }
        col *= 1.0 + grain * 0.08 * detail;

        if (o != NONE) {
            let pc = cam.palette[min(o, 31u)].rgb;
            let edge = (own(n0) != o) || (own(n1) != o) || (own(n2) != o) || (own(n3) != o);
            if (edge) {
                // Sınır: oyuncu renginin koyusu; imleçteki ülke açık tonla vurgulanır.
                col = pc * 0.45;
                if (o == cam.me) {
                    col = mix(pc, vec3<f32>(1.0), 0.8);
                } else if (o == cam.hover) {
                    col = mix(pc, vec3<f32>(1.0), 0.55);
                }
            } else {
                let lum = dot(col, vec3<f32>(0.3, 0.6, 0.1));
                col = mix(col, pc * (0.55 + lum), 0.72);
                if (o == cam.hover) {
                    col = mix(col, vec3<f32>(1.0), 0.10);
                }
            }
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
