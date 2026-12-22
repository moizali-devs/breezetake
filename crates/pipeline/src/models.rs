//! The speech and face models, about 1.3 GB, which the app downloads once.
use std::io::{BufRead, BufReader};
use std::process::Stdio;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use serde_json::Value;

use crate::Result;
use crate::engine::{CANCELLED, EngineConfig};

/// The speech model, as the engine names it.
pub const SPEECH: &str = "large-v3-q5_0";

/// Every file a video needs, with its size. The engine checks their contents when it downloads them.
pub const FILES: [(&str, u64); 4] = [
    ("ggml-large-v3-q5_0.bin", 1_081_140_203),
    ("wav2vec2-base-960h.gguf", 206_939_264),
    ("ggml-silero-v5.1.2.bin", 885_098),
    ("yunet-2026may.onnx", 229_738),
];

pub fn installed(config: &EngineConfig) -> bool {
    let folder = config.models();
    FILES.iter().all(|(file, size)| std::fs::metadata(folder.join(file)).is_ok_and(|f| f.len() == *size))
}

/// Downloads what is missing with the engine's own `fetch-models`, which prints one JSON line per step.
pub fn fetch(config: &EngineConfig, cancel: &Arc<AtomicBool>, progress: &mut dyn FnMut(f32)) -> Result<()> {
    if installed(config) {
        return Ok(());
    }
    if !config.fetches {
        return Err("MODEL_MISSING".into());
    }
    let mut child = config
        .command(&["fetch-models"])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("ENGINE_MISSING: {e}"))?;
    let output = child.stdout.take().expect("the output is piped");
    let mut failed = None;
    for line in BufReader::new(output).lines() {
        if cancel.load(Ordering::Relaxed) {
            let _ = child.kill();
            let _ = child.wait();
            return Err(CANCELLED.into());
        }
        let Some(step) = line.ok().and_then(|line| serde_json::from_str::<Value>(&line).ok()) else { continue };
        if let Some(done) = step["progress"].as_f64() {
            progress(done as f32);
        }
        if let Some(error) = step["error"].as_str() {
            failed = Some(error.to_owned());
        }
    }
    let _ = child.wait();
    match failed {
        Some(error) => Err(error),
        None if installed(config) => Ok(()),
        None => Err("DOWNLOAD_FAILED: the download stopped".into()),
    }
}
