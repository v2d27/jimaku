//! All settings: `config.toml`, on Linux in `~/.config/jimaku`. Missing entries have their default.

use crate::system;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Source {
    /// What the speakers play.
    #[default]
    Computer,
    Microphone,
}

/// What is being spoken.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Spoken {
    #[default]
    Japanese,
    English,
    Korean,
    Chinese,
}

impl Spoken {
    pub const ALL: [Spoken; 4] = [Spoken::Japanese, Spoken::English, Spoken::Korean, Spoken::Chinese];

    pub fn name(self) -> String {
        crate::i18n::tr(match self {
            Spoken::Japanese => "Japanese",
            Spoken::English => "English",
            Spoken::Korean => "Korean",
            Spoken::Chinese => "Chinese",
        })
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Quality {
    /// Small models, through English to Vietnamese.
    #[default]
    Light,
    /// One big model, NLLB 1.3B.
    Best,
}

/// How often text changes while somebody is still speaking.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Updates {
    /// Only when the speaker pauses.
    Pauses,
    #[default]
    Normal,
    Fast,
}

impl Updates {
    pub fn seconds(self) -> Option<f32> {
        match self {
            Updates::Pauses => None,
            Updates::Normal => Some(2.0),
            Updates::Fast => Some(1.0),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Place {
    #[default]
    Bottom,
    Top,
    /// Where the user dragged it.
    Free,
}

/// How the subtitles look.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Look {
    pub size: i32,
    pub color: String,
    pub bold: bool,
    pub outline: bool,
    /// Empty: the standard font.
    pub font: String,
    /// Shows what was said too. The names in quotes are from the time when it was always Japanese.
    #[serde(alias = "japanese")]
    pub original: bool,
    /// Percent of `size`.
    #[serde(alias = "japanese_size")]
    pub original_size: i32,
    #[serde(alias = "japanese_color")]
    pub original_color: String,
    pub background: String,
    /// Percent, 0 is no background.
    pub opacity: i32,
    /// Sentences on the screen at the same time.
    pub lines: i32,
    /// Percent of the screen.
    pub width: i32,
    pub place: Place,
    /// Distance from the edge, percent of the height of the screen.
    pub margin: i32,
    /// For `place = "free"`: the middle of the lower edge.
    pub x: i32,
    pub y: i32,
    /// Seconds without speech until the subtitles go away, 0 is never.
    pub hide_after: i32,
}

impl Default for Look {
    fn default() -> Look {
        Look {
            size: 30,
            color: "#ffffff".into(),
            bold: true,
            outline: true,
            font: String::new(),
            original: true,
            original_size: 60,
            original_color: "#ffd866".into(),
            background: "#000000".into(),
            opacity: 55,
            lines: 2,
            width: 60,
            place: Place::Bottom,
            margin: 8,
            x: 0,
            y: 0,
            hide_after: 6,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub spoken: Spoken,
    pub source: Source,
    pub quality: Quality,
    pub updates: Updates,
    /// `auto`, `en` or `vi`.
    pub language: String,
    /// `dark` or `light`.
    pub theme: String,
    /// Listen as soon as the program starts.
    pub start_listening: bool,
    /// Only symbols in the sidebar of the window.
    pub sidebar_collapsed: bool,
    /// Ask GitHub once a day whether there is a newer version.
    pub check_updates: bool,
    pub look: Look,
}

impl Default for Config {
    fn default() -> Config {
        Config {
            spoken: Spoken::default(),
            source: Source::default(),
            quality: Quality::default(),
            updates: Updates::default(),
            language: String::new(),
            theme: String::new(),
            start_listening: false,
            sidebar_collapsed: false,
            check_updates: true,
            look: Look::default(),
        }
    }
}

impl Config {
    pub fn path() -> PathBuf {
        system::folder("XDG_CONFIG_HOME", system::settings).join("config.toml")
    }

    /// Values out of range are brought back into it, so that a slip in the file cannot hide the subtitles.
    pub fn parse(text: &str) -> Result<Config, String> {
        let mut c: Config = toml::from_str(text).map_err(|e| e.message().to_string())?;
        let l = &mut c.look;
        l.size = l.size.clamp(14, 96);
        l.original_size = l.original_size.clamp(30, 120);
        l.opacity = l.opacity.clamp(0, 100);
        l.lines = l.lines.clamp(1, 5);
        l.width = l.width.clamp(20, 100);
        l.margin = l.margin.clamp(0, 80);
        l.hide_after = l.hide_after.clamp(0, 60);
        let old = Look::default();
        for (value, default) in [(&mut l.color, old.color), (&mut l.original_color, old.original_color), (&mut l.background, old.background)] {
            if color(value).is_none() {
                *value = default;
            }
        }
        Ok(c)
    }

    pub fn load(path: &Path) -> Result<Config, String> {
        match std::fs::read_to_string(path) {
            Ok(text) => Config::parse(&text).map_err(|e| format!("{}: {e}", path.display())),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Config::default()),
            Err(e) => Err(format!("{}: {e}", path.display())),
        }
    }

    pub fn save(&self, path: &Path) -> Result<(), String> {
        let text = toml::to_string(self).map_err(|e| e.to_string())?;
        let new = path.with_extension("new");
        path.parent().map_or(Ok(()), std::fs::create_dir_all).map_err(|e| e.to_string())?;
        std::fs::write(&new, text).and_then(|()| std::fs::rename(&new, path)).map_err(|e| format!("{}: {e}", path.display()))
    }
}

/// `#rrggbb`
pub fn color(text: &str) -> Option<(u8, u8, u8)> {
    let hex = text.strip_prefix('#').filter(|h| h.len() == 6 && h.is_ascii())?;
    let part = |i: usize| u8::from_str_radix(&hex[i..i + 2], 16).ok();
    Some((part(0)?, part(2)?, part(4)?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_survive_the_file() {
        let mut c = Config { quality: Quality::Best, ..Config::default() };
        c.look.place = Place::Free;
        c.look.x = -20;
        assert_eq!(Config::parse(&toml::to_string(&c).unwrap()), Ok(c));
        assert_eq!(Config::parse(""), Ok(Config::default()));
    }

    #[test]
    fn older_files_are_understood() {
        let c = Config::parse("[look]\njapanese = false\njapanese_size = 81\njapanese_color = \"#ff0000\"").unwrap();
        assert_eq!((c.spoken, c.look.original, c.look.original_size, c.look.original_color.as_str()), (Spoken::Japanese, false, 81, "#ff0000"));
        assert_eq!(Config::parse("spoken = \"korean\"").unwrap().spoken, Spoken::Korean);
    }

    #[test]
    fn slips_are_corrected_and_unknown_words_reported() {
        let c = Config::parse("[look]\nsize = 9000\ncolor = \"red\"\nlines = 0").unwrap();
        assert_eq!((c.look.size, c.look.color.as_str(), c.look.lines), (96, "#ffffff", 1));
        assert!(Config::parse("sorce = \"microphone\"").is_err());
        assert!(Config::parse("source = \"radio\"").is_err());
    }

    #[test]
    fn colors() {
        assert_eq!(color("#ff8000"), Some((255, 128, 0)));
        assert!(["ff8000", "#ff80", "#gg0000", "#ééé"].iter().all(|c| color(c).is_none()));
    }
}
