//! The parts of this program that run without a window, as child processes of the one with it.
use std::io::Write;
use std::sync::atomic::AtomicBool;

use anyhow::{Context, Result};
use nuzky_mcp::model_download::{Integrity, download, huggingface};
use nuzky_mcp::{bridge, transcript, vision_models};
use serde_json::{Value, json};
use talking_cut_pipeline::models;

/// Does what the arguments ask for and returns true, or false when they ask for the window.
pub fn serve() -> bool {
    // SAFETY: no other thread exists yet.
    unsafe { nuzky_analysis::keep_vulkan_fp32() };
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args.first().map(String::as_str) {
        Some("mcp") => {
            env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("warn")).init();
            // Opens the project with `nuzky_mcp::tools::Backend` in this process. `--cache` always names a folder.
            bridge::run_args(&args[1..], std::env::temp_dir().join("talking-cut"))
        }
        Some("fetch-models") => {
            if let Err(error) = fetch_models() {
                say(json!({"error": format!("{error:#}")}));
            }
            Ok(())
        }
        _ => return false,
    };
    if let Err(error) = result {
        eprintln!("{error:#}");
        std::process::exit(1);
    }
    true
}

fn say(line: Value) {
    let mut out = std::io::stdout().lock();
    // The window is gone: nobody waits for the models any more.
    if writeln!(out, "{line}").and_then(|()| out.flush()).is_err() {
        std::process::exit(0);
    }
}

/// Downloads what is missing, each file checked against its pinned SHA-256. An interrupted download goes on where it
/// stopped.
fn fetch_models() -> Result<()> {
    let cancel = AtomicBool::new(false);
    let total: u64 = models::FILES.iter().map(|(_, size)| size).sum();
    let share = |file: usize| models::FILES[file].1 as f32 / total as f32;
    let mut last = -1.0_f32;
    let mut report = |done: f32| {
        if done - last >= 0.002 || done < last {
            last = done;
            say(json!({"progress": done}));
        }
    };
    transcript::download_speech(models::SPEECH, &cancel, |done, step| {
        // The small voice detector comes after the speech model.
        report(share(0) * if step.contains("voice") { 1.0 } else { done });
    })?;
    let aligner = nuzky_analysis::align_model("en").context("No word timing model for English")?;
    let integrity = Integrity { size: aligner.size, sha256: aligner.sha256 };
    let path = nuzky_analysis::models_dir().join(aligner.file);
    download(&huggingface(aligner.url), &path, integrity, &cancel, |done| report(share(0) + share(1) * done))
        .map_err(|error| transcript::download_failed(error, "word timing model"))?;
    vision_models::download_models(nuzky_vision::models::REFRAME, false, "", &cancel, |_, _| {})
        .map_err(|error| transcript::download_failed(error, "face model"))?;
    say(json!({"progress": 1.0}));
    Ok(())
}
