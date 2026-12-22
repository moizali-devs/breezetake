//! Makes one video without the window and keeps the project beside it, to look at what the pipeline decided:
//! `cargo run -p talking-cut-pipeline --example make -- <engine> <data folder> <work folder> <video> <title> <settings.json>`
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

use talking_cut_pipeline::engine::EngineConfig;
use talking_cut_pipeline::models;
use talking_cut_pipeline::settings::Settings;
use talking_cut_pipeline::stages::{Job, finish, prepare};

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [engine, data, work, video, title, settings] = args.as_slice() else {
        return Err("give an engine, a data folder, a work folder, a video, a title and a settings file".into());
    };
    let home = std::env::var("TALKING_CUT_ENGINE_HOME").ok().map(|home| ("USERPROFILE".to_owned(), home));
    // A prebuilt Nuzky used as the engine cannot download the speech files.
    let fetches = !engine.contains("nuzky");
    let engine =
        EngineConfig { exe: engine.into(), data: data.into(), fetches, env: home.into_iter().collect() };
    models::fetch(&engine, &Arc::default(), &mut |_| {})?;
    let job = Job { engine, source: video.into(), folder: work.into(), cancel: Arc::default() };
    let settings = Settings::load(&PathBuf::from(settings), work.into());
    let begun = Instant::now();
    let mut last = "";
    let mut progress = |stage: &'static str, _: f32| {
        if stage != last {
            eprintln!("{:6.1} s  {stage}", begun.elapsed().as_secs_f32());
            last = stage;
        }
    };
    let prepared = prepare(&job, &settings, &mut progress)?;
    let words = serde_json::to_string(&prepared.words).map_err(|e| e.to_string())?;
    std::fs::write(job.folder.join("words.json"), words).map_err(|e| e.to_string())?;
    let output = finish(&job, &prepared, &HashMap::new(), title, &settings, &mut progress)?;
    eprintln!("{:6.1} s  done", begun.elapsed().as_secs_f32());
    println!("{}", output.display());
    Ok(())
}
