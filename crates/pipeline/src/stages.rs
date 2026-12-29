//! The steps from a dropped file to a finished video. Each opens the engine anew on the job's own project file.
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use serde::Serialize;
use serde_json::{Value, json};

use crate::broll::{self, Content, Design, Kind, Visual};
use crate::cards::{self, Zone};
use crate::engine::{CANCELLED, Engine, EngineConfig};
use crate::look::{self, Canvas, Face, PhotoPlace, Spot};
use crate::photos::{self, Placed};
use crate::settings::{Cuts, Look, Settings};
use crate::{Result, Word, captions, files, models, music, number, songs};

/// What one job works with.
#[derive(Clone)]
pub struct Job {
    pub engine: EngineConfig,
    pub source: PathBuf,
    /// The job's own folder, deleted when the job ends.
    pub folder: PathBuf,
    pub cancel: Arc<AtomicBool>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Clip {
    pub width: i64,
    pub height: i64,
    pub fps: i64,
    pub duration_us: i64,
    pub has_audio: bool,
}

/// A video that is cut and understood, ready to be captioned.
#[derive(Clone, Debug, PartialEq)]
pub struct Prepared {
    pub clip: Clip,
    pub words: Vec<Word>,
    pub duration_us: i64,
    /// The stretches of the original that stay, in order: where each starts and how long it is.
    pub kept: Vec<(i64, i64)>,
    /// Where the face is through the cut video, so the title and the captions stay off it.
    pub faces: Vec<Face>,
}

type Progress<'a> = &'a mut dyn FnMut(&'static str, f32);

impl Job {
    pub fn project(&self) -> PathBuf {
        self.folder.join("project.json")
    }

    fn open(&self, project: &Path) -> Result<Engine> {
        Engine::start(&self.engine, project, &self.folder, self.cancel.clone())
    }

    fn new_project(&self, file: &Path) -> Result<()> {
        let project = json!({"version": 1, "name": "Breezetake",
            "canvas": {"width": 1080, "height": 1920, "fps": 30, "background": "#000000"}, "assets": [],
            "tracks": [{"id": "main", "kind": "video", "name": "Main", "clips": []}]});
        std::fs::create_dir_all(&self.folder)
            .and_then(|()| std::fs::write(file, project.to_string()))
            .map_err(|e| format!("WORK_FOLDER: {e}"))
    }
}

fn begin(engine: &mut Engine, label: &str) -> Result<String> {
    let run = engine.call("begin_run", json!({"label": label}))?;
    run["run_id"].as_str().map(str::to_owned).ok_or_else(|| "TOOL_FAILED: no run".into())
}

fn end(engine: &mut Engine, run: &str) -> Result<()> {
    engine.call("end_run", json!({"run_id": run, "action": "keep"})).map(|_| ())
}

/// Imports the source and returns its asset.
fn import(engine: &mut Engine, run: &str, source: &Path) -> Result<Value> {
    if !source.is_file() {
        return Err("FILE_GONE".into());
    }
    let imported = engine
        .call("import_media", json!({"run_id": run, "paths": [source]}))
        .map_err(|e| if e == CANCELLED || e.starts_with("ENGINE_") { e } else { format!("NOT_A_VIDEO: {e}") })?;
    let id = imported["asset_ids"][0].as_str().ok_or("NOT_A_VIDEO")?.to_owned();
    let mut state = engine.call("get_state", json!({}))?;
    let assets = state["assets"].as_array_mut().ok_or("NOT_A_VIDEO")?;
    assets.iter_mut().find(|a| a["id"] == id.as_str()).map(Value::take).ok_or_else(|| "NOT_A_VIDEO".into())
}

/// Phones record at a rate that wanders around the one they are set to, and some files say 29.97 for 30.
fn frame_rate(fps: f64) -> i64 {
    const COMMON: [f64; 6] = [24.0, 25.0, 30.0, 48.0, 50.0, 60.0];
    let near = COMMON.into_iter().min_by(|a, b| (a - fps).abs().total_cmp(&(b - fps).abs())).unwrap_or(30.0);
    if (near - fps).abs() <= near * 0.04 { near as i64 } else { (fps.round() as i64).clamp(12, 60) }
}

fn clip_of(asset: &Value) -> Result<Clip> {
    match asset["kind"].as_str() {
        Some("video") => {}
        Some("audio") => return Err("NO_PICTURE".into()),
        _ => return Err("NOT_A_VIDEO: not a video".into()),
    }
    Ok(Clip {
        // H.264 needs even sides.
        width: number(asset, "width") & !1,
        height: number(asset, "height") & !1,
        fps: frame_rate(asset["fps"].as_f64().unwrap_or(30.0)),
        duration_us: number(asset, "durationUs"),
        has_audio: asset["hasAudio"] == true,
    })
}

/// Looks at a dropped file: what it is, and a small picture of it as a data URL.
pub fn look_at(job: &Job) -> Result<(Clip, Option<String>)> {
    let file = job.folder.join("look.json");
    job.new_project(&file)?;
    let mut engine = job.open(&file)?;
    let run = begin(&mut engine, "Look")?;
    let asset = import(&mut engine, &run, &job.source)?;
    let clip = clip_of(&asset)?;
    let edits = json!([
        {"type": "setCanvas", "width": clip.width, "height": clip.height, "fps": clip.fps},
        {"type": "addClip", "assetId": asset["id"]},
    ]);
    engine.call("apply_edits", json!({"run_id": run, "request_id": "add", "edits": edits}))?;
    let at = (clip.duration_us / 4).min(2_000_000);
    // A video without a small picture is still a video.
    let picture = engine.call_raw("inspect_frames", json!({"times_us": [at], "width": 640})).ok().and_then(|frames| {
        let image = frames["content"].as_array()?.iter().find(|c| c["type"] == "image")?;
        Some(format!("data:{};base64,{}", image["mimeType"].as_str()?, image["data"].as_str()?))
    });
    end(&mut engine, &run)?;
    engine.close();
    Ok((clip, picture))
}

/// What the preview goes by before a video is made.
pub struct Study {
    /// How loud the sound is from start to end, 0 to 1.
    pub sound: Vec<f32>,
    pub voice: Option<f64>,
    pub faces: Vec<Face>,
}

/// Looks at the sound and the face, for what the window draws and plays. It only makes the preview closer; the
/// finished video looks for itself.
pub fn study(job: &Job) -> Result<Study> {
    let _ = std::fs::remove_dir_all(&job.folder);
    let file = job.project();
    job.new_project(&file)?;
    let mut engine = job.open(&file)?;
    let run = begin(&mut engine, "Study")?;
    let asset = import(&mut engine, &run, &job.source)?;
    let clip = clip_of(&asset)?;
    let edits = json!([
        {"type": "setCanvas", "width": clip.width, "height": clip.height, "fps": clip.fps},
        {"type": "addClip", "assetId": asset["id"]},
    ]);
    engine.call("apply_edits", json!({"run_id": run, "request_id": "add", "edits": edits}))?;
    end(&mut engine, &run)?;
    let (mut sound, mut voice) = (Vec::new(), None);
    if clip.has_audio {
        let loudness = loudness(&mut engine, &asset).unwrap_or_default();
        (sound, voice) = (bars(&loudness), lufs(&loudness));
    }
    engine.close();
    let faces = faces(job, &clip, clip.duration_us, 240, &mut |_| {});
    match faces {
        Err(e) if e == CANCELLED => Err(e),
        faces => Ok(Study { sound, voice, faces: faces.unwrap_or_default() }),
    }
}

fn loudness(engine: &mut Engine, asset: &Value) -> Result<Value> {
    let window = (number(asset, "durationUs") / 600).clamp(20_000, 10_000_000);
    let ask = json!({"kind": "loudness", "asset_id": asset["id"], "params": {"window_us": window}});
    engine.job("analyze", ask, &mut |_| {})
}

/// How loud a file is as a whole. Its quiet parts do not count. None for silence.
fn lufs(loudness: &Value) -> Option<f64> {
    loudness["analysis"]["integrated_lufs"].as_f64().filter(|lufs| *lufs > -69.0)
}

/// The engine's loudness in dBFS as bar heights: 0 is quiet, 1 the loudest. Silence stays flat.
fn bars(loudness: &Value) -> Vec<f32> {
    let levels: Vec<f64> =
        loudness["analysis"]["dbfs"].as_array().into_iter().flatten().filter_map(Value::as_f64).collect();
    let loudest = levels.iter().copied().fold(-45.0, f64::max);
    levels.iter().map(|db| ((db - loudest + 40.0) / 40.0).clamp(0.0, 1.0) as f32).collect()
}

/// Looks at a photo: a small picture of all of it as a data URL, and its size. An error means it cannot be shown in
/// a video either.
pub fn look_at_photo(job: &Job) -> Result<(String, (i64, i64))> {
    let file = job.folder.join("look.json");
    job.new_project(&file)?;
    let mut engine = job.open(&file)?;
    let run = begin(&mut engine, "Look")?;
    let asset = import(&mut engine, &run, &job.source).map_err(not_a_photo)?;
    let (width, height) = (number(&asset, "width"), number(&asset, "height"));
    if asset["kind"] != "image" || width < 1 || height < 1 {
        return Err("NOT_A_PHOTO: not a still picture".into());
    }
    // All of it. A very long one gets a little room on its thin side.
    let small = 480.0 / width.max(height) as f64;
    let side = |long: i64| ((long as f64 * small / 2.0).round() as i64 * 2).max(64);
    let edits = json!([
        {"type": "setCanvas", "width": side(width), "height": side(height), "fps": 30, "background": "#ffffff"},
        {"type": "addSticker", "assetId": asset["id"], "startUs": 0,
            "transform": {"x": 0, "y": 0, "scale": 1, "rotation": 0, "opacity": 1}},
    ]);
    engine.call("apply_edits", json!({"run_id": run, "request_id": "add", "edits": edits})).map_err(not_a_photo)?;
    let frames =
        engine.call_raw("inspect_frames", json!({"times_us": [100_000], "width": side(width)})).map_err(not_a_photo)?;
    let picture = picture(&frames);
    end(&mut engine, &run)?;
    engine.close();
    picture.map(|picture| (picture, (width, height))).ok_or_else(|| "NOT_A_PHOTO: no picture".into())
}

fn not_a_photo(error: String) -> String {
    if error == CANCELLED || error.starts_with("ENGINE_") { error } else { format!("NOT_A_PHOTO: {error}") }
}

/// Every clip of the project.
fn clips(state: &Value) -> impl Iterator<Item = &Value> {
    state["tracks"].as_array().into_iter().flatten().flat_map(|t| t["clips"].as_array().into_iter().flatten())
}

/// Takes the sound out of a sound file or a video and writes it to `song`, as loud as the songs on the list, in a
/// format every window plays. Returns its length in seconds.
pub fn take_sound(job: &Job, song: &Path) -> Result<f64> {
    const LONGEST_US: i64 = 20 * 60 * 1_000_000;
    let unreadable =
        |e: String| if e == CANCELLED || e.starts_with("ENGINE_") { e } else { format!("SONG_UNREADABLE: {e}") };
    let file = job.project();
    job.new_project(&file)?;
    let mut engine = job.open(&file)?;
    let run = begin(&mut engine, "Take the sound")?;
    let asset = import(&mut engine, &run, &job.source).map_err(unreadable)?;
    if asset["kind"] != "audio" && asset["hasAudio"] != true {
        return Err("SONG_SILENT: no sound".into());
    }
    if (number(&asset, "durationUs") as f64) < songs::SHORTEST * 1e6 {
        return Err("SONG_SHORT".into());
    }
    if lufs(&loudness(&mut engine, &asset).map_err(unreadable)?).is_none() {
        return Err("SONG_SILENT: silence".into());
    }
    let add = json!([{"type": "addClip", "assetId": asset["id"], "startUs": 0}]);
    engine.call("apply_edits", json!({"run_id": run, "request_id": "add", "edits": add})).map_err(unreadable)?;
    let state = engine.call("get_state", json!({}))?;
    let clip = clips(&state).next().ok_or("SONG_UNREADABLE: no clip")?;
    let long = number(clip, "durationUs").min(LONGEST_US);
    let trim = json!([{"type": "trimClip", "clipId": clip["id"], "startUs": 0, "durationUs": long}]);
    engine.call("apply_edits", json!({"run_id": run, "request_id": "trim", "edits": trim})).map_err(unreadable)?;
    end(&mut engine, &run)?;
    let made = job.folder.join("sound.m4a");
    engine
        .job("export_video", json!({"path": made, "audio_only": true, "loudness": "podcast"}), &mut |_| {})
        .map_err(unreadable)?;
    engine.close();
    std::fs::rename(&made, song).map_err(|e| format!("WORK_FOLDER: {e}"))?;
    Ok(long as f64 / 1e6)
}

/// Puts the song under the whole video, well under the voice.
fn add_song(engine: &mut Engine, run: &str, prepared: &Prepared, song: &Path) -> Result<()> {
    let state = engine.call("get_state", json!({}))?;
    // The original is the asset the main track is made of.
    let source = clips(&state).find_map(|clip| clip["content"]["assetId"].as_str()).unwrap_or_default();
    let source = state["assets"].as_array().into_iter().flatten().find(|asset| asset["id"] == source);
    let voice = match source.map(|asset| loudness(engine, asset)) {
        Some(Err(e)) if e == CANCELLED => return Err(e),
        heard => heard.and_then(|heard| lufs(&heard.ok()?)),
    };
    let asset = import(engine, run, song).map_err(|e| match e.as_str() {
        CANCELLED => e,
        _ if e.starts_with("ENGINE_") => e,
        _ => format!("SONG_FAILED: {e}"),
    })?;
    let rounds = music::rounds(number(&asset, "durationUs"), prepared.duration_us);
    let edits: Vec<Value> =
        rounds.iter().map(|(at, _)| json!({"type": "addClip", "assetId": asset["id"], "startUs": at})).collect();
    // One by one: a round that will be shortened still reaches into the next one, which then gets a track of its own.
    engine.call("apply_edits", json!({"run_id": run, "request_id": "song", "edits": edits}))?;
    let state = engine.call("get_state", json!({}))?;
    let mix = music::mix(voice);
    let mut edits = Vec::new();
    for (i, (at, long)) in rounds.iter().enumerate() {
        let is = |clip: &&Value| clip["content"]["assetId"] == asset["id"] && clip["startUs"] == *at;
        let id = &clips(&state).find(is).ok_or("TOOL_FAILED: the song is missing")?["id"];
        edits.push(json!({"type": "trimClip", "clipId": id, "startUs": at, "durationUs": long}));
        let fade = if i + 1 == rounds.len() { music::fade(*long) } else { 0 };
        edits.push(json!({"type": "updateClip", "clipId": id, "normalize": true, "volume": mix.volume,
            "duckDb": mix.duck_db, "fadeOutUs": fade}));
    }
    engine.call("apply_edits", json!({"run_id": run, "request_id": "song-sound", "edits": edits})).map(|_| ())
}

/// Puts the photos over the video, one at a time, each from its word on.
fn add_photos(engine: &mut Engine, run: &str, prepared: &Prepared, photos: &[Placed], place: Place) -> Result<()> {
    let mut photos: Vec<&Placed> = photos.iter().filter(|p| p.word < prepared.words.len()).collect();
    photos.sort_by_key(|p| p.word);
    let wanted: Vec<(i64, i64)> =
        photos.iter().map(|p| (prepared.words[p.word].start_us, i64::from(p.seconds) * 1_000_000)).collect();
    let mut added = Vec::new();
    let mut edits = Vec::new();
    for (photo, shown) in photos.iter().zip(photos::schedule(&wanted, prepared.duration_us)) {
        let asset = import(engine, run, &photo.file).map_err(|e| match e.as_str() {
            "FILE_GONE" => "PHOTO_GONE".into(),
            _ => not_a_photo(e),
        })?;
        let at = place(photo.spot, (number(&asset, "width"), number(&asset, "height")));
        let long = shown.end_us - shown.start_us;
        edits.push(json!({"type": "addSticker", "assetId": asset["id"], "startUs": shown.start_us, "durationUs": long,
            "transform": {"x": at.x - 0.5, "y": at.y - 0.5, "scale": at.scale, "rotation": 0, "opacity": 1}}));
        added.push(asset["id"].clone());
    }
    engine.call("apply_edits", json!({"run_id": run, "request_id": "photos", "edits": edits}))?;
    // The same photo twice is one asset, so its clips are looked up by asset, not one by one.
    let state = engine.call("get_state", json!({}))?;
    let mut edits = Vec::new();
    for clip in clips(&state).filter(|clip| added.contains(&clip["content"]["assetId"])) {
        let id = &clip["id"];
        edits.push(json!({"type": "updateClip", "clipId": id,
            "shape": {"radius": 0.05, "borderWidth": 0, "borderColor": "#ffffff", "shadow": 0}}));
        for slot in ["in", "out"] {
            edits.push(json!({"type": "setAnimation", "clipId": id, "slot": slot,
                "animation": {"kind": "fade", "durationUs": 200_000}}));
        }
    }
    if edits.len() < added.len() {
        return Err("TOOL_FAILED: a photo is missing".into());
    }
    engine.call("apply_edits", json!({"run_id": run, "request_id": "photo-look", "edits": edits})).map(|_| ())
}

/// The place for a photo that was dragged there or not, of so many pixels.
type Place<'a> = &'a dyn Fn(Option<Spot>, (i64, i64)) -> PhotoPlace;

/// How quiet parts are cut: the pause that stays, and the silence kept before and after a word next to a cut.
fn cutting(cuts: Cuts) -> (i64, i64, i64) {
    match cuts {
        Cuts::Natural => (300_000, 80_000, 120_000),
        Cuts::Tight => (160_000, 60_000, 90_000),
    }
}

/// Every word of the cut video.
fn transcript(engine: &mut Engine) -> Result<(Vec<Word>, String)> {
    let mut words = Vec::new();
    let mut ask = json!({"limit": 500});
    loop {
        let page = engine.call("get_transcript", ask)?;
        for word in page["words"].as_array().into_iter().flatten() {
            words.push(Word {
                text: word["text"].as_str().unwrap_or_default().trim().to_owned(),
                start_us: number(word, "start_us"),
                end_us: number(word, "end_us"),
                sure: word["p"].as_f64().unwrap_or(1.0),
            });
        }
        match page["next_cursor"].as_str() {
            Some(next) => ask = json!({"cursor": next, "limit": 500}),
            None => return Ok((words, page["transcript_key"].as_str().unwrap_or_default().to_owned())),
        }
    }
}

/// Sound is prepared in the background, so a tool that needs it is asked again until it is there.
fn once_ready(engine: &mut Engine, tool: &str, arguments: &Value) -> Result<Value> {
    for _ in 0..600 {
        match engine.call(tool, arguments.clone()) {
            Err(e) if e.contains("AUDIO_NOT_READY") => std::thread::sleep(std::time::Duration::from_millis(300)),
            answer => return answer,
        }
    }
    Err("ENGINE_STUCK".into())
}

/// Listens to the video and cuts its quiet parts.
pub fn prepare(job: &Job, settings: &Settings, progress: Progress) -> Result<Prepared> {
    progress("Opening the video", 0.0);
    // The hint for speech recognition, read by the engine from its data folder.
    std::fs::create_dir_all(&job.engine.data)
        .and_then(|()| std::fs::write(job.engine.data.join("glossary.json"), serde_json::to_vec(&settings.words)?))
        .map_err(|e| format!("WORK_FOLDER: {e}"))?;
    // A video that was stopped while its words waited leaves the engine's notes on the old project here.
    let _ = std::fs::remove_dir_all(&job.folder);
    let file = job.project();
    job.new_project(&file)?;
    let mut engine = job.open(&file)?;
    let run = begin(&mut engine, "Add the video")?;
    let asset = import(&mut engine, &run, &job.source)?;
    let clip = clip_of(&asset)?;
    if !clip.has_audio {
        return Err("NO_SPEECH: no sound".into());
    }
    let edits = json!([
        {"type": "setCanvas", "width": clip.width, "height": clip.height, "fps": clip.fps},
        {"type": "addClip", "assetId": asset["id"]},
    ]);
    engine.call("apply_edits", json!({"run_id": run, "request_id": "add", "edits": edits}))?;
    end(&mut engine, &run)?;

    let ask = json!({"asset_ids": [asset["id"]], "language": "en", "model": models::SPEECH});
    engine.job("transcribe", ask, &mut |done| progress("Listening to what you say", done))?;
    progress("Cutting the quiet parts", 0.0);
    let (words, key) = transcript(&mut engine)?;
    if words.is_empty() {
        return Err("NO_SPEECH: no words".into());
    }
    let run = begin(&mut engine, "Cut the quiet parts")?;
    let (pause, before, after) = cutting(settings.cuts);
    let cut = once_ready(
        &mut engine,
        "edit_transcript",
        &json!({"run_id": run, "request_id": "cut", "transcript_key": key, "shorten_pauses_us": pause,
            "keep_before_word_us": before, "keep_after_word_us": after}),
    );
    match cut {
        Err(e) if e.contains("NOTHING_TO_CUT") => {}
        other => drop(other?),
    }
    end(&mut engine, &run)?;
    let (mut words, _) = transcript(&mut engine)?;
    captions::spell(&mut words, &settings.words);
    let state = engine.call("get_state", json!({}))?;
    let duration_us = number(&state, "duration_us");
    let kept = kept(&state);
    engine.close();
    if words.is_empty() {
        return Err("NO_SPEECH: no words".into());
    }
    Ok(Prepared { clip, words, duration_us, kept, faces: Vec::new() })
}

/// The stretches of the original on the main track. Empty when the engine does not say, which only hides the cuts
/// from the preview.
fn kept(state: &Value) -> Vec<(i64, i64)> {
    let main = state["tracks"].as_array().into_iter().flatten().find(|track| track["kind"] == "video");
    let clips = main.and_then(|track| track["clips"].as_array()).into_iter().flatten();
    clips
        .filter_map(|clip| {
            let from = clip["content"]["sourceInUs"].as_i64()?;
            let long = clip["durationUs"].as_i64()?;
            Some((from, long))
        })
        .collect()
}

/// Where the speaker's face is through the video. The engine only tells which texts cover a face and which face, so
/// a copy of the project gets a wall of text in half-second pieces and every face is reported with its place.
fn faces(job: &Job, clip: &Clip, duration_us: i64, most: i64, progress: &mut dyn FnMut(f32)) -> Result<Vec<Face>> {
    let file = job.folder.join("faces.json");
    std::fs::copy(job.project(), &file).map_err(|e| format!("WORK_FOLDER: {e}"))?;
    let canvas = Canvas { width: clip.width, height: clip.height };
    let pieces = (duration_us / 500_000).clamp(1, most);
    let wall = ["MMMMMMM"; 9].join("\n");
    let segments: Vec<Value> = (0..pieces)
        .map(|i| json!({"startUs": duration_us * i / pieces, "endUs": duration_us * (i + 1) / pieces, "text": wall}))
        .collect();
    let style = json!({"fontSize": 170.0 * canvas.unit(), "color": "#ffffff"});
    let mut engine = job.open(&file)?;
    let run = begin(&mut engine, "Find the face")?;
    let add = json!([{"type": "addCaptions", "segments": segments, "style": style, "transform": {"x": 0, "y": 0}}]);
    engine.call("apply_edits", json!({"run_id": run, "request_id": "wall", "edits": add}))?;
    end(&mut engine, &run)?;
    let found = engine.job("analyze", json!({"kind": "covered_faces"}), progress)?;
    engine.close();
    let height = canvas.height as f64;
    let faces = found["covered"].as_array().into_iter().flatten().filter_map(|covered| {
        let (y, h) = (covered["face"][1].as_f64()?, covered["face"][3].as_f64()?);
        Some(Face { top: y / height, bottom: (y + h) / height })
    });
    Ok(faces.collect())
}

/// Where the face is in the cut video. Without it the captions take their usual place.
pub fn find_faces(job: &Job, prepared: &Prepared, progress: Progress) -> Result<Vec<Face>> {
    const STAGE: &str = "Finding room for the words";
    progress(STAGE, 0.0);
    match faces(job, &prepared.clip, prepared.duration_us, 240, &mut |done| progress(STAGE, done)) {
        Err(e) if e == CANCELLED => Err(e),
        faces => Ok(faces.unwrap_or_default()),
    }
}

/// A visual as the finished video needs it: a card, or the person's own file.
#[derive(Clone, Debug, PartialEq)]
pub struct Clipped {
    pub visual: Visual,
    /// The person put it on its words, so it comes before what the app suggested.
    pub chosen: bool,
    pub file: Option<PathBuf>,
}

/// Where cards go in a video with this title, or none.
#[derive(Clone, Debug)]
pub struct Stage {
    title: Option<look::Title>,
    /// When the title leaves.
    title_until_us: i64,
    caption_y: f64,
    face_top: Option<f64>,
    /// Below every chin.
    face_bottom: Option<f64>,
    look: Look,
    canvas: Canvas,
}

impl Stage {
    pub fn new(prepared: &Prepared, title: &str, settings: &Settings) -> Self {
        let canvas = Canvas { width: prepared.clip.width.max(1), height: prepared.clip.height.max(1) };
        let face_top = look::face_top(&prepared.faces);
        Self {
            title: look::title(title, settings.look, canvas, face_top),
            title_until_us: title_stays(settings, prepared.duration_us),
            caption_y: look::caption_y(&prepared.faces, settings.look, canvas),
            face_top,
            face_bottom: look::face_bottom(&prepared.faces),
            look: settings.look,
            canvas,
        }
    }

    fn zone(&self, start_us: i64) -> Zone {
        let title = self.title.as_ref().filter(|_| start_us < self.title_until_us);
        let (top, bottom) = look::between(title, self.caption_y, self.look, self.canvas);
        Zone { top, bottom, low: false, tight: false }
    }

    /// The part above the speaker's head, if a card fits there. Without a face found nobody knows where that is.
    fn above(&self, start_us: i64) -> Option<Zone> {
        let zone = self.zone(start_us);
        let bottom = self.face_top? - 0.008;
        (bottom - zone.top >= cards::SMALLEST * self.canvas.unit() / self.canvas.height as f64)
            .then_some(Zone { bottom, ..zone })
    }

    /// The part between the speaker's chin and the captions, for a head that sits high in the picture.
    fn below(&self, start_us: i64) -> Option<Zone> {
        let zone = self.zone(start_us);
        let top = (self.face_bottom? + 0.008).max(zone.top);
        // A little more air above the captions than a title has.
        let bottom = zone.bottom - 0.006;
        (bottom > top).then_some(Zone { top, bottom, low: true, ..zone })
    }

    /// The part below the chin when a picture is still large enough there.
    fn picture_below(&self, start_us: i64) -> Option<Zone> {
        let least = 260.0 * self.canvas.unit() / self.canvas.height as f64;
        self.below(start_us).filter(|zone| zone.bottom - zone.top >= least)
    }

    /// Where this card goes with the speaker still visible: above the head, or else below the chin. None if it fits
    /// neither, also with small letters; it fills the screen then.
    fn beside(&self, content: &Content, words: &[Word], start_us: i64) -> Option<Zone> {
        let places = [self.above(start_us), self.below(start_us)];
        [false, true].into_iter().find_map(|tight| {
            let high =
                cards::height(content, words, self.canvas, tight) * self.canvas.unit() / self.canvas.height as f64;
            let zone = places.into_iter().flatten().find(|zone| zone.bottom - zone.top >= high)?;
            Some(Zone { tight, ..zone })
        })
    }

    /// Every design these words can have in this video, the best first.
    pub fn designs(&self, words: &[Word], from: usize, to: usize) -> Vec<Design> {
        let mut designs = broll::designs(words, from, to);
        designs.retain(|design| self.fits(words, from, to, *design));
        designs
    }

    /// Whether this design of these words can be shown as it is meant.
    pub fn fits(&self, words: &[Word], from: usize, to: usize, design: Design) -> bool {
        let Some(content) = broll::content(design.kind, words, from, to) else { return false };
        design.full || self.beside(&content, words, words[from].start_us).is_some()
    }
}

/// When the title leaves: with the video, or after five seconds.
fn title_stays(settings: &Settings, duration_us: i64) -> i64 {
    if settings.title_fades && duration_us > 5_000_000 { 5_000_000 } else { duration_us }
}

/// The visuals proposed for a video.
pub fn propose(prepared: &Prepared, title: &str, settings: &Settings) -> Vec<Visual> {
    let stage = Stage::new(prepared, title, settings);
    let fits = |from, to, design| stage.fits(&prepared.words, from, to, design);
    broll::propose(&prepared.words, prepared.duration_us, fits)
}

/// When each photo is on screen, sorted by word.
fn photo_times(prepared: &Prepared, photos: &[Placed]) -> Vec<(i64, i64)> {
    let mut wanted: Vec<(i64, i64)> = photos
        .iter()
        .filter_map(|p| Some((prepared.words.get(p.word)?.start_us, i64::from(p.seconds) * 1_000_000)))
        .collect();
    wanted.sort_by_key(|(start, _)| *start);
    photos::schedule(&wanted, prepared.duration_us).iter().map(|shown| (shown.start_us, shown.end_us)).collect()
}

/// When each visual is on screen, or none when a photo leaves no time for it.
pub fn broll_times(prepared: &Prepared, visuals: &[Clipped], photos: &[Placed]) -> Vec<Option<(i64, i64)>> {
    let on: Vec<(usize, usize)> = visuals.iter().map(|v| (v.visual.from, v.visual.to)).collect();
    let chosen: Vec<bool> = visuals.iter().map(|v| v.chosen).collect();
    broll::schedule_chosen(&on, &chosen, &prepared.words, prepared.duration_us, &photo_times(prepared, photos))
}

/// Puts the B-roll over the talk, under the captions and the title: a dark picture behind each card that fills the
/// screen, then the cards and the person's own files.
fn add_broll(
    engine: &mut Engine,
    run: &str,
    prepared: &Prepared,
    words: &[Word],
    extras: Extras,
    stage: &Stage,
    only: Option<&[usize]>,
) -> Result<()> {
    let canvas = stage.canvas;
    let still = json!({"x": 0, "y": 0, "scale": 1, "rotation": 0, "opacity": 1});
    let dark = |start: i64, long: i64| {
        json!({"type": "addShape", "startUs": start, "durationUs": long, "kind": "rectangle",
            "style": {"width": canvas.width, "height": canvas.height, "fill": cards::DARK, "strokeColor": cards::DARK,
                "strokeWidth": 0}, "transform": still})
    };
    let mut behind = Vec::new();
    let mut cards = Vec::new();
    let mut own = Vec::new();
    let times = broll_times(prepared, extras.broll, extras.photos);
    for (n, (clipped, time)) in extras.broll.iter().zip(times).enumerate() {
        if only.is_some_and(|only| !only.contains(&n)) {
            continue;
        }
        let (Visual { from, to, design }, Some((start, end))) = (clipped.visual, time) else { continue };
        let mut long = end - start;
        if design.kind == Kind::Own {
            let Some(file) = &clipped.file else { continue };
            let asset = import(engine, run, file).map_err(|e| match e.as_str() {
                CANCELLED => e,
                "FILE_GONE" => "BROLL_GONE".into(),
                _ if e.starts_with("ENGINE_") => e,
                _ => format!("BROLL_UNREADABLE: {e}"),
            })?;
            if asset["kind"] == "video" {
                long = long.min(number(&asset, "durationUs"));
            }
            let size = (number(&asset, "width").max(1), number(&asset, "height").max(1));
            let above = if design.full { None } else { stage.above(start).or_else(|| stage.picture_below(start)) };
            let place = if design.full {
                // All of the screen: what does not fit is cut off at two sides.
                let (x, y) = (canvas.width as f64 / size.0 as f64, canvas.height as f64 / size.1 as f64);
                json!({"x": 0, "y": 0, "scale": x.max(y) / x.min(y), "rotation": 0, "opacity": 1})
            } else {
                // Whole, above the speaker's head or below the chin. Without room there it gets a dark picture behind it,
                // as a card does.
                let zone = above.unwrap_or(stage.zone(start));
                let at = look::photo_between(size, (zone.top, zone.bottom), canvas);
                if above.is_none() {
                    behind.push(dark(start, long));
                }
                json!({"x": at.x - 0.5, "y": at.y - 0.5, "scale": at.scale, "rotation": 0, "opacity": 1})
            };
            own.push((asset["id"].clone(), start, long, place, design.full));
            continue;
        }
        let place = extras.fixes.map_or(Some((from, to)), |fixes| captions::place(from, to, fixes));
        let Some(content) = place.and_then(|(from, to)| broll::content(design.kind, words, from, to)) else { continue };
        let beside = if design.full { None } else { stage.beside(&content, words, start) };
        let full = beside.is_none();
        let zone = beside.unwrap_or(stage.zone(start));
        let (scene, transform) = cards::scene(&content, full, words, (start, long), zone, canvas);
        if full {
            behind.push(dark(start, long));
        }
        cards.push(json!({"type": "addGraphic", "startUs": start, "durationUs": long, "scene": scene,
            "transform": transform}));
    }
    behind.extend(cards);
    if !behind.is_empty() {
        engine.call("apply_edits", json!({"run_id": run, "request_id": "broll", "edits": behind}))?;
    }
    for (n, (asset, start, long, place, full)) in own.into_iter().enumerate() {
        let add = json!([{"type": "addOverlay", "assetId": asset, "startUs": start, "durationUs": long}]);
        // Some damaged files come in and are only turned down here.
        let added = engine.call("apply_edits", json!({"run_id": run, "request_id": format!("own{n}"), "edits": add}));
        added.map_err(|e| if e.contains("EDIT_REJECTED") { format!("BROLL_UNREADABLE: {e}") } else { e })?;
        let state = engine.call("get_state", json!({}))?;
        let is = |clip: &&Value| clip["content"]["assetId"] == asset && clip["startUs"] == start;
        let id = clips(&state).find(is).ok_or("TOOL_FAILED: the B-roll is missing")?["id"].clone();
        // Only the voice is heard.
        let mut look = json!({"type": "updateClip", "clipId": id, "transform": place, "volume": 0});
        if !full {
            look["shape"] = json!({"radius": 0.05, "borderWidth": 0, "borderColor": "#ffffff", "shadow": 0});
        }
        engine.call("apply_edits", json!({"run_id": run, "request_id": format!("own-look{n}"), "edits": [look]}))?;
    }
    Ok(())
}

/// A small still of each visual over its moment, as a data URL, for the window's list; `each` gets its number and the
/// picture as soon as it is there. `cut` is the project of the cut video, which is copied and not touched.
#[allow(clippy::too_many_arguments)]
pub fn stills(
    job: &Job,
    cut: &Path,
    prepared: &Prepared,
    extras: Extras,
    title: &str,
    settings: &Settings,
    wanted: &[usize],
    each: &mut dyn FnMut(usize, String),
) -> Result<()> {
    const TALLEST: i64 = 640;
    std::fs::create_dir_all(&job.folder).map_err(|e| format!("WORK_FOLDER: {e}"))?;
    std::fs::copy(cut, job.project()).map_err(|e| format!("WORK_FOLDER: {e}"))?;
    let none = BTreeMap::new();
    let words = captions::corrected(&prepared.words, extras.fixes.unwrap_or(&none));
    let times = broll_times(prepared, extras.broll, extras.photos);
    let mut engine = job.open(&job.project())?;
    let run = begin(&mut engine, "B-roll")?;
    add_broll(&mut engine, &run, prepared, &words, extras, &Stage::new(prepared, title, settings), Some(wanted))?;
    end(&mut engine, &run)?;
    let clip = &prepared.clip;
    let width = (clip.width * TALLEST / clip.height.max(clip.width).max(1)).clamp(120, TALLEST);
    for n in wanted {
        let Some((start, end)) = times.get(*n).copied().flatten() else { continue };
        // Near its end everything has come in.
        let at = end - ((end - start) / 8).clamp(60_000, 250_000);
        let frames = engine.call_raw("inspect_frames", json!({"times_us": [at], "width": width}))?;
        each(*n, picture(&frames).unwrap_or_default());
    }
    engine.close();
    Ok(())
}

/// The first picture in an answer, as a data URL.
fn picture(answer: &Value) -> Option<String> {
    let images = answer["content"].as_array().into_iter().flatten();
    images
        .filter(|c| c["type"] == "image")
        .find_map(|image| Some(format!("data:{};base64,{}", image["mimeType"].as_str()?, image["data"].as_str()?)))
}

/// What the person added to a video.
#[derive(Clone, Copy, Default)]
pub struct Extras<'a> {
    pub fixes: Option<&'a BTreeMap<usize, String>>,
    pub photos: &'a [Placed],
    pub broll: &'a [Clipped],
    /// The file of the song.
    pub song: Option<&'a Path>,
}

/// Adds the captions, the title, the B-roll, the photos and the song and writes the finished video. Returns where it is.
pub fn finish(
    job: &Job,
    prepared: &Prepared,
    extras: Extras,
    title: &str,
    settings: &Settings,
    progress: Progress,
) -> Result<PathBuf> {
    let clip = &prepared.clip;
    let canvas = Canvas { width: clip.width, height: clip.height };
    // It was fine when the video was started, but the person may have taken an hour to check the words.
    files::can_save(&settings.folder)?;
    let faces = &prepared.faces;
    progress("Adding captions and title", 0.0);
    let words = captions::corrected(&prepared.words, extras.fixes.unwrap_or(&BTreeMap::new()));
    let found = captions::split(&words, look::captions(settings.look), &settings.words, prepared.duration_us);
    let mut edits = Vec::new();
    let caption_y = look::caption_y(faces, settings.look, canvas);
    if !found.is_empty() {
        let segments: Vec<Value> =
            found.iter().map(|c| json!({"startUs": c.start_us, "endUs": c.end_us, "text": c.text})).collect();
        edits.push(json!({"type": "addCaptions", "segments": segments,
            "style": look::caption_style(settings.look, canvas), "transform": {"x": 0, "y": caption_y - 0.5}}));
    }
    let title_look = look::title(title, settings.look, canvas, look::face_top(faces));
    let mut engine = job.open(&job.project())?;
    let run = begin(&mut engine, "Captions and title")?;
    if let Some(title) = &title_look {
        edits.push(json!({"type": "addText", "startUs": 0, "text": title.text, "style": title.style}));
    }
    if !edits.is_empty() {
        engine.call("apply_edits", json!({"run_id": run, "request_id": "text", "edits": edits}))?;
    }
    if let Some(title) = &title_look {
        let state = engine.call("get_state", json!({}))?;
        let id = state["tracks"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|t| t["kind"] == "text" && t["name"] != "Captions")
            .flat_map(|t| t["clips"].as_array().into_iter().flatten())
            .find_map(|c| c["id"].as_str())
            .ok_or("TOOL_FAILED: the title is missing")?;
        let fades = settings.title_fades && prepared.duration_us > 5_000_000;
        let stays = if fades { 5_000_000 } else { prepared.duration_us };
        let mut edits = vec![
            json!({"type": "trimClip", "clipId": id, "startUs": 0, "durationUs": stays}),
            json!({"type": "updateClip", "clipId": id,
                "transform": {"x": 0, "y": title.y - 0.5, "scale": 1, "rotation": 0, "opacity": 1}}),
        ];
        if fades {
            edits.push(json!({"type": "setAnimation", "clipId": id, "slot": "out",
                "animation": {"kind": "fade", "durationUs": 400_000}}));
        }
        engine.call("apply_edits", json!({"run_id": run, "request_id": "title", "edits": edits}))?;
    }
    if !extras.broll.is_empty() {
        add_broll(&mut engine, &run, prepared, &words, extras, &Stage::new(prepared, title, settings), None)?;
    }
    if !extras.photos.is_empty() {
        add_photos(&mut engine, &run, prepared, extras.photos, &|spot, size| {
            look::photo_or(spot, size, title_look.as_ref(), caption_y, settings.look, canvas)
        })?;
    }
    if let Some(song) = extras.song {
        add_song(&mut engine, &run, prepared, song)?;
    }
    end(&mut engine, &run)?;
    engine.close();

    progress("Making your video", 0.0);
    let part = files::Part::new(&settings.folder, &job.folder)?;
    let mut engine = job.open(&job.project())?;
    // The source's own size and rate at the engine's best quality. No preset: those change size, rate and loudness.
    let ask =
        json!({"path": part.file(), "resolution": clip.width.min(clip.height), "fps": clip.fps, "quality": "high"});
    engine.job("export_video", ask, &mut |done| progress("Making your video", done))?;
    engine.close();
    files::publish(&part.file(), &settings.folder, &files::stem(title, &job.source))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn phone_frame_rates_become_the_rate_they_mean() {
        for (fps, means) in [
            (29.97, 30),
            (30.0, 30),
            (28.9, 30),
            (59.94, 60),
            (58.7, 60),
            (23.976, 24),
            (25.0, 25),
            (120.0, 60),
            (15.0, 15),
            (240.0, 60),
        ] {
            assert_eq!(frame_rate(fps), means, "{fps}");
        }
    }
}
