fn main() {
    // Çeviriler: lang/<dil>/LC_MESSAGES/pwg-app.po (gettext). Kaynak dil
    // Türkçe; Rust tarafı aynı dosyayı `i18n` modülüyle okur.
    let config = slint_build::CompilerConfiguration::new()
        .with_bundled_translations("lang")
        .with_default_translation_context(slint_build::DefaultTranslationContext::None)
        // Eleman kimlikleri: erişilebilirlik testleri (tests/a11y.rs) ağacı
        // ekran okuyucu adıyla arar. İkili boyutunu ölçülebilir değiştirmez.
        .with_debug_info(true);
    slint_build::compile_with_config("ui/app.slint", config).expect("arayüz derlenemedi");
    println!("cargo:rerun-if-changed=lang");
}
