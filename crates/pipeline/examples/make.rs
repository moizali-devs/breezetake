//! Makes one video without the window and keeps the project beside it, to look at what the pipeline decided:
//! `cargo run -p breezetake-pipeline --example make -- <engine> <data folder> <work folder> <video> <title> <settings.json>`
//! `SONG` in the environment names a song for it.
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

use breezetake_pipeline::engine::EngineConfig;
use breezetake_pipeline::models;
use breezetake_pipeline::settings::Settings;
use breezetake_pipeline::stages::{Clipped, Extras, Job, broll_times, find_faces, finish, prepare, propose};

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [engine, data, work, video, title, settings] = args.as_slice() else {
        return Err("give an engine, a data folder, a work folder, a video, a title and a settings file".into());
    };
    let home = std::env::var("BREEZETAKE_ENGINE_HOME").ok().map(|home| ("USERPROFILE".to_owned(), home));
    // A prebuilt Nuzky used as the engine cannot download the speech files.
    let fetches = !engine.contains("nuzky");
    let engine = EngineConfig { exe: engine.into(), data: data.into(), fetches, env: home.into_iter().collect() };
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
    let mut prepared = prepare(&job, &settings, &mut progress)?;
    prepared.faces = find_faces(&job, &prepared, &mut progress)?;
    let words = serde_json::to_string(&prepared.words).map_err(|e| e.to_string())?;
    std::fs::write(job.folder.join("words.json"), words).map_err(|e| e.to_string())?;
    let song = std::env::var_os("SONG").map(PathBuf::from);
    let proposed = if settings.broll { propose(&prepared, title, &settings) } else { Vec::new() };
    let broll: Vec<Clipped> =
        proposed.into_iter().map(|visual| Clipped { visual, chosen: false, file: None }).collect();
    for (clipped, time) in broll.iter().zip(broll_times(&prepared, &broll, &[])) {
        let (from, to) = time.map(|(a, b)| (a as f64 / 1e6, b as f64 / 1e6)).unwrap_or_default();
        let said: Vec<&str> =
            prepared.words[clipped.visual.from..=clipped.visual.to].iter().map(|w| w.text.as_str()).collect();
        let design = clipped.visual.design;
        eprintln!(
            "{from:6.2} to {to:6.2}  {:?}{}  {}",
            design.kind,
            if design.full { "" } else { " over" },
            said.join(" ")
        );
    }
    let extras = Extras { song: song.as_deref(), broll: &broll, ..Default::default() };
    let output = finish(&job, &prepared, extras, title, &settings, &mut progress)?;
    eprintln!("{:6.1} s  done", begun.elapsed().as_secs_f32());
    println!("{}", output.display());
    Ok(())
}
