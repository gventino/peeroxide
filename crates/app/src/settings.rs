use std::collections::BTreeMap;
use std::path::Path;

use anyhow::Context;
use peeroxide_codec::Preset;
use serde::{Deserialize, Serialize};

use crate::volume;

const FILE: &str = "settings.toml";

/// Which side of the palette to paint. `System` follows Windows.
#[derive(Serialize, Deserialize, Default, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ThemeChoice {
    #[default]
    System,
    Dark,
    Light,
}

impl ThemeChoice {
    pub const ALL: [Self; 3] = [Self::System, Self::Dark, Self::Light];

    pub fn label(self) -> &'static str {
        match self {
            Self::System => "System",
            Self::Dark => "Dark",
            Self::Light => "Light",
        }
    }
}

/// The color theme. Each has a dark and a light side.
#[derive(Serialize, Deserialize, Default, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Palette {
    #[default]
    Station,
    Gruvbox,
    Kanagawa,
    Dracula,
    Catppuccin,
    Discord,
}

impl Palette {
    /// In the order of the variants, which the theme module relies on.
    pub const ALL: [Self; 6] = [
        Self::Station,
        Self::Gruvbox,
        Self::Kanagawa,
        Self::Dracula,
        Self::Catppuccin,
        Self::Discord,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Station => "Station",
            Self::Gruvbox => "Gruvbox",
            Self::Kanagawa => "Kanagawa",
            Self::Dracula => "Dracula",
            Self::Catppuccin => "Catppuccin",
            Self::Discord => "Discord",
        }
    }

    /// The names of the dark and the light side.
    pub fn sides(self) -> &'static str {
        match self {
            Self::Station | Self::Gruvbox | Self::Discord => "Dark · Light",
            Self::Kanagawa => "Wave · Lotus",
            Self::Dracula => "Dracula · Alucard",
            Self::Catppuccin => "Mocha · Latte",
        }
    }
}

/// User preferences persisted per profile.
#[derive(Serialize, Deserialize, Default, Debug, Clone, PartialEq, Eq)]
#[serde(default)]
pub struct Settings {
    pub display_name: Option<String>,
    /// The quality preset's id (versions up to 0.5 saved its display name, which still loads).
    pub preset: Option<String>,
    /// Reused on every broadcast so connect strings and saved contacts stay valid.
    pub broadcast_port: Option<u16>,
    /// Share the source's audio when broadcasting. Off unless the user turns it on.
    pub share_audio: bool,
    /// The last playback volume used, in percent, up to 100 (100 when unset). People watched
    /// for the first time start at it; the others have their own, in contacts.toml.
    #[serde(deserialize_with = "volume::lenient")]
    pub volume: Option<u16>,
    pub muted: bool,
    /// Apps muted (true) or not (false) in a shared monitor's sound, by executable name. Apps
    /// not listed follow the default: voice chat apps muted, others not.
    pub audio_apps: BTreeMap<String, bool>,
    /// Where the mini player was left: x, y, width, height in whole points.
    pub mini_player: Option<[i32; 4]>,
    /// Dark, light, or following the system. Missing in older files, which follow the system.
    pub theme: ThemeChoice,
    /// The color theme. Missing in older files, which keep the station's own.
    pub palette: Palette,
    /// Debug figures: codec, frame rate, bitrate and timings over a watched stream and under
    /// the live line. Off unless turned on in Settings or in this file.
    pub show_stats: bool,
    /// Don't ask the devices of this computer's tailnet whether they broadcast. False (they are
    /// asked) unless turned off in Settings or in this file.
    pub skip_tailscale: bool,
    /// Keep running in the tray when the window is closed (Windows). On unless turned off in
    /// Settings or in this file.
    pub tray: Option<bool>,
    /// The last version whose changes were shown ("What's new").
    pub seen_version: Option<String>,
    /// Let the playback volume go above 100%. On unless turned off in Settings or in this file.
    pub volume_boost: Option<bool>,
    /// How far above 100% it goes, in percent: any number from 100 up (150 when unset).
    #[serde(deserialize_with = "volume::lenient")]
    pub max_volume: Option<u16>,
}

