//! Harita arşivi: içe aktarılan ve indirilen OpenFront paketleri.
//!
//! Paketler `$XDG_DATA_HOME/pbattle/maps/<kimlik>/` altında durur
//! (`manifest.json`, `map.bin`, varsa `map16x.bin`). OpenFront kataloğu ve
//! önizleme dosyaları `$XDG_CACHE_HOME/pbattle/openfront/` altında önbelleğe
//! alınır. Ağ işleri `curl` ile ayrı iş parçacığında yapılır; sonuçlar kanaldan
//! arayüz döngüsüne gelir. Oyun çevrimdışı kalır: ağ yalnız katalog sekmesinde
//! ve indirme isteyince kullanılır.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, SystemTime};

use pbattle_map::{Map, MapInfo, thumbnail};

/// OpenFront depo dalı; haritalar CC BY-SA 4.0.
const RAW: &str = "https://raw.githubusercontent.com/openfrontio/OpenFrontIO/main/resources/maps";
const API: &str = "https://api.github.com/repos/openfrontio/OpenFrontIO/contents/resources/maps";
/// Katalog listesi bu süreden eskiyse yeniden çekilir.
const CATALOG_TTL: Duration = Duration::from_secs(7 * 24 * 3600);
/// Küçük resim en çok bu kutuya sığar (fiziksel piksel).
pub const THUMB_W: u32 = 360;
pub const THUMB_H: u32 = 200;

/// RGBA küçük resim.
#[derive(Clone)]
pub struct Thumb {
    pub w: u32,
    pub h: u32,
    pub px: Vec<u8>,
}

/// Arşivdeki bir harita.
#[derive(Clone)]
pub struct LocalMap {
    pub id: String,
    pub dir: PathBuf,
    pub info: MapInfo,
    pub thumb: Option<Thumb>,
}

impl LocalMap {
    pub fn name(&self) -> String {
        display_name(&self.id, &self.info)
    }

    pub fn load(&self) -> Result<Map, pbattle_map::MapError> {
        Map::openfront(&self.dir)
    }
}

/// Katalogdaki bir OpenFront haritası; ayrıntı önizleme gelince dolar.
#[derive(Clone)]
pub struct CatalogItem {
    pub id: String,
    pub info: Option<MapInfo>,
    pub thumb: Option<Thumb>,
    /// Önizleme istendi (tekrar istenmesin).
    pub asked: bool,
    pub failed: bool,
}

/// İş parçacığından gelen sonuçlar.
pub enum Msg {
    Catalog(Result<Vec<String>, String>),
    Preview(String, Result<(MapInfo, Option<Thumb>), String>),
    Downloaded(String, Result<LocalMap, String>),
    Imported(Result<LocalMap, String>),
    /// Klasör seçici kapandı; seçim yoksa `None`.
    Picked(Option<PathBuf>),
}

pub struct Library {
    pub local: Vec<LocalMap>,
    pub catalog: Vec<CatalogItem>,
    /// Katalog yükleniyor ya da yüklenemedi.
    pub catalog_state: CatalogState,
    /// İnen haritalar.
    pub downloading: Vec<String>,
    tx: Sender<Msg>,
    rx: Receiver<Msg>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum CatalogState {
    Idle,
    Loading,
    Ready,
    Failed(String),
}

fn xdg(var: &str, fallback: &str) -> PathBuf {
    std::env::var_os(var)
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(fallback)))
        .unwrap_or_else(|| PathBuf::from("."))
}

pub fn maps_dir() -> PathBuf {
    xdg("XDG_DATA_HOME", ".local/share").join("pbattle/maps")
}

fn cache_dir() -> PathBuf {
    xdg("XDG_CACHE_HOME", ".cache").join("pbattle/openfront")
}

/// Manifestteki ad; yoksa kimlikten türetilir.
pub fn display_name(id: &str, info: &MapInfo) -> String {
    if !info.name.trim().is_empty() {
        return info.name.trim().to_string();
    }
    let mut out = String::new();
    for (i, part) in id.split(['-', '_']).filter(|p| !p.is_empty()).enumerate() {
        if i > 0 {
            out.push(' ');
        }
        let mut c = part.chars();
        if let Some(f) = c.next() {
            out.extend(f.to_uppercase());
            out.push_str(c.as_str());
        }
    }
    out
}

