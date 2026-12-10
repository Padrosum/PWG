//! Çizim tarafı kare süresi ölçümü: büyük haritada (2048 × 1024, 2M kare)
//! pencere açmadan 1920 × 1080 hedefe çizer, her karede GPU'nun bitirmesini
//! bekler.
//!
//! `cargo run --release -p pwg-render --example frame_bench [kare]`
//!
//! Her yakınlıkta iki durum ölçülür: yalnız çizim, ve tick sonrası gibi
//! sahiplik + değişim dokularının da yüklendiği kare. Küçük harita
//! (`minimap_rgba`, oyunda 500 ms'de bir) ayrıca ölçülür.

use std::time::Instant;

use glam::Vec2;
use pwg_core::{Game, Rules};
use pwg_map::Map;
use pwg_render::{Camera, MapRenderer, wgpu};

fn main() {
    let frames: usize = std::env::args()
        .nth(1)
        .and_then(|s| s.parse().ok())
        .unwrap_or(240);
    let instance = wgpu::Instance::default();
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::HighPerformance,
        ..Default::default()
    }))
    .expect("GPU bağdaştırıcısı yok");
    eprintln!(
        "GPU: {} ({:?})",
        adapter.get_info().name,
        adapter.get_info().backend
    );
    let (device, queue) =
        pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default()))
            .expect("aygıt açılamadı");

    let map = Map::generate(7, 2048, 1024, 0.45).unwrap();
    let mut game = Game::new(map, "Komutan".into(), 23, 8, Rules::default(), 7);
    let start = game.random_land_tile();
    game.spawn_human(start).unwrap();
    for _ in 0..1200 {
        game.tick();
        pwg_ai::think(&mut game);
    }

    let mut r = MapRenderer::new(&device, &queue);
    r.set_map(&game.map);
    let colors: Vec<u32> = game.players().iter().map(|p| p.color).collect();
    r.set_palette(&colors);
    r.upload_fallout(&game.fallout_bytes());
    let size = (1920u32, 1080u32);
    let map_size = Vec2::new(game.map.width() as f32, game.map.height() as f32);
    let wait = || device.poll(wgpu::PollType::wait_indefinitely()).unwrap();

    println!(
        "{:<10} {:<16} {:>8} {:>8} {:>8}",
        "yakınlık", "durum", "ort ms", "p95 ms", "en kötü"
    );
    for (name, ppt) in [("tamamı", 0.0f32), ("orta", 4.0), ("yakın", 16.0)] {
        let mut cam = Camera::new(map_size, Vec2::new(size.0 as f32, size.1 as f32));
        if ppt > 0.0 {
            cam.pixels_per_tile = ppt;
        }
        for upload in [false, true] {
            let mut times = Vec::with_capacity(frames);
            for f in 0..frames + 10 {
                cam.pan(Vec2::new(3.0, 1.0));
                cam.clamp();
                r.time = f as f32 / 60.0;
                let t = Instant::now();
                if upload {
                    r.upload_owners(game.owner_list());
                    r.upload_changes(game.change_stamps());
                }
                r.render(&cam, size, None, game.human);
                wait();
                if f >= 10 {
                    times.push(t.elapsed().as_secs_f64() * 1000.0);
                }
            }
            times.sort_by(f64::total_cmp);
            let avg = times.iter().sum::<f64>() / times.len() as f64;
            let p95 = times[times.len() * 95 / 100];
            let worst = *times.last().unwrap();
            let label = if upload {
                "çizim + yükleme"
            } else {
                "yalnız çizim"
            };
            println!("{name:<10} {label:<16} {avg:>8.2} {p95:>8.2} {worst:>8.2}");
        }
    }

    let t = Instant::now();
    for _ in 0..20 {
        std::hint::black_box(pwg_render::minimap_rgba(&game, 464));
    }
    println!(
        "küçük harita (464 px): {:.2} ms",
        t.elapsed().as_secs_f64() * 1000.0 / 20.0
    );

    // Uygulamadaki etiket taraması (300 ms'de bir): ağırlık merkezi için tam geçiş.
    let t = Instant::now();
    for _ in 0..20 {
        let n = game.players().len();
        let w = game.map.width();
        let mut sum = vec![(0f64, 0f64, 0u32); n];
        for (i, &o) in game.owner_list().iter().enumerate() {
            if let Some(s) = sum.get_mut(o as usize) {
                s.0 += (i as u32 % w) as f64;
                s.1 += (i as u32 / w) as f64;
                s.2 += 1;
            }
        }
        std::hint::black_box(sum);
    }
    println!(
        "etiket taraması: {:.2} ms",
        t.elapsed().as_secs_f64() * 1000.0 / 20.0
    );
}
