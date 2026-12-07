use pbattle_core::{Buildable, GamePhase};

use super::{App, MapPreset, Screen, save_path};

fn fmt(n: f64) -> String {
    if n >= 1_000_000.0 {
        format!("{:.1}M", n / 1_000_000.0)
    } else if n >= 1_000.0 {
        format!("{:.0}K", n / 1_000.0)
    } else {
        format!("{n:.0}")
    }
}

fn pct(part: u32, whole: u32) -> f64 {
    if whole == 0 {
        0.0
    } else {
        part as f64 / whole as f64 * 100.0
    }
}

fn color(c: u32) -> egui::Color32 {
    egui::Color32::from_rgb(
        ((c >> 16) & 0xff) as u8,
        ((c >> 8) & 0xff) as u8,
        (c & 0xff) as u8,
    )
}

pub fn toast(ctx: &egui::Context, msg: &str) {
    egui::Area::new(egui::Id::unique("toast"))
        .anchor(egui::Align2::CENTER_BOTTOM, egui::vec2(0.0, -24.0))
        .show(ctx, |ui| {
            egui::Frame::popup(ui.style()).show(ui, |ui| {
                ui.label(msg);
            });
        });
}

pub fn menu(app: &mut App, root: &mut egui::Ui, ctx: &egui::Context) {
    egui::CentralPanel::default().show(root, |ui| {
        ui.vertical_centered(|ui| {
            ui.add_space(34.0);
            ui.heading(egui::RichText::new("PBATTLE").size(46.0).strong());
            ui.label("Yerel, çevrimdışı bölge savaşı. Ordunu büyüt, toprağı al, dünyayı ele geçir.");
            ui.add_space(6.0);
            ui.label(
                egui::RichText::new("OpenFront kuralları, Rust ve wgpu ile yeniden yazıldı.").small(),
            );
            ui.add_space(22.0);
        });

        ui.vertical_centered(|ui| {
            ui.allocate_ui_with_layout(
            egui::vec2(430.0, 0.0),
            egui::Layout::top_down(egui::Align::Center),
            |ui| {
                egui::Frame::group(ui.style()).show(ui, |ui| {
                    egui::Grid::new("ayarlar")
                        .num_columns(2)
                        .spacing([12.0, 8.0])
                        .show(ui, |ui| {
                            ui.label("Adın");
                            ui.add(
                                egui::TextEdit::singleline(&mut app.menu_name).desired_width(180.0),
                            );
                            ui.end_row();

                            ui.label("Harita");
                            egui::ComboBox::from_id_salt("harita")
                                .selected_text(app.menu_preset.label())
                                .show_ui(ui, |ui| {
                                    for p in
                                        [MapPreset::Kucuk, MapPreset::Orta, MapPreset::Buyuk]
                                    {
                                        ui.selectable_value(&mut app.menu_preset, p, p.label());
                                    }
                                });
                            ui.end_row();

                            ui.label("Ulus");
                            ui.add(egui::Slider::new(&mut app.menu_nations, 0..=20));
                            ui.end_row();

                            ui.label("Kabile");
                            ui.add(egui::Slider::new(&mut app.menu_bots, 0..=6));
                            ui.end_row();

                            ui.label("Tohum");
                            ui.add(egui::DragValue::new(&mut app.menu_seed).range(0..=u64::MAX));
                            ui.end_row();
                        });
                });

                if let Some(err) = &app.menu_error {
                    ui.colored_label(egui::Color32::from_rgb(230, 120, 110), err.clone());
                }

                ui.add_space(12.0);
                if ui
                    .add_sized(
                        [220.0, 40.0],
                        egui::Button::new(egui::RichText::new("Yeni oyun").size(18.0)),
                    )
                    .clicked()
                {
                    app.start_game();
                }
                if app.save_exists
                    && ui
                        .add_sized([220.0, 32.0], egui::Button::new("Kayda devam et"))
                        .clicked()
                {
                    app.load();
                }
                if ui
                    .add_sized([220.0, 32.0], egui::Button::new("Çıkış"))
                    .clicked()
                {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            },
            );
        });

        ui.add_space(24.0);
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            ui.label(egui::RichText::new("Nasıl oynanır:").strong());
            ui.label("Doğmak için haritada bir kara parçasına tıkla. Tarafsız veya düşman toprağına tıklayarak ordunun bir kısmıyla saldır. C şehir, D savunma noktası kurar. Sağ tık inşa modunu iptal eder. Tekerlek yakınlaştırır, sağ tuş sürükler. F5 kaydet, F9 yükle, Boşluk duraklat, 1-3 hız.");
        });
        ui.add_space(6.0);
        ui.label(
            egui::RichText::new(
                "Kazanmak için kara karelerinin %80'ini al. Şehirler ordu üst sınırını yükseltir; savunma noktaları çevresindeki saldırıları yavaşlatır ve pahalılaştırır.",
            )
            .small(),
        );
        let _ = save_path();
    });
}

