//! Breezetake's own part: it drives the Nuzky engine from a dropped video to a finished one.
//!
//! The engine runs as a child process that speaks MCP over its standard streams (`engine.rs`), one process per stage.
//! That keeps a crash in the engine away from the window, makes Cancel immediate, and keeps the face model out of
//! the process that ran Whisper, where it crashed.
pub mod broll;
pub mod captions;
pub mod cards;
pub mod engine;
pub mod errors;
pub mod files;
pub mod look;
pub mod models;
pub mod music;
pub mod photos;
pub mod preview;
pub mod queue;
pub mod settings;
pub mod songs;
pub mod stages;
pub mod update;

use serde_json::Value;

pub type Result<T> = std::result::Result<T, String>;

/// A word of the speech, in microseconds of the cut video.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Word {
    pub text: String,
    pub start_us: i64,
    pub end_us: i64,
    /// How sure recognition was, 0 to 1.
    #[serde(default)]
    pub sure: f64,
}

pub(crate) fn number(value: &Value, key: &str) -> i64 {
    value[key].as_i64().unwrap_or(0)
}