/// Klasör adını güvenli kimliğe çevirir: küçük ASCII harf, rakam, tire.
pub fn sanitize_id(raw: &str) -> String {
    let mut id = String::new();
    for ch in raw.chars().flat_map(char::to_lowercase) {
        let ch = match ch {
            'ç' => 'c',
            'ğ' => 'g',
            'ı' => 'i',
            'ö' => 'o',
            'ş' => 's',
            'ü' => 'u',
            c => c,
        };
        if ch.is_ascii_alphanumeric() {
            id.push(ch);
        } else if !id.ends_with('-') && !id.is_empty() {
            id.push('-');
        }
    }
    let id = id
        .trim_end_matches('-')
        .chars()
        .take(48)
        .collect::<String>();
    if id.is_empty() { "harita".into() } else { id }
}

/// Katalog kimliği yalnız OpenFront'un kullandığı karakterlerden oluşmalı;
/// adres ve klasör adına girdiği için başka bir şey kabul edilmez.
fn valid_remote_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'-')
}

/// Paketin küçük resmi: varsa `map16x.bin`, yoksa tam harita.
fn thumb_of(dir: &Path, info: &MapInfo) -> Option<Thumb> {
    let (raw, w, h) = match info.small {
        Some((w, h)) => match std::fs::read(dir.join("map16x.bin")) {
            Ok(raw) if raw.len() == w as usize * h as usize => (raw, w, h),
            _ => (
                std::fs::read(dir.join("map.bin")).ok()?,
                info.width,
                info.height,
            ),
        },
        None => (
            std::fs::read(dir.join("map.bin")).ok()?,
            info.width,
            info.height,
        ),
    };
    let (w, h, px) = thumbnail(&raw, w, h, THUMB_W, THUMB_H);
    (w > 0).then_some(Thumb { w, h, px })
}

fn read_local(dir: &Path) -> Option<LocalMap> {
    let info = MapInfo::read(dir).ok()?;
    let len = std::fs::metadata(dir.join("map.bin")).ok()?.len();
    if len != info.width as u64 * info.height as u64 {
        return None;
    }
    Some(LocalMap {
        id: dir.file_name()?.to_string_lossy().into_owned(),
        dir: dir.to_path_buf(),
        thumb: thumb_of(dir, &info),
        info,
    })
}

/// Arşivi tarar; bozuk klasörler atlanır. Ada göre sıralı.
pub fn scan() -> Vec<LocalMap> {
    let mut out: Vec<LocalMap> = std::fs::read_dir(maps_dir())
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().is_dir())
        .filter_map(|e| read_local(&e.path()))
        .collect();
    out.sort_by_key(|m| m.name().to_lowercase());
    out
}

/// Klasörü arşive kopyalar. Önce haritanın gerçekten okunabildiği denetlenir.
pub fn import_dir(src: &Path) -> Result<LocalMap, String> {
    let info = MapInfo::read(src).map_err(|e| format!("{}: {e}", src.display()))?;
    Map::openfront(src).map_err(|e| e.to_string())?;
    let base = sanitize_id(
        &src.file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default(),
    );
    let root = maps_dir();
    let mut id = base.clone();
    let mut n = 2;
    while root.join(&id).exists() {
        id = format!("{base}-{n}");
        n += 1;
    }
    let tmp = root.join(format!(".{id}.yeni"));
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).map_err(|e| e.to_string())?;
    let copy = || -> std::io::Result<()> {
        std::fs::copy(src.join("manifest.json"), tmp.join("manifest.json"))?;
        std::fs::copy(src.join("map.bin"), tmp.join("map.bin"))?;
        if info.small.is_some() && src.join("map16x.bin").is_file() {
            std::fs::copy(src.join("map16x.bin"), tmp.join("map16x.bin"))?;
        }
        std::fs::rename(&tmp, root.join(&id))
    };
    if let Err(e) = copy() {
        let _ = std::fs::remove_dir_all(&tmp);
        return Err(e.to_string());
    }
    read_local(&root.join(&id)).ok_or_else(|| "kopya okunamadı".into())
}