impl Settings {
    /// Missing or unreadable settings fall back to defaults.
    pub fn load(dir: &Path) -> Self {
        std::fs::read_to_string(dir.join(FILE))
            .ok()
            .and_then(|s| toml::from_str(&s).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, dir: &Path) -> anyhow::Result<()> {
        std::fs::create_dir_all(dir).with_context(|| format!("creating {}", dir.display()))?;
        let text = toml::to_string_pretty(self).context("serializing the settings")?;
        let path = dir.join(FILE);
        std::fs::write(&path, text).with_context(|| format!("writing {}", path.display()))
    }

    /// The last playback volume used, in percent.
    pub fn last_volume(&self) -> u16 {
        self.volume.unwrap_or(100).min(100)
    }

    pub fn volume_boost(&self) -> bool {
        self.volume_boost.unwrap_or(true)
    }

    /// The limit chosen for the boost, whether or not it is on.
    pub fn max_volume(&self) -> u16 {
        self.max_volume.unwrap_or(volume::DEFAULT_LIMIT).max(100)
    }

    /// The highest playback volume right now, in percent.
    pub fn volume_limit(&self) -> u16 {
        if self.volume_boost() {
            self.max_volume()
        } else {
            100
        }
    }

    pub fn tray(&self) -> bool {
        self.tray.unwrap_or(true)
    }

    pub fn preset(&self) -> Preset {
        self.preset
            .as_deref()
            .and_then(Preset::find)
            .unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrips_and_tolerates_bad_files() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(Settings::load(dir.path()), Settings::default());

        let s = Settings {
            display_name: Some("Ana".into()),
            preset: Some(Preset::P720.id.into()),
            broadcast_port: Some(50123),
            share_audio: true,
            volume: Some(40),
            muted: true,
            audio_apps: BTreeMap::from([("discord.exe".into(), false), ("game.exe".into(), true)]),
            mini_player: Some([1504, 791, 400, 225]),
            theme: ThemeChoice::Dark,
            palette: Palette::Kanagawa,
            show_stats: true,
            skip_tailscale: true,
            tray: Some(false),
            seen_version: Some("0.6.5".into()),
            volume_boost: Some(false),
            max_volume: Some(1000),
        };
        s.save(dir.path()).unwrap();
        let loaded = Settings::load(dir.path());
        assert_eq!(loaded, s);
        assert_eq!(loaded.preset(), Preset::P720);
        assert!(!loaded.tray());
        assert_eq!(loaded.seen_version.as_deref(), Some("0.6.5"));

        std::fs::write(dir.path().join(FILE), "not = [valid").unwrap();
        assert_eq!(Settings::load(dir.path()), Settings::default());
    }

    #[test]
    fn audio_defaults_to_off_at_full_volume_for_older_files() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join(FILE),
            "display_name = \"Ana\"
",
        )
        .unwrap();
        let s = Settings::load(dir.path());
        assert_eq!(s.display_name.as_deref(), Some("Ana"));
        assert!(!s.share_audio);
        assert!(!s.muted);
        assert!(s.audio_apps.is_empty(), "no choices: the defaults apply");
        assert_eq!(
            s.mini_player, None,
            "the mini player opens in its default corner"
        );
        assert_eq!(s.theme, ThemeChoice::System);
        assert_eq!(s.palette, Palette::Station);
        assert!(!s.show_stats, "the debug figures stay hidden");
        assert!(!s.skip_tailscale, "the tailnet is asked");
        assert!(s.tray(), "closing keeps it in the tray");
        assert_eq!(s.last_volume(), 100, "nobody gets louder by updating");
        assert_eq!(s.volume_limit(), 150);
        let loud = Settings {
            volume: Some(250),
            ..Default::default()
        };
        assert_eq!(loud.last_volume(), 100);
    }

    #[test]
    fn the_volume_limit_is_the_users_choice() {
        let limit = |text: &str| {
            let dir = tempfile::tempdir().unwrap();
            std::fs::write(
                dir.path().join(FILE),
                format!("display_name = \"Ana\"\n{text}"),
            )
            .unwrap();
            let s = Settings::load(dir.path());
            assert_eq!(s.display_name.as_deref(), Some("Ana"), "{text}");
            s.volume_limit()
        };
        assert_eq!(limit("max_volume = 1000"), 1000);
        assert_eq!(limit("max_volume = 1000\nvolume_boost = false"), 100);
        assert_eq!(limit("max_volume = 20"), 100);
        // Damaged values cost nothing else in the file.
        assert_eq!(limit("max_volume = -5"), 150);
        assert_eq!(limit("max_volume = \"loud\"\nvolume = 300"), 150);
        assert_eq!(limit("max_volume = 99999999"), u16::MAX);
    }

    /// Older versions saved the display name; the Internet preset was renamed from 20 to 24 fps.
    #[test]
    fn presets_saved_by_older_versions_still_load() {
        for (saved, preset) in [
            ("Internet / VPN · 720p · 20 fps", Preset::INTERNET),
            ("720p · 30 fps", Preset::P720),
            ("1080p · 30 fps", Preset::P1080),
        ] {
            let s = Settings {
                preset: Some(saved.into()),
                ..Default::default()
            };
            assert_eq!(s.preset(), preset, "{saved}");
        }
    }

    #[test]
    fn every_preset_roundtrips_by_id() {
        for preset in Preset::ALL {
            let s = Settings {
                preset: Some(preset.id.into()),
                ..Default::default()
            };
            assert_eq!(s.preset(), preset);
        }
    }

    #[test]
    fn unknown_preset_falls_back_to_default() {
        let s = Settings {
            preset: Some("8K".into()),
            ..Default::default()
        };
        assert_eq!(s.preset(), Preset::default());
    }

    #[test]
    fn palettes_are_listed_in_variant_order() {
        for (index, palette) in Palette::ALL.into_iter().enumerate() {
            assert_eq!(palette as usize, index, "{palette:?}");
        }
    }
}
