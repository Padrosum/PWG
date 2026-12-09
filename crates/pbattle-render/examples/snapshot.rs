//! Geliştirme aracı: pencere açmadan haritayı ekran dışında çizip PNG yazar.
//!
//! `cargo run -p pbattle-render --example snapshot -- <çıktı-klasörü> [tohum] [tick]`
//!
//! Üç görüntü üretir: bütün harita, bir dağ kütlesine yakın plan ve çok yakın
//! plan. Gölgelendirici değişikliklerini oyunu açmadan görmek içindir.

use glam::Vec2;
use pbattle_core::{Game, Rules};
use pbattle_map::{Map, Terrain};
use pbattle_render::{Camera, MapRenderer, wgpu};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let out = std::path::PathBuf::from(args.get(1).cloned().unwrap_or_else(|| "snap".into()));
    let seed: u64 = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(2026);
    let ticks: u32 = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(900);
    std::fs::create_dir_all(&out).unwrap();

    let instance = wgpu::Instance::default();
    let adapter =
        pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default()))
            .expect("GPU bağdaştırıcısı yok");
    let (device, queue) =
        pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default()))
            .expect("aygıt açılamadı");

    let map = Map::generate(seed, 2048, 1280, 0.45).unwrap();
    let mut game = Game::new(map, "Komutan".into(), 9, 6, Rules::default(), seed);
    let start = game.random_land_tile();
    game.spawn_human(start).unwrap();
    for _ in 0..ticks {
        game.tick();
        pbattle_ai::think(&mut game);
    }

    let mut r = MapRenderer::new(&device, &queue);
    r.set_map(&game.map);
    let colors: Vec<u32> = game.players().iter().map(|p| p.color).collect();
    r.set_palette(&colors);
    r.upload_owners(game.owner_list());
    r.upload_changes(game.change_stamps());
    r.tick_stamp = pbattle_core::Game::stamp(game.tick) as f32 + 0.5;

    // En yoğun dağ bölgesini bul (64'lük hücrelerde dağ karesi sayısı).
    let m = &game.map;
    let cell = 64u32;
    let (cw, ch) = (m.width() / cell, m.height() / cell);
    let mut best = (0u32, Vec2::ZERO);
    for cy in 0..ch {
        for cx in 0..cw {
            let mut n = 0;
            for y in (cy * cell..(cy + 1) * cell).step_by(2) {
                for x in (cx * cell..(cx + 1) * cell).step_by(2) {
                    let t = m.terrain(m.idx(x, y));
                    if t == Terrain::Mountain || t == Terrain::Impassable {
                        n += 1;
                    }
                }
            }
            if n > best.0 {
                best = (
                    n,
                    Vec2::new(
                        ((cx * cell) + cell / 2) as f32,
                        ((cy * cell) + cell / 2) as f32,
                    ),
                );
            }
        }
    }

    let size = (1600u32, 1000u32);
    let map_size = Vec2::new(m.width() as f32, m.height() as f32);
    // Nehir görünümü: ağzından 40 kare içerideki bir nehir karesi.
    let river = (0..m.len() as u32)
        .filter(|&t| m.is_river(t))
        .nth(m.river_count() as usize / 3)
        .map(|t| Vec2::new(m.x(t) as f32, m.y(t) as f32));
    eprintln!("nehir karesi: {}", m.river_count());
    // Cephe görünümü: en son el değiştiren kare (fetih parıltısı).
    let now = pbattle_core::Game::stamp(game.tick);
    let front = game
        .change_stamps()
        .iter()
        .enumerate()
        .filter(|(_, s)| **s != 0)
        .min_by_key(|(_, s)| now.wrapping_sub(**s))
        .map(|(i, _)| Vec2::new(m.x(i as u32) as f32, m.y(i as u32) as f32));
    let views = [
        ("genel", None, 0.0),
        ("dag", Some(best.1), 4.0),
        ("yakin", Some(best.1), 14.0),
        ("nehir", river, 7.0),
        ("nehir-yakin", river, 22.0),
        ("cephe", front, 6.0),
    ];
    for (name, center, ppt) in views {
        let mut cam = Camera::new(map_size, Vec2::new(size.0 as f32, size.1 as f32));
        if let Some(c) = center {
            cam.center = c;
            cam.pixels_per_tile = ppt;
            cam.clamp();
        }
        let tex = r
            .render(&cam, size, None, game.human)
            .or_else(|| r.render(&cam, size, None, game.human));
        let tex = tex.unwrap_or_else(|| panic!("hedef doku yok"));
        let path = out.join(format!("{name}.png"));
        save(&device, &queue, &tex, &path);
        // Aynı boyutta ikinci çizim yeni doku döndürmez; sonrakiler için sıfırla.
        r = {
            let mut fresh = MapRenderer::new(&device, &queue);
            fresh.set_map(&game.map);
            fresh.set_palette(&colors);
            fresh.upload_owners(game.owner_list());
            fresh.upload_changes(game.change_stamps());
            fresh.tick_stamp = pbattle_core::Game::stamp(game.tick) as f32 + 0.5;
            fresh
        };
        eprintln!("{}", path.display());
    }
}

fn save(device: &wgpu::Device, queue: &wgpu::Queue, tex: &wgpu::Texture, path: &std::path::Path) {
    let (w, h) = (tex.width(), tex.height());
    let row = (w * 4).div_ceil(256) * 256;
    let buf = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("readback"),
        size: (row * h) as u64,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut enc = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
    enc.copy_texture_to_buffer(
        tex.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &buf,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(row),
                rows_per_image: Some(h),
            },
        },
        wgpu::Extent3d {
            width: w,
            height: h,
            depth_or_array_layers: 1,
        },
    );
    queue.submit(Some(enc.finish()));
    let slice = buf.slice(..);
    slice.map_async(wgpu::MapMode::Read, |_| {});
    device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
    let data = slice.get_mapped_range().expect("okuma eşlemesi");
    let mut px = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        let s = (y * row) as usize;
        px.extend_from_slice(&data[s..s + (w * 4) as usize]);
    }
    let file = std::fs::File::create(path).unwrap();
    let mut enc = png::Encoder::new(std::io::BufWriter::new(file), w, h);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header().unwrap().write_image_data(&px).unwrap();
}
