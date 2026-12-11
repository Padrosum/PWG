//! Kalıcı ayarlar: `~/.config/pwg/settings.ron`. Bilinmeyen ya da eksik
//! alanlar varsayılana döner; dosya bozuksa varsayılanlarla açılır.

use std::path::PathBuf;

use pwg_core::Rules;
use pwg_render::RenderOptions;

pub const UI_SCALES: [f32; 5] = [0.85, 1.0, 1.15, 1.3, 1.5];

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Settings {
    // Ses
    pub music_on: bool,
    pub music_volume: f32,
    pub sfx_on: bool,
    pub sfx_volume: f32,
    // Görüntü
    pub relief: f32,
    pub fill: f32,
    pub contours: bool,
    pub grid: bool,
    pub rivers_visible: bool,
    pub show_labels: bool,
    pub show_sites: bool,
    pub fullscreen: bool,
    /// Hareket: 0 kapalı, 1 sade, 2 tam.
    pub motion: u8,
    /// Ülke renkleri renk körü paletinden (Okabe-Ito, Tol).
    pub colorblind: bool,
    /// Arayüz ölçeği: 0 %85, 1 %100, 2 %115, 3 %130, 4 %150.
    pub ui_scale: u8,
    /// Dil: 0 Türkçe, 1 English (`i18n::LANGUAGES`).
    pub language: u8,
    // Oyun
    /// 0 kapalı, 1: 1 dk, 2: 3 dk, 3: 5 dk.
    pub autosave: u8,
    pub start_ratio: f32,
    // Yeni oyun kuralları
    /// 0 yok, 1 az, 2 olağan, 3 bol.
    pub river_density: u8,
    /// 0 kapalı, 1 uzun, 2 olağan, 3 kısa.
    pub supply: u8,
    /// 0 az, 1 olağan, 2 bol.
    pub site_density: u8,
    /// 0 %60, 1 %70, 2 %80, 3 %90.
    pub win: u8,
    /// Diplomasi (ittifak, ambargo, bağış) açık.
    pub diplomacy: bool,
    /// 0 herkes tek, 1: 2 takım, 2: 3 takım, 3: 4 takım.
    pub teams: u8,
    /// Ortak zafer: sağ kalan herkes müttefikse birlikte kazanır.
    pub coalition: bool,
    /// İttifak süresi: 0: 3 dk, 1: 5 dk, 2: 8 dk.
    pub alliance_len: u8,
    /// İhanet bedeli: 0 hafif, 1 olağan, 2 ağır.
    pub betrayal: u8,
    /// Füze silosu, SAM ve nükleer silahlar.
    pub nukes: bool,
}

impl Default for Settings {
    fn default() -> Self {
        let r = RenderOptions::default();
        Self {
            music_on: true,
            music_volume: pwg_audio::DEFAULT_VOLUME,
            sfx_on: true,
            sfx_volume: pwg_audio::DEFAULT_SFX_VOLUME,
            relief: r.relief,
            fill: r.fill,
            contours: r.contours,
            grid: r.grid,
            rivers_visible: r.rivers,
            show_labels: true,
            show_sites: true,
            fullscreen: false,
            motion: r.motion,
            colorblind: false,
            ui_scale: 1,
            language: 0,
            autosave: 0,
            start_ratio: 0.3,
            river_density: 2,
            supply: 2,
            site_density: 1,
            win: 2,
            diplomacy: true,
            teams: 0,
            coalition: true,
            alliance_len: 1,
            betrayal: 1,
            nukes: true,
        }
    }
}

impl Settings {
    pub fn path() -> PathBuf {
        std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
            .unwrap_or_else(|| PathBuf::from("."))
            .join("pwg")
            .join("settings.ron")
    }

    pub fn load() -> Self {
        std::fs::read_to_string(Self::path())
            .ok()
            .and_then(|t| ron::from_str(&t).ok())
            .unwrap_or_default()
    }

    pub fn save(&self) -> anyhow::Result<()> {
        let path = Self::path();
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let text = ron::ser::to_string_pretty(self, ron::ser::PrettyConfig::default())?;
        std::fs::write(path, text)?;
        Ok(())
    }

    pub fn render_options(&self) -> RenderOptions {
        RenderOptions {
            relief: self.relief.clamp(0.0, 1.0),
            fill: self.fill.clamp(0.2, 0.95),
            contours: self.contours,
            grid: self.grid,
            rivers: self.rivers_visible,
            motion: self.motion.min(2),
        }
    }

    /// Sistem ölçeğinin üstüne çarpılan arayüz katsayısı.
    pub fn ui_scale_factor(&self) -> f32 {
        UI_SCALES[(self.ui_scale as usize).min(UI_SCALES.len() - 1)]
    }

    pub fn river_amount(&self) -> f32 {
        [0.0, 0.5, 1.0, 1.8][self.river_density.min(3) as usize]
    }

    pub fn autosave_secs(&self) -> Option<u64> {
        [None, Some(60), Some(180), Some(300)][self.autosave.min(3) as usize]
    }

    /// Yeni oyunun kuralları (zorluk ayrıca menüden).
    pub fn apply_rules(&self, rules: &mut Rules) {
        rules.supply_range = [0, 55, 35, 22][self.supply.min(3) as usize];
        rules.site_density = [0.5, 1.0, 1.6][self.site_density.min(2) as usize];
        rules.win_land_ratio = [0.6, 0.7, 0.8, 0.9][self.win.min(3) as usize];
        rules.diplomacy = self.diplomacy;
        rules.teams = [0, 2, 3, 4][self.teams.min(3) as usize];
        rules.coalition_win = self.coalition;
        rules.alliance_ticks = [1_800, 3_000, 4_800][self.alliance_len.min(2) as usize];
        let (ticks, mult) = [(200, 0.75), (450, 0.5), (900, 0.35)][self.betrayal.min(2) as usize];
        rules.traitor_ticks = ticks;
        rules.traitor_defense_mult = mult;
        rules.nukes = self.nukes;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_and_tolerates_missing_fields() {
        let s = Settings {
            river_density: 3,
            supply: 0,
            ..Settings::default()
        };
        let text = ron::to_string(&s).unwrap();
        assert_eq!(ron::from_str::<Settings>(&text).unwrap(), s);
        let partial: Settings = ron::from_str("(music_on: false)").unwrap();
        assert!(!partial.music_on);
        assert_eq!(partial.supply, Settings::default().supply);
        let mut rules = Rules::default();
        Settings::default().apply_rules(&mut rules);
        assert_eq!(rules.supply_range, Rules::default().supply_range);
        assert_eq!(rules.win_land_ratio, Rules::default().win_land_ratio);
        assert_eq!(rules.alliance_ticks, Rules::default().alliance_ticks);
        assert_eq!(rules.traitor_ticks, Rules::default().traitor_ticks);
        assert_eq!(
            rules.traitor_defense_mult,
            Rules::default().traitor_defense_mult
        );
        assert_eq!(rules.teams, 0);
        assert!(rules.diplomacy && rules.coalition_win);
        assert_eq!(Settings::default().ui_scale_factor(), 1.0);
        let big = Settings {
            ui_scale: 99,
            ..Settings::default()
        };
        assert_eq!(big.ui_scale_factor(), 1.5);
    }
}
