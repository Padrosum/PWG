//! Dil seçimi ve Rust tarafındaki metinlerin çevirisi.
//!
//! Kaynak dil Türkçe. Çeviriler `lang/<dil>/LC_MESSAGES/pwg-app.po` dosyasında;
//! Slint aynı dosyayı derlemeye gömer (`@tr`), Rust tarafı burada okur.
//! Şablonlarda yer tutucu `{}` (sırayla) ya da `{0}`, `{1}` (konumla) olur;
//! biçim belirteci (`{:.1}`) yoktur, sayı önceden biçimlenir.

use std::collections::HashMap;
use std::sync::LazyLock;
use std::sync::atomic::{AtomicU8, Ordering};

/// Ayarlardaki dil sırası: 0 Türkçe, 1 English.
pub const LANGUAGES: [&str; 2] = ["Türkçe", "English"];

static CURRENT: AtomicU8 = AtomicU8::new(0);

static EN: LazyLock<HashMap<String, String>> =
    LazyLock::new(|| parse_po(include_str!("../lang/en/LC_MESSAGES/pwg-app.po")));

/// Dili seçer; arayüzdeki `@tr` metinleri hemen yeniden çevrilir.
pub fn set_language(index: u8) {
    let index = index.min(LANGUAGES.len() as u8 - 1);
    CURRENT.store(index, Ordering::Relaxed);
    let code = if index == 1 { "en" } else { "" };
    if let Err(e) = slint::select_bundled_translation(code) {
        eprintln!("dil seçilemedi: {e}");
    }
}

pub fn language() -> u8 {
    CURRENT.load(Ordering::Relaxed)
}

/// Ondalık ayırıcı: Türkçede virgül, İngilizcede nokta.
pub fn decimal(s: String) -> String {
    if language() == 1 {
        s
    } else {
        s.replace('.', ",")
    }
}

/// Türkçe metnin seçili dildeki karşılığı (yoksa kendisi).
pub fn tr(s: &str) -> String {
    if language() == 1
        && let Some(t) = EN.get(s)
    {
        return t.clone();
    }
    s.to_string()
}

/// Şablondaki `{}` ve `{N}` yer tutucularını doldurur.
pub fn fill(template: &str, args: &[String]) -> String {
    let mut out = String::with_capacity(template.len() + 16);
    let mut next = 0;
    let mut rest = template;
    while let Some(i) = rest.find('{') {
        out.push_str(&rest[..i]);
        let after = &rest[i + 1..];
        match after.find('}') {
            Some(j) if after[..j].chars().all(|c| c.is_ascii_digit()) => {
                let idx = if j == 0 {
                    next += 1;
                    next - 1
                } else {
                    after[..j].parse().unwrap_or(usize::MAX)
                };
                out.push_str(args.get(idx).map_or("", String::as_str));
                rest = &after[j + 1..];
            }
            _ => {
                out.push('{');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

/// `format!` gibi, ama önce şablonu çevirir. Yalnız `{}` / `{N}` kullan.
#[macro_export]
macro_rules! tr {
    ($s:literal) => { $crate::i18n::tr($s) };
    ($s:literal, $($a:expr),+ $(,)?) => {
        $crate::i18n::fill(&$crate::i18n::tr($s), &[$(format!("{}", $a)),+])
    };
}

fn unquote(s: &str) -> String {
    let s = s.trim();
    let s = s
        .strip_prefix('"')
        .and_then(|s| s.strip_suffix('"'))
        .unwrap_or(s);
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            match chars.next() {
                Some('n') => out.push('\n'),
                Some('t') => out.push('\t'),
                Some(o) => out.push(o),
                None => {}
            }
        } else {
            out.push(c);
        }
    }
    out
}

/// Basit gettext `.po` okuyucu: msgid/msgstr çiftleri, çok satırlı dizeler.
fn parse_po(src: &str) -> HashMap<String, String> {
    let mut map = HashMap::new();
    let (mut id, mut text, mut field) = (String::new(), String::new(), 0u8);
    let mut flush = |id: &mut String, text: &mut String| {
        if !id.is_empty() && !text.is_empty() {
            map.insert(std::mem::take(id), std::mem::take(text));
        }
        id.clear();
        text.clear();
    };
    for line in src.lines() {
        let line = line.trim();
        if let Some(rest) = line.strip_prefix("msgid ") {
            flush(&mut id, &mut text);
            id = unquote(rest);
            field = 1;
        } else if let Some(rest) = line.strip_prefix("msgstr ") {
            text = unquote(rest);
            field = 2;
        } else if line.starts_with('"') {
            match field {
                1 => id.push_str(&unquote(line)),
                2 => text.push_str(&unquote(line)),
                _ => {}
            }
        } else if line.is_empty() || line.starts_with('#') {
            field = 0;
        }
    }
    flush(&mut id, &mut text);
    map
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fills_placeholders() {
        assert_eq!(
            fill("{} asker, {} kare", &["5".into(), "9".into()]),
            "5 asker, 9 kare"
        );
        assert_eq!(fill("{1} of {0}", &["a".into(), "b".into()]), "b of a");
        assert_eq!(fill("{x} kalır", &["5".into()]), "{x} kalır");
    }

    #[test]
    fn translates_rust_side_strings() {
        CURRENT.store(1, Ordering::Relaxed);
        assert_eq!(crate::tr!("Ayarlar"), "Settings");
        assert_eq!(crate::tr!("{} asker, {} kare", 5, 9), "5 troops, 9 tiles");
        assert_eq!(
            crate::tr!("Nükleer saldırı: {} sana {} fırlattı", "Ege", "Atom bomb"),
            "Nuclear strike: Atom bomb launched at you by Ege"
        );
        assert_eq!(decimal("1.5".into()), "1.5");
        CURRENT.store(0, Ordering::Relaxed);
        assert_eq!(crate::tr!("Ayarlar"), "Ayarlar");
        assert_eq!(decimal("1.5".into()), "1,5");
    }

    #[test]
    fn catalog_parses_and_matches_placeholders() {
        assert!(EN.len() > 100, "katalog boş: {}", EN.len());
        let count = |s: &str| {
            s.matches("{}").count() + (0..9).filter(|i| s.contains(&format!("{{{i}}}"))).count()
        };
        for (k, v) in EN.iter() {
            assert_eq!(
                count(k),
                count(v),
                "yer tutucu sayısı tutmuyor: {k:?} -> {v:?}"
            );
        }
    }
}
