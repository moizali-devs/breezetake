//! The options and the word list, remembered between launches.
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Cuts {
    #[default]
    Natural,
    Tight,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Look {
    /// White letters with a dark outline, a few words at a time.
    #[default]
    Classic,
    /// Smaller letters and whole phrases, up to two lines.
    Quiet,
    /// White letters on a dark box.
    Box,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub cuts: Cuts,
    pub look: Look,
    /// The title leaves after five seconds instead of staying.
    pub title_fades: bool,
    pub check_words: bool,
    /// Cards, drawings and own pictures come in over the talk.
    pub broll: bool,
    /// Names and words speech recognition should know.
    pub words: Vec<String>,
    /// Where finished videos go.
    pub folder: PathBuf,
}

/// The engine takes this many names of this length.
pub const MAX_WORDS: usize = 40;
pub const MAX_WORD_CHARS: usize = 40;

impl Default for Settings {
    fn default() -> Self {
        Self {
            cuts: Cuts::Natural,
            look: Look::Classic,
            title_fades: false,
            check_words: false,
            broll: false,
            words: ["TikTok Shop", "GMV", "creators", "affiliate", "commissions", "retainers"]
                .map(String::from)
                .to_vec(),
            folder: PathBuf::new(),
        }
    }
}

impl Settings {
    /// The saved settings; what is missing or unreadable takes its default.
    pub fn load(file: &Path, folder: PathBuf) -> Self {
        let saved = std::fs::read(file).ok().and_then(|text| serde_json::from_slice(&text).ok());
        let mut settings: Self = saved.unwrap_or_default();
        if settings.folder.as_os_str().is_empty() {
            settings.folder = folder;
        }
        settings.tidy();
        settings
    }

    pub fn save(&self, file: &Path) -> std::io::Result<()> {
        let part = file.with_extension("part");
        std::fs::write(&part, serde_json::to_vec_pretty(self)?)?;
        std::fs::rename(part, file)
    }

    pub fn tidy(&mut self) {
        let mut words: Vec<String> = Vec::new();
        for word in &self.words {
            let word: String = word.split_whitespace().collect::<Vec<_>>().join(" ");
            let word: String = word.chars().filter(|c| !c.is_control()).take(MAX_WORD_CHARS).collect();
            let known = words.iter().any(|w| w.to_lowercase() == word.to_lowercase());
            if word.chars().any(char::is_alphanumeric) && !known && words.len() < MAX_WORDS {
                words.push(word);
            }
        }
        self.words = words;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_survive_a_restart_and_a_damaged_file() {
        let file = std::env::temp_dir().join(format!("breezetake-settings-{}.json", std::process::id()));
        let mut settings = Settings { cuts: Cuts::Tight, folder: "x".into(), ..Default::default() };
        settings.words.extend([" gmv ".into(), "".into(), "Glow  Serum".into()]);
        settings.tidy();
        assert_eq!(settings.words.last().unwrap(), "Glow Serum");
        assert_eq!(settings.words.iter().filter(|w| w.eq_ignore_ascii_case("gmv")).count(), 1);
        settings.save(&file).unwrap();
        assert_eq!(Settings::load(&file, "y".into()), settings);
        std::fs::write(&file, "{broken").unwrap();
        assert_eq!(Settings::load(&file, "y".into()), Settings { folder: "y".into(), ..Default::default() });
        std::fs::remove_file(file).unwrap();
    }

    #[test]
    fn settings_of_version_0_3_1_are_read() {
        let file = std::env::temp_dir().join(format!("breezetake-settings-031-{}.json", std::process::id()));
        let saved = r#"{"cuts": "tight", "look": "box", "title_fades": true, "check_words": true,
            "words": ["GMV", "Glow Serum"], "folder": "x"}"#;
        std::fs::write(&file, saved).unwrap();
        let now = Settings::load(&file, "y".into());
        let words = vec!["GMV".to_owned(), "Glow Serum".to_owned()];
        let folder = "x".into();
        let is = Settings {
            cuts: Cuts::Tight,
            look: Look::Box,
            title_fades: true,
            check_words: true,
            broll: false,
            words,
            folder,
        };
        assert_eq!(now, is);
        std::fs::remove_file(file).unwrap();
    }
}
