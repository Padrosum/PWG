//! Ekran okuyucu ağacı: denetimler adları, rolleri ve değerleriyle görünür,
//! eylemleri (etkinleştir, artır, azalt) çalışır. Pencere açmaz.

use i_slint_backend_testing::{AccessibleRole, ElementHandle};
use slint::ComponentHandle;

slint::include_modules!();

fn one(ui: &AppWindow, label: &str) -> ElementHandle {
    // Aynı adı taşıyan başlık metnini değil, denetimin kendisini al.
    ElementHandle::find_by_accessible_label(ui, label)
        .find(|e| {
            !matches!(
                e.accessible_role(),
                Some(AccessibleRole::Text | AccessibleRole::Groupbox)
            )
        })
        .unwrap_or_else(|| panic!("ekran okuyucu adlı denetim yok: {label}"))
}

#[test]
fn menu_controls_are_exposed() {
    i_slint_backend_testing::init_no_event_loop();
    let ui = AppWindow::new().unwrap();
    slint::select_bundled_translation("").unwrap();
    let hud = ui.global::<Hud>();

    let start = one(&ui, "Savaşa başla");
    assert_eq!(start.accessible_role(), Some(AccessibleRole::Button));
    assert_eq!(start.accessible_description().as_deref(), Some("Enter"));

    // Adım sayacı: değer, sınırlar ve artır/azalt.
    hud.set_nations(8);
    let nations = one(&ui, "Uluslar");
    assert_eq!(nations.accessible_role(), Some(AccessibleRole::Spinbox));
    assert_eq!(nations.accessible_value().as_deref(), Some("8"));
    assert_eq!(nations.accessible_value_maximum(), Some(23.0));
    nations.invoke_accessible_increment_action();
    assert_eq!(hud.get_nations(), 9);
    nations.invoke_accessible_decrement_action();
    assert_eq!(hud.get_nations(), 8);

    // Seçici: seçili seçeneğin adı değer olarak okunur.
    hud.set_difficulty(1);
    let diff = one(&ui, "Zorluk");
    assert_eq!(diff.accessible_role(), Some(AccessibleRole::Combobox));
    assert_eq!(diff.accessible_value().as_deref(), Some("Normal"));
    diff.invoke_accessible_increment_action();
    assert_eq!(hud.get_difficulty(), 2);

    assert_eq!(
        one(&ui, "Geliştiriciye destek ol").accessible_role(),
        Some(AccessibleRole::Button)
    );
}

#[test]
fn settings_and_language_are_exposed() {
    i_slint_backend_testing::init_no_event_loop();
    let ui = AppWindow::new().unwrap();
    let hud = ui.global::<Hud>();
    hud.set_settings_open(true);
    hud.set_opt_tab(1);
    slint::select_bundled_translation("").unwrap();

    hud.set_opt_colorblind(false);
    let cb = one(&ui, "Renk körü paleti");
    assert_eq!(cb.accessible_role(), Some(AccessibleRole::Switch));
    assert_eq!(cb.accessible_checked(), Some(false));
    cb.invoke_accessible_default_action();
    assert!(hud.get_opt_colorblind());

    hud.set_opt_relief(0.5);
    let relief = one(&ui, "Kabartma gölgesi");
    assert_eq!(relief.accessible_role(), Some(AccessibleRole::Slider));
    assert_eq!(relief.accessible_value().as_deref(), Some("50%"));
    relief.invoke_accessible_increment_action();
    assert!((hud.get_opt_relief() - 0.55).abs() < 1e-4);

    // İngilizcede adlar da çevrilir.
    slint::select_bundled_translation("en").unwrap();
    assert_eq!(
        one(&ui, "Colorblind palette").accessible_role(),
        Some(AccessibleRole::Switch)
    );
    assert_eq!(
        one(&ui, "Close").accessible_role(),
        Some(AccessibleRole::Button)
    );
    slint::select_bundled_translation("").unwrap();
}