struct Snap {
    color: u32,
    name: String,
    troops: f64,
    gold: f64,
    tiles: u32,
    built_cities: u32,
    built_posts: u32,
}

pub fn game(app: &mut App, root: &mut egui::Ui, ctx: &egui::Context) {
    let Some(game) = app.game.as_ref() else {
        app.screen = Screen::Menu;
        return;
    };
    let human = game.human;
    let Some(me) = game.player(human).map(|p| Snap {
        color: p.color,
        name: p.name.clone(),
        troops: p.troops,
        gold: p.gold,
        tiles: p.tiles,
        built_cities: p.built_cities,
        built_posts: p.built_defense_posts,
    }) else {
        return;
    };
    let stats = game.stats();
    let max_troops = game.max_troops(human);
    let cities = game.city_count(human);
    let posts = game.defense_post_count(human);
    let phase = game.phase;
    let attacks_in = game
        .attacks()
        .iter()
        .filter(|a| a.target == Some(human))
        .count();
    let winner = game
        .winner()
        .and_then(|id| game.player(id).map(|p| (p.name.clone(), p.color)));
    let max_cities = game.rules.max_cities;
    let max_posts = game.rules.max_defense_posts;
    let spawn_left = game.rules.spawn_ticks().saturating_sub(game.tick) / 10;

    egui::Panel::top("ust").show(root, |ui| {
        ui.horizontal(|ui| {
            let (rect, _) = ui.allocate_exact_size(egui::vec2(14.0, 14.0), egui::Sense::hover());
            ui.painter().rect_filled(rect, 3.0, color(me.color));
            ui.label(egui::RichText::new(&me.name).strong());
            ui.separator();
            ui.label(format!("Asker {} / {}", fmt(me.troops), fmt(max_troops)));
            ui.label(format!("Altın {}", fmt(me.gold)));
            ui.label(format!(
                "Toprak {} ({:.1}%)",
                me.tiles,
                pct(me.tiles, stats.land_tiles)
            ));
            ui.label(format!("Şehir {} · Savunma {}", cities, posts));
            if attacks_in > 0 {
                ui.colored_label(
                    egui::Color32::from_rgb(235, 150, 90),
                    format!("{attacks_in} saldırı altında"),
                );
            }
            ui.separator();
            ui.label("Hız");
            for s in 1..=3u32 {
                if ui
                    .selectable_label(app.speed == s, format!("{s}×"))
                    .clicked()
                {
                    app.speed = s;
                }
            }
            if ui.button(if app.paused { "▶" } else { "⏸" }).clicked() {
                app.paused = !app.paused;
            }
            if ui.button("Kaydet").clicked() {
                app.save();
            }
            if ui.button("Menü").clicked() {
                app.screen = Screen::Menu;
                app.save_exists = save_path().exists();
                app.paused = true;
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("?").clicked() {
                    app.help = !app.help;
                }
                ui.label(format!(
                    "{:.0} FPS",
                    1.0 / ctx.input(|i| i.stable_dt).max(0.001)
                ));
            });
        });
    });

    egui::Panel::left("sol")
        .resizable(false)
        .default_size(212.0)
        .show(root, |ui| {
            ui.heading("İnşa");
            let city_cost = Buildable::City.gold_cost(me.built_cities);
            let post_cost = Buildable::DefensePost.gold_cost(me.built_posts);
            let playing = phase == GamePhase::Playing;
            let city_ok = me.gold >= city_cost && me.built_cities < max_cities && playing;
            let post_ok = me.gold >= post_cost && me.built_posts < max_posts && playing;
            if ui
                .add_enabled(
                    city_ok,
                    egui::Button::new(format!(
                        "Şehir · {} altın\n+250K ordu sınırı",
                        fmt(city_cost)
                    )),
                )
                .clicked()
            {
                app.build_mode = Some(Buildable::City);
            }
            if ui
                .add_enabled(
                    post_ok,
                    egui::Button::new(format!(
                        "Savunma noktası · {} altın\n5× savunma, 3× yavaşlatma",
                        fmt(post_cost)
                    )),
                )
                .clicked()
            {
                app.build_mode = Some(Buildable::DefensePost);
            }
            if app.build_mode.is_some() {
                ui.colored_label(
                    egui::Color32::from_rgb(240, 200, 120),
                    "Haritada bir kare seç",
                );
            }
            ui.separator();
            ui.heading("Saldırı");
            let mut ratio = app.attack_ratio;
            ui.add(
                egui::Slider::new(&mut ratio, 5.0..=100.0)
                    .suffix(" %")
                    .text("gönderilen ordu"),
            );
            app.attack_ratio = ratio;
            ui.label(
                egui::RichText::new(format!(
                    "Bir saldırı {} asker gönderir.",
                    fmt(me.troops * ratio / 100.0)
                ))
                .small(),
            );
            ui.separator();
            ui.label(egui::RichText::new("Kısayollar").strong());
            ui.label(
                egui::RichText::new(
                    "C şehir · D savunma · Tab puan tablosu · F5 kaydet · F9 yükle",
                )
                .small(),
            );
            ui.separator();

            let tile = app.world_tile();
            if let Some(tile) = tile
                && let Some(game) = app.game.as_ref()
            {
                ui.label(egui::RichText::new(format!("Kare {tile}")).strong());
                ui.label(format!("Arazi: {:?}", game.map.terrain(tile)));
                let owner = game
                    .owner_at(tile)
                    .and_then(|o| game.player(o).map(|p| (p.name.clone(), p.color, p.troops)));
                match owner {
                    Some((name, c, troops)) => {
                        ui.colored_label(color(c), format!("{name} · {} asker", fmt(troops)));
                    }
                    None => {
                        ui.label("Tarafsız");
                    }
                }
                if let Some(u) = game.unit_at(tile) {
                    ui.label(format!(
                        "Yapı: {:?}{}",
                        u.kind,
                        if u.is_under_construction() {
                            " (inşa)"
                        } else {
                            ""
                        }
                    ));
                }
            }
        });

    egui::Panel::bottom("alt").show(root, |ui| {
        ui.horizontal(|ui| {
            ui.label(format!(
                "Dünya: {}/{} kare sahipli",
                stats.owned_tiles, stats.land_tiles
            ));
            ui.separator();
            ui.add(
                egui::ProgressBar::new(me.tiles as f32 / (stats.land_tiles as f32 * 0.8).max(1.0))
                    .desired_width(200.0)
                    .text(format!(
                        "zafer %{:.1}",
                        pct(me.tiles, stats.land_tiles) / 0.8
                    )),
            );
            ui.separator();
            ui.label(format!("Sağ kalan: {}", stats.living_players));
        });
        ui.add_space(4.0);
        app.update_minimap(ctx);
        let tex = app.minimap.clone();
        if let Some(tex) = tex {
            let max_w = 260.0;
            let ratio = tex.resolution()[0] as f32 / tex.resolution()[1] as f32;
            let (rect, resp) = ui.allocate_exact_size(
                egui::vec2(max_w, max_w / ratio.max(0.2)),
                egui::Sense::click_and_drag(),
            );
            ui.painter().image(
                tex.id(),
                rect,
                egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                egui::Color32::WHITE,
            );
            let mut jumped = None;
            if let Some(game) = app.game.as_ref() {
                let size = glam::Vec2::new(game.map.width() as f32, game.map.height() as f32);
                let half = app.camera.viewport * 0.5 / app.camera.pixels_per_tile;
                let min = (app.camera.center - half) / size;
                let max = (app.camera.center + half) / size;
                let r = egui::Rect::from_min_max(
                    egui::pos2(
                        rect.left() + min.x * rect.width(),
                        rect.top() + min.y * rect.height(),
                    ),
                    egui::pos2(
                        rect.left() + max.x * rect.width(),
                        rect.top() + max.y * rect.height(),
                    ),
                );
                ui.painter().rect_stroke(
                    r.intersect(rect),
                    0.0,
                    egui::Stroke::new(1.0, egui::Color32::WHITE),
                    egui::StrokeKind::Middle,
                );
                if (resp.clicked() || resp.dragged())
                    && let Some(pos) = resp.interact_pointer_pos()
                {
                    let f = (pos - rect.min) / rect.size();
                    jumped = Some(glam::Vec2::new(
                        f.x.clamp(0.0, 1.0) * game.map.width() as f32,
                        f.y.clamp(0.0, 1.0) * game.map.height() as f32,
                    ));
                }
            }
            if let Some(c) = jumped {
                app.camera.center = c;
                app.camera.clamp();
            }
        }
    });

    if app.scoreboard {
        let mut rows = app.game.as_ref().map(|g| g.views()).unwrap_or_default();
        rows.sort_by_key(|p| std::cmp::Reverse(p.tiles));
        egui::Window::new("Puan tablosu")
            .anchor(egui::Align2::RIGHT_TOP, egui::vec2(-12.0, 52.0))
            .resizable(false)
            .show(ctx, |ui| {
                egui::Grid::new("skor")
                    .num_columns(5)
                    .striped(true)
                    .show(ui, |ui| {
                        ui.label("Oyuncu");
                        ui.label("Toprak");
                        ui.label("Asker");
                        ui.label("Altın");
                        ui.label("Durum");
                        ui.end_row();
                        for p in rows {
                            ui.colored_label(color(p.color), &p.name);
                            ui.label(p.tiles.to_string());
                            ui.label(fmt(p.troops));
                            ui.label(fmt(p.gold));
                            ui.label(if p.alive { "yaşıyor" } else { "elendi" });
                            ui.end_row();
                        }
                    });
            });
    }

    if app.help {
        egui::Window::new("Nasıl oynanır")
            .collapsible(false)
            .show(ctx, |ui| {
                ui.label("Kazanmak için kara karelerinin %80'ini al.");
                ui.label(
                    "Doğmak için bir kara parçasına tıkla; doğduktan sonra tarafsız ya da düşman toprağına tıklayarak saldır.",
                );
                ui.label(
                    "Saldırı, seçtiğin oran kadar asker gönderir. Her kare asker yakar; savunma noktaları kaybı beşe katlar.",
                );
                ui.label(
                    "Şehirler ordu üst sınırını yükseltir ve ele geçirilebilir. Savunma noktaları sınırı tutar.",
                );
                ui.label(
                    "Sağ tık inşa modunu iptal eder. Boşluk duraklatır, 1-3 hızlandırır, F5/F9 kaydeder.",
                );
            });
    }

    if phase == GamePhase::Spawn {
        egui::Area::new(egui::Id::unique("dogma"))
            .anchor(egui::Align2::CENTER_TOP, egui::vec2(0.0, 64.0))
            .show(ctx, |ui| {
                egui::Frame::popup(ui.style()).show(ui, |ui| {
                    ui.heading("Başlangıç yerini seç");
                    ui.label("Bir kara parçasına tıkla. Süre dolunca rastgele bir yer seçilir.");
                    ui.label(format!("Kalan: {spawn_left} sn"));
                });
            });
    }

    if phase == GamePhase::Over {
        egui::Area::new(egui::Id::unique("son"))
            .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
            .show(ctx, |ui| {
                egui::Frame::popup(ui.style()).show(ui, |ui| {
                    ui.heading("Oyun bitti");
                    if let Some((name, c)) = &winner {
                        ui.colored_label(color(*c), format!("Kazanan: {name}"));
                    }
                    if ui.button("Yeni oyun").clicked() {
                        app.screen = Screen::Menu;
                    }
                    if ui.button("Menüye dön").clicked() {
                        app.screen = Screen::Menu;
                    }
                });
            });
    }
}
