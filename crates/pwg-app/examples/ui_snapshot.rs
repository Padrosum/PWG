//! Arayüzü pencere açmadan, Slint'in yazılım çizicisiyle PNG'ye çizer.
//! Harita (wgpu) burada yoktur; arka plan düz kalır.
//!
//! `cargo run -p pwg-app --example ui_snapshot -- target/ui`

use std::rc::Rc;

use slint::platform::software_renderer::{MinimalSoftwareWindow, RepaintBufferType};
use slint::platform::{Platform, WindowAdapter};
use slint::{ComponentHandle, PhysicalSize, Rgb8Pixel};

slint::include_modules!();

struct Headless(Rc<MinimalSoftwareWindow>);

/// Görüntü adı ve arayüzü o duruma getiren ayar.
type Shot = (String, Box<dyn Fn(&Hud)>);

impl Platform for Headless {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, slint::PlatformError> {
        Ok(self.0.clone())
    }
}

fn main() -> anyhow::Result<()> {
    let out = std::path::PathBuf::from(std::env::args().nth(1).unwrap_or_else(|| "ui".into()));
    std::fs::create_dir_all(&out)?;
    // Boyut: PWG_SNAP_SIZE=1280x720 (varsayılan 1360x820).
    let (w, h) = std::env::var("PWG_SNAP_SIZE")
        .ok()
        .and_then(|v| {
            let (a, b) = v.split_once('x')?;
            Some((a.parse().ok()?, b.parse().ok()?))
        })
        .unwrap_or((1360u32, 820u32));
    let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    slint::platform::set_platform(Box::new(Headless(window.clone())))
        .map_err(|e| anyhow::anyhow!("{e:?}"))?;
    window.set_size(PhysicalSize::new(w, h));
    let ui = AppWindow::new()?;
    ui.show()?;
    // Dil: PWG_SNAP_LANG=en (varsayılan Türkçe).
    // Sistem dili (LANG) kendiliğinden seçilmesin: uygulama gibi açıkça seç.
    let lang = if std::env::var("PWG_SNAP_LANG").is_ok_and(|l| l == "en") {
        "en"
    } else {
        ""
    };
    slint::select_bundled_translation(lang).map_err(|e| anyhow::anyhow!("{e}"))?;
    let hud = ui.global::<Hud>();
    hud.set_seed("2026".into());
    hud.set_preview_caption("1024 × 640 kare, 268.512 kara karesi, tohum 2026".into());

    let mut shots: Vec<Shot> = vec![(
        "menu".into(),
        Box::new(|h: &Hud| {
            h.set_settings_open(false);
            h.set_difficulty(3);
        }),
    )];
    // En kalabalık menü: kayıt ve tekrar düğmeleri de görünür.
    shots.push((
        "menu-dolu".into(),
        Box::new(|h: &Hud| {
            h.set_save_exists(true);
            h.set_replay_exists(true);
        }),
    ));
    for (tab, name) in ["ses", "goruntu", "oyun", "yeni-oyun"].iter().enumerate() {
        shots.push((
            format!("ayarlar-{name}"),
            Box::new(move |h: &Hud| {
                h.set_save_exists(false);
                h.set_replay_exists(false);
                h.set_settings_open(true);
                h.set_opt_tab(tab as i32);
            }),
        ));
    }
    // Oyun ekranı: harita yerine (varsa) harita anlık görüntüsü, örnek verilerle.
    let backdrop = std::path::Path::new("target/snap/yakin.png");
    for (name, plan, state) in [("oyun-bolge", 2, 1), ("oyun-hucum-yetmez", 1, 2)] {
        shots.push((
            name.into(),
            Box::new(move |h: &Hud| {
                h.set_settings_open(false);
                if let Ok(img) = slint::Image::load_from_path(backdrop) {
                    h.set_map_image(img);
                }
                h.set_screen(1);
                h.set_phase(1);
                h.set_me_name("Komutan".into());
                h.set_me_color(slint::Color::from_rgb_u8(0x5b, 0x8f, 0xd6));
                h.set_troops("48,2k".into());
                h.set_troops_cap("92k".into());
                h.set_troops_frac(0.52);
                h.set_gold("1,2k".into());
                h.set_gold_rate("+3,1K/sn".into());
                h.set_share("%14".into());
                h.set_win_frac(0.18);
                h.set_cities(3);
                h.set_posts(1);
                h.set_ports(1);
                h.set_site_mines(2);
                h.set_site_forts(1);
                h.set_site_towns(1);
                h.set_attacks_in(1);
                h.set_attack_troops("14,4k".into());
                h.set_city_cost("12k".into());
                h.set_post_cost("6k".into());
                h.set_port_cost("9k".into());
                h.set_warship_cost("15k".into());
                h.set_city_ok(true);
                h.set_post_ok(true);
                let rows: Vec<BoardRow> = [
                    ("Kuzey Birliği", 0xd0_5a_7a, "%19", "61k", false),
                    ("Komutan", 0x5b_8f_d6, "%14", "48k", true),
                    ("Doğu Kıyıları", 0xd8_8a_3a, "%11", "37k", false),
                    ("Tepeler", 0x6a_a8_6a, "%8", "22k", false),
                ]
                .iter()
                .enumerate()
                .map(|(i, &(n, c, sh, tr, me))| BoardRow {
                    id: i as i32,
                    ally: i == 2,
                    teammate: false,
                    traitor: false,
                    rank: i as i32 + 1,
                    name: n.into(),
                    color: slint::Color::from_argb_encoded(0xff00_0000 | c),
                    share: sh.into(),
                    troops: tr.into(),
                    me,
                })
                .collect();
                h.set_board(slint::ModelRc::new(slint::VecModel::from(rows)));
                let chev = |x: f32, y: f32, op: f32, threat: bool| Chevron {
                    x,
                    y,
                    commands: "M 11.5 7 L 20.5 16 L 11.5 25".into(),
                    opacity: op,
                    threat,
                };
                h.set_chevrons(slint::ModelRc::new(slint::VecModel::from(vec![
                    chev(550.0, 416.0, 0.5, false),
                    chev(563.0, 416.0, 1.0, false),
                    chev(576.0, 416.0, 0.5, false),
                    chev(760.0, 300.0, 1.0, true),
                ])));
                h.set_plan(plan);
                h.set_preview_show(true);
                h.set_preview_x(820.0);
                h.set_preview_y(470.0);
                h.set_preview_r(if plan == 2 { 70.0 } else { 18.0 });
                h.set_preview_line("M 620 520 L 820 470".into());
                h.set_preview_text(
                    if state == 1 {
                        "9,6k asker, 412 kare"
                    } else {
                        "Yetmez, 71k gerekli"
                    }
                    .into(),
                );
                h.set_preview_state(state);
            }),
        ));
    }
    // Diplomasi kartı, gelen teklif ve gelir dökümü.
    shots.push((
        "oyun-diplomasi".into(),
        Box::new(|h: &Hud| {
            h.set_preview_show(false);
            h.set_diplo_open(true);
            h.set_diplo_name("Doğu Kıyıları".into());
            h.set_diplo_color(slint::Color::from_rgb_u8(0xd8, 0x8a, 0x3a));
            h.set_diplo_stance("Müttefik, 3:12 kaldı".into());
            h.set_diplo_opinion(0.38);
            h.set_diplo_opinion_text("Ilımlı (+38)".into());
            h.set_diplo_tribe(false);
            h.set_diplo_allied(true);
            h.set_diplo_embargo(false);
            h.set_diplo_propose("Uzatma 2:12 sonra".into());
            h.set_diplo_can_propose(false);
            h.set_diplo_gold_gift("310K".into());
            h.set_diplo_troop_gift("12K".into());
            let line = |n: &str, v: &str, alert: bool| DiploLine {
                name: n.into(),
                value: v.into(),
                alert,
            };
            h.set_diplo_lines(slint::ModelRc::new(slint::VecModel::from(vec![
                line("Ordu ve toprak", "37K asker, %11,0", false),
                line("Ticaret", "Açık, yolda 2 gemi", false),
                line("Müttefikleri", "Tepeler", false),
            ])));
            h.set_req_visible(true);
            h.set_req_name("Kuzey Birliği".into());
            h.set_req_color(slint::Color::from_rgb_u8(0xd0, 0x5a, 0x7a));
            h.set_req_renewal(false);
            h.set_req_left(12);
            h.set_req_more(0);
            h.set_econ_hover(true);
            let e = |n: &str, v: &str| EconLine {
                name: n.into(),
                value: v.into(),
            };
            h.set_econ_lines(slint::ModelRc::new(slint::VecModel::from(vec![
                e("Taban", "+1,0K"),
                e("Toprak", "+1,2K"),
                e("Limanlar", "+300"),
                e("Madenler", "+400"),
                e("Ticaret", "+210"),
                e("Toplam", "+3,1K"),
            ])));
        }),
    ));
    // Stratejik silahlar: araç çubuğu, uçan bombalar, patlama halkaları.
    shots.push((
        "oyun-nukleer".into(),
        Box::new(|h: &Hud| {
            h.set_diplo_open(false);
            h.set_req_visible(false);
            h.set_econ_hover(false);
            h.set_preview_show(false);
            h.set_silos(2);
            h.set_silos_ready(1);
            h.set_sams(1);
            h.set_silo_cost("2M".into());
            h.set_sam_cost("1,5M".into());
            h.set_silo_ok(true);
            h.set_sam_ok(true);
            h.set_atom_ok(true);
            h.set_hydrogen_ok(true);
            h.set_mirv_ok(false);
            h.set_build_mode(9);
            let red = slint::Color::from_rgb_u8(0xd0, 0x5a, 0x7a);
            let me = slint::Color::from_rgb_u8(0x5a, 0x9a, 0xd0);
            h.set_nukes(slint::ModelRc::new(slint::VecModel::from(vec![
                NukeMarker {
                    x: 520.0,
                    y: 180.0,
                    w: 420.0,
                    h: 300.0,
                    arc: "M 6 290 Q 210 6 414 200".into(),
                    hx: 650.0,
                    hy: 290.0,
                    tx: 934.0,
                    ty: 380.0,
                    r_in: 48.0,
                    r_out: 84.0,
                    color: me,
                    threat: false,
                    small: false,
                },
                NukeMarker {
                    x: 980.0,
                    y: 300.0,
                    w: 260.0,
                    h: 260.0,
                    arc: "M 250 250 Q 130 6 10 190".into(),
                    hx: 1100.0,
                    hy: 430.0,
                    tx: 990.0,
                    ty: 490.0,
                    r_in: 16.0,
                    r_out: 36.0,
                    color: red,
                    threat: true,
                    small: false,
                },
            ])));
            h.set_blasts(slint::ModelRc::new(slint::VecModel::from(vec![
                BlastMarker {
                    x: 760.0,
                    y: 600.0,
                    r_in: 32.0,
                    r_out: 72.0,
                    k: 0.35,
                },
            ])));
        }),
    ));
    shots.push((
        "oyun-halka".into(),
        Box::new(|h: &Hud| {
            h.set_diplo_open(false);
            h.set_req_visible(false);
            h.set_econ_hover(false);
            h.set_preview_show(false);
            h.set_build_mode(0);
            h.set_nukes(slint::ModelRc::default());
            h.set_blasts(slint::ModelRc::default());
            h.set_radial_open(true);
            h.set_radial_x(760.0);
            h.set_radial_y(420.0);
            h.set_radial_title("Kuzey Birliği".into());
            h.set_radial_color(slint::Color::from_rgb_u8(0xd0, 0x5a, 0x7a));
            h.set_radial_codes(slint::ModelRc::new(slint::VecModel::from(vec![
                100, 101, 5, 8, 9, 10,
            ])));
            h.set_radial_sel(1);
        }),
    ));
    shots.push((
        "yardim".into(),
        Box::new(|h: &Hud| {
            h.set_radial_open(false);
            h.set_diplo_open(false);
            h.set_req_visible(false);
            h.set_econ_hover(false);
            h.set_preview_show(false);
            h.set_help(true);
        }),
    ));
    for (name, set) in shots {
        set(&hud);
        slint::platform::update_timers_and_animations();
        // Koşullu öğeler ilk çizimde kurulur; giriş animasyonları ondan sonra başlar.
        window.request_redraw();
        let mut warm = vec![Rgb8Pixel::new(0, 0, 0); (w * h) as usize];
        window.draw_if_needed(|r| {
            r.render(&mut warm, w as usize);
        });
        slint::platform::update_timers_and_animations();
        // Geçiş animasyonları bitsin.
        std::thread::sleep(std::time::Duration::from_millis(1000));
        slint::platform::update_timers_and_animations();
        window.request_redraw();
        let mut buf = vec![Rgb8Pixel::new(0, 0, 0); (w * h) as usize];
        window.draw_if_needed(|r| {
            r.render(&mut buf, w as usize);
        });
        let path = out.join(format!("{name}.png"));
        let mut enc =
            png::Encoder::new(std::io::BufWriter::new(std::fs::File::create(&path)?), w, h);
        enc.set_color(png::ColorType::Rgb);
        enc.set_depth(png::BitDepth::Eight);
        let mut wr = enc.write_header()?;
        let bytes: Vec<u8> = buf.iter().flat_map(|p| [p.r, p.g, p.b]).collect();
        wr.write_image_data(&bytes)?;
        println!("{}", path.display());
    }
    Ok(())
}