/// `curl` ile dosyaları paralel indirir. Hedefler önce `.part` adıyla yazılır,
/// hepsi inince yerine taşınır; yarım dosya kalmaz.
fn fetch(files: &[(String, PathBuf)], max_time: u32) -> Result<(), String> {
    if files.is_empty() {
        return Ok(());
    }
    let mut cmd = Command::new("curl");
    cmd.args([
        "-sSfL",
        "--parallel",
        "--create-dirs",
        "--connect-timeout",
        "10",
    ])
    .args(["--max-time", &max_time.to_string()])
    .args(["-A", concat!("pbattle/", env!("CARGO_PKG_VERSION"))]);
    let part = |p: &Path| p.with_extension("part");
    for (url, dest) in files {
        cmd.arg("-o").arg(part(dest)).arg(url);
    }
    let out = cmd
        .output()
        .map_err(|e| format!("curl çalıştırılamadı ({e}); curl kurulu olmalı"))?;
    if !out.status.success() {
        for (_, dest) in files {
            let _ = std::fs::remove_file(part(dest));
        }
        let err = String::from_utf8_lossy(&out.stderr);
        let line = err.lines().last().unwrap_or("bağlantı hatası").trim();
        return Err(line.trim_start_matches("curl: ").to_string());
    }
    for (_, dest) in files {
        std::fs::rename(part(dest), dest).map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn catalog_path() -> PathBuf {
    cache_dir().join("katalog.json")
}

/// Önbellekteki katalog; `fresh` ise yalnız süresi dolmamışsa.
fn cached_catalog(fresh: bool) -> Option<Vec<String>> {
    let path = catalog_path();
    if fresh {
        let age = std::fs::metadata(&path)
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| SystemTime::now().duration_since(t).ok())?;
        if age > CATALOG_TTL {
            return None;
        }
    }
    parse_catalog(&std::fs::read(path).ok()?).ok()
}

/// GitHub içerik listesinden klasör adları.
fn parse_catalog(bytes: &[u8]) -> Result<Vec<String>, String> {
    let v: serde_json::Value = serde_json::from_slice(bytes).map_err(|e| e.to_string())?;
    let arr = v.as_array().ok_or("katalog biçimi beklenmedik")?;
    let mut ids: Vec<String> = arr
        .iter()
        .filter(|e| e.get("type").and_then(|t| t.as_str()) == Some("dir"))
        .filter_map(|e| e.get("name")?.as_str().map(str::to_string))
        .filter(|id| valid_remote_id(id))
        .collect();
    ids.sort();
    if ids.is_empty() {
        return Err("katalog boş".into());
    }
    Ok(ids)
}

fn load_catalog() -> Result<Vec<String>, String> {
    if let Some(ids) = cached_catalog(true) {
        return Ok(ids);
    }
    let path = catalog_path();
    match fetch(&[(API.to_string(), path.clone())], 30) {
        Ok(()) => {
            let bytes = std::fs::read(&path).map_err(|e| e.to_string())?;
            parse_catalog(&bytes)
        }
        // Çevrimdışıyken eski liste de iş görür.
        Err(e) => cached_catalog(false).ok_or(e),
    }
}

/// Önizleme: manifest ve küçük harita önbelleğe iner.
fn load_preview(id: &str) -> Result<(MapInfo, Option<Thumb>), String> {
    let dir = cache_dir().join(id);
    let manifest = dir.join("manifest.json");
    if !manifest.is_file() {
        fetch(
            &[(format!("{RAW}/{id}/manifest.json"), manifest.clone())],
            30,
        )?;
    }
    let info = MapInfo::read(&dir).map_err(|e| e.to_string())?;
    let small = dir.join("map16x.bin");
    if info.small.is_some() && !small.is_file() {
        fetch(&[(format!("{RAW}/{id}/map16x.bin"), small)], 60)?;
    }
    // Küçük sürüm yoksa tam haritayı önizleme için indirmeyiz.
    let thumb = info.small.and_then(|_| thumb_of(&dir, &info));
    Ok((info, thumb))
}

/// Tam paketi arşive indirir.
fn download(id: &str) -> Result<LocalMap, String> {
    if !valid_remote_id(id) {
        return Err(format!("geçersiz harita kimliği: {id}"));
    }
    let root = maps_dir();
    let dest = root.join(id);
    let tmp = root.join(format!(".{id}.iniyor"));
    let _ = std::fs::remove_dir_all(&tmp);
    let mut files = vec![
        (
            format!("{RAW}/{id}/manifest.json"),
            tmp.join("manifest.json"),
        ),
        (format!("{RAW}/{id}/map.bin"), tmp.join("map.bin")),
    ];
    let cached = cache_dir().join(id).join("map16x.bin");
    if cached.is_file() {
        std::fs::create_dir_all(&tmp).map_err(|e| e.to_string())?;
        std::fs::copy(&cached, tmp.join("map16x.bin")).map_err(|e| e.to_string())?;
    } else {
        files.push((format!("{RAW}/{id}/map16x.bin"), tmp.join("map16x.bin")));
    }
    let res = fetch(&files, 300).and_then(|()| {
        // Okunamayan paket arşive girmez.
        Map::openfront(&tmp).map_err(|e| e.to_string())?;
        let _ = std::fs::remove_dir_all(&dest);
        std::fs::rename(&tmp, &dest).map_err(|e| e.to_string())
    });
    if let Err(e) = res {
        let _ = std::fs::remove_dir_all(&tmp);
        return Err(e);
    }
    read_local(&dest).ok_or_else(|| "inen paket okunamadı".into())
}

impl Library {
    pub fn new() -> Self {
        let (tx, rx) = channel();
        Self {
            local: Vec::new(),
            catalog: Vec::new(),
            catalog_state: CatalogState::Idle,
            downloading: Vec::new(),
            tx,
            rx,
        }
    }

    pub fn rescan(&mut self) {
        self.local = scan();
    }

    pub fn find_local(&self, id: &str) -> Option<&LocalMap> {
        self.local.iter().find(|m| m.id == id)
    }

    /// İş parçacığında çalıştırır; sonuç kanala düşer.
    fn spawn(&self, job: impl FnOnce() -> Msg + Send + 'static) {
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(job());
        });
    }

    /// Katalog daha önce yüklenmediyse (ya da yüklenemediyse) yükler.
    pub fn request_catalog(&mut self) {
        if matches!(
            self.catalog_state,
            CatalogState::Idle | CatalogState::Failed(_)
        ) {
            self.catalog_state = CatalogState::Loading;
            self.spawn(|| Msg::Catalog(load_catalog()));
        }
    }

    /// Görünen katalog öğeleri için önizleme ister; en çok dört iş paralel.
    pub fn request_previews(&mut self, ids: &[String]) {
        let mut want: Vec<String> = Vec::new();
        for id in ids {
            if let Some(item) = self.catalog.iter_mut().find(|c| &c.id == id)
                && !item.asked
            {
                item.asked = true;
                want.push(id.clone());
            }
        }
        for chunk in want.chunks(want.len().div_ceil(4).max(1)) {
            let chunk = chunk.to_vec();
            let tx = self.tx.clone();
            std::thread::spawn(move || {
                for id in chunk {
                    let res = load_preview(&id);
                    if tx.send(Msg::Preview(id, res)).is_err() {
                        return;
                    }
                }
            });
        }
    }

    pub fn request_download(&mut self, id: &str) {
        if !valid_remote_id(id) || self.downloading.iter().any(|d| d == id) {
            return;
        }
        self.downloading.push(id.to_string());
        let id = id.to_string();
        self.spawn(move || {
            let res = download(&id);
            Msg::Downloaded(id, res)
        });
    }

    /// Masaüstü klasör seçicisi (XDG portalı). Seçim kanala düşer.
    pub fn request_pick(&self) {
        self.spawn(|| {
            Msg::Picked(
                rfd::FileDialog::new()
                    .set_title("OpenFront harita klasörü (manifest.json + map.bin)")
                    .pick_folder(),
            )
        });
    }

    pub fn request_import(&self, dir: PathBuf) {
        self.spawn(move || Msg::Imported(import_dir(&dir)));
    }

    /// Bekleyen sonuçlar; arayüz döngüsü her karede çağırır.
    pub fn poll(&mut self) -> Vec<Msg> {
        let msgs: Vec<Msg> = self.rx.try_iter().collect();
        for m in &msgs {
            match m {
                Msg::Catalog(Ok(ids)) => {
                    self.catalog = ids
                        .iter()
                        .map(|id| CatalogItem {
                            id: id.clone(),
                            info: None,
                            thumb: None,
                            asked: false,
                            failed: false,
                        })
                        .collect();
                    self.catalog_state = CatalogState::Ready;
                }
                Msg::Catalog(Err(e)) => self.catalog_state = CatalogState::Failed(e.clone()),
                Msg::Preview(id, res) => {
                    if let Some(item) = self.catalog.iter_mut().find(|c| &c.id == id) {
                        match res {
                            Ok((info, thumb)) => {
                                item.info = Some(info.clone());
                                item.thumb = thumb.clone();
                            }
                            Err(_) => item.failed = true,
                        }
                    }
                }
                Msg::Downloaded(id, res) => {
                    self.downloading.retain(|d| d != id);
                    if let Ok(m) = res {
                        self.local.retain(|l| l.id != m.id);
                        self.local.push(m.clone());
                        self.local.sort_by_key(|m| m.name().to_lowercase());
                    }
                }
                Msg::Imported(Ok(m)) => {
                    self.local.push(m.clone());
                    self.local.sort_by_key(|m| m.name().to_lowercase());
                }
                Msg::Imported(Err(_)) | Msg::Picked(_) => {}
            }
        }
        msgs
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_are_safe() {
        assert_eq!(sanitize_id("Büyük Şehir/../x"), "buyuk-sehir-x");
        assert_eq!(sanitize_id("..."), "harita");
        assert!(valid_remote_id("world"));
        assert!(valid_remote_id("baikal_nuke-wars2"));
        assert!(!valid_remote_id("../etc"));
        assert!(!valid_remote_id("World"));
        assert!(!valid_remote_id(""));
    }

    #[test]
    fn names_fall_back_to_id() {
        let info = MapInfo::default();
        assert_eq!(display_name("black-sea", &info), "Black Sea");
        let info = MapInfo {
            name: "Karadeniz".into(),
            ..MapInfo::default()
        };
        assert_eq!(display_name("black-sea", &info), "Karadeniz");
    }

    #[test]
    fn catalog_keeps_dirs_only() {
        let json = br#"[{"name":"world","type":"dir"},{"name":"LICENSE","type":"file"},
            {"name":"../bad","type":"dir"},{"name":"africa","type":"dir"}]"#;
        assert_eq!(parse_catalog(json).unwrap(), vec!["africa", "world"]);
    }

    /// Ağa çıkar; elle çalıştırılır: `cargo test -p pbattle-app -- --ignored`.
    #[test]
    #[ignore]
    fn downloads_real_pack() {
        let base = std::env::temp_dir().join(format!("pbattle-net-{}", std::process::id()));
        // SAFETY: yalnız bu test (elle, tek başına çalıştırılır) değişkenleri değiştirir.
        unsafe {
            std::env::set_var("XDG_DATA_HOME", base.join("veri"));
            std::env::set_var("XDG_CACHE_HOME", base.join("onbellek"));
        }
        let ids = load_catalog().unwrap();
        assert!(ids.iter().any(|i| i == "achiran"), "{} harita", ids.len());
        let (info, thumb) = load_preview("achiran").unwrap();
        assert!(info.supported() && thumb.is_some());
        let m = download("achiran").unwrap();
        assert_eq!((m.info.width, m.info.height), (info.width, info.height));
        let map = m.load().unwrap();
        assert!(map.land_count() > 1000);
        assert!(download("../yok").is_err());
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn import_copies_valid_pack() {
        let base = std::env::temp_dir().join(format!("pbattle-maps-{}", std::process::id()));
        let src = base.join("Deneme Ada");
        std::fs::create_dir_all(&src).unwrap();
        std::fs::write(
            src.join("manifest.json"),
            br#"{"name":"Deneme","map":{"width":4,"height":2}}"#,
        )
        .unwrap();
        std::fs::write(
            src.join("map.bin"),
            [0x80u8, 0x80, 0x20, 0x20, 0x80, 0x81, 0x20, 0x20],
        )
        .unwrap();
        // SAFETY: test tek iş parçacıklı ortam değişkeni ayarı; başka test bu değişkeni okumaz.
        unsafe { std::env::set_var("XDG_DATA_HOME", base.join("veri")) };
        let m = import_dir(&src).unwrap();
        assert_eq!(m.id, "deneme-ada");
        assert_eq!(m.name(), "Deneme");
        assert!(m.thumb.is_some());
        let again = import_dir(&src).unwrap();
        assert_eq!(again.id, "deneme-ada-2");
        assert_eq!(scan().len(), 2);
        std::fs::write(src.join("map.bin"), [0u8; 3]).unwrap();
        assert!(import_dir(&src).is_err());
        let _ = std::fs::remove_dir_all(&base);
    }
}
