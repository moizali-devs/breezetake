#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
//! The window of Talking Cut. The same program is also the video engine: started with `mcp` it serves one project
//! to the window's pipeline (`crates/pipeline/src/engine.rs`), and with `fetch-models` it downloads the models.
#[cfg(feature = "engine")]
mod engine;

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::Duration;

use serde_json::{Value, json};
use talking_cut_pipeline::engine::EngineConfig;
use talking_cut_pipeline::photos;
use talking_cut_pipeline::queue::{PhotoStatus, Queue, Status, View};
use talking_cut_pipeline::settings::Settings;
use tauri::{AppHandle, DragDropEvent, Emitter, Manager, PhysicalPosition, RunEvent, State, Window, WindowEvent};
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons};
use tauri_plugin_opener::OpenerExt;

struct App {
    queue: Queue,
    settings: Mutex<Settings>,
    settings_file: PathBuf,
}

const VIDEOS: [&str; 8] = ["mov", "mp4", "m4v", "mkv", "webm", "avi", "mts", "3gp"];

#[tauri::command]
fn view(app: State<App>) -> View {
    app.queue.view()
}

#[tauri::command]
fn picture(app: State<App>, id: u64) -> Option<String> {
    app.queue.picture(id)
}

#[tauri::command]
fn photo_picture(app: State<App>, id: u64, photo: u64) -> Option<String> {
    app.queue.photo_picture(id, photo)
}

#[tauri::command]
fn add_photos(app: State<App>, id: u64, paths: Vec<PathBuf>) -> bool {
    app.queue.add_photos(id, paths)
}

#[tauri::command]
fn remove_photo(app: State<App>, id: u64, photo: u64) {
    app.queue.remove_photo(id, photo);
}

#[tauri::command]
fn place_photo(app: State<App>, id: u64, photo: u64, word: Option<usize>, seconds: u32) {
    app.queue.place_photo(id, photo, word, seconds);
}

#[tauri::command]
fn pick_photos(handle: AppHandle, id: u64) {
    let picked = handle.clone();
    handle.dialog().file().add_filter("Photos", &photos::TYPES).set_title("Choose photos").pick_files(move |files| {
        let paths = files.into_iter().flatten().filter_map(|file| file.into_path().ok()).collect();
        picked.state::<App>().queue.add_photos(id, paths);
    });
}

#[tauri::command]
fn set_title(app: State<App>, id: u64, title: String) {
    app.queue.set_title(id, title);
}

#[tauri::command]
fn start(app: State<App>, id: Option<u64>) {
    let settings = app.settings.lock().unwrap().clone();
    app.queue.start(id, &settings);
}

#[tauri::command]
fn cancel(app: State<App>, id: u64) {
    app.queue.cancel(id);
}

#[tauri::command]
fn remove(app: State<App>, id: u64) {
    app.queue.remove(id);
}

#[tauri::command]
fn retry_setup(app: State<App>) {
    app.queue.retry_setup();
}

#[tauri::command]
fn words(app: State<App>, id: u64) -> Value {
    json!(app.queue.words(id))
}

#[tauri::command]
fn words_checked(app: State<App>, id: u64, fixes: HashMap<usize, String>) {
    app.queue.words_checked(id, fixes);
}

#[tauri::command]
fn settings(app: State<App>) -> Settings {
    app.settings.lock().unwrap().clone()
}

/// Keeps the options and returns them as saved. The folder is only changed by `pick_folder`.
#[tauri::command]
fn save_settings(app: State<App>, settings: Settings) -> Settings {
    let mut saved = app.settings.lock().unwrap();
    let folder = std::mem::take(&mut saved.folder);
    *saved = Settings { folder, ..settings };
    saved.tidy();
    let _ = saved.save(&app.settings_file);
    saved.clone()
}

#[tauri::command]
fn pick_videos(handle: AppHandle) {
    let picked = handle.clone();
    handle.dialog().file().add_filter("Videos", &VIDEOS).set_title("Choose videos").pick_files(move |files| {
        let paths = files.into_iter().flatten().filter_map(|file| file.into_path().ok()).collect();
        picked.state::<App>().queue.add(paths);
    });
}

#[tauri::command]
fn pick_folder(handle: AppHandle) {
    let picked = handle.clone();
    handle.dialog().file().set_title("Where should finished videos go?").pick_folder(move |folder| {
        let Some(folder) = folder.and_then(|folder| folder.into_path().ok()) else { return };
        let app = picked.state::<App>();
        let mut settings = app.settings.lock().unwrap();
        settings.folder = folder;
        let _ = settings.save(&app.settings_file);
        let _ = picked.emit("settings", settings.clone());
    });
}

/// Shows the finished video in Finder. False when it is gone.
#[tauri::command]
fn reveal(handle: AppHandle, app: State<App>, id: u64) -> bool {
    let Some(file) = app.queue.output(id).filter(|file| file.is_file()) else { return false };
    handle.opener().reveal_item_in_dir(file).is_ok()
}

/// Files over the window, and where on the page they are.
#[derive(Clone, serde::Serialize)]
struct Dragged {
    photos: Vec<PathBuf>,
    videos: bool,
    at: (f64, f64),
}

impl Dragged {
    fn new(window: &Window, paths: &[PathBuf], position: &PhysicalPosition<f64>) -> Self {
        let photos: Vec<_> = paths.iter().filter(|path| photos::is_photo(path)).cloned().collect();
        Self { videos: photos.len() < paths.len(), photos, at: spot(window, position) }
    }
}

/// The place on the page. macOS gives it in points already, whatever the type says; Windows in pixels.
fn spot(window: &Window, position: &PhysicalPosition<f64>) -> (f64, f64) {
    let scale = if cfg!(target_os = "macos") { 1.0 } else { window.scale_factor().unwrap_or(1.0) };
    (position.x / scale, position.y / scale)
}

/// Gives every video `title` and starts them once they are open. `photos` go to the first video, spread over its words.
fn press_start(handle: &AppHandle, title: &str, photos: Vec<PathBuf>) {
    let app = handle.state::<App>();
    loop {
        std::thread::sleep(Duration::from_millis(500));
        let cards = app.queue.view().cards;
        if !cards.is_empty() && cards.iter().all(|card| card.status != Status::Opening) {
            cards.iter().for_each(|card| app.queue.set_title(card.id, title.to_owned()));
            let first = cards[0].id;
            let placing = !photos.is_empty();
            app.queue.add_photos(first, photos);
            let settings = app.settings.lock().unwrap().clone();
            app.queue.start(None, &settings);
            if placing {
                place_evenly(&app.queue, first);
            }
            return;
        }
    }
}

fn place_evenly(queue: &Queue, id: u64) {
    loop {
        std::thread::sleep(Duration::from_millis(500));
        let Some(card) = queue.view().cards.into_iter().find(|card| card.id == id) else { return };
        let opening = card.photos.iter().any(|photo| photo.status == PhotoStatus::Opening);
        match card.status {
            Status::Checking if !opening => {
                let words = queue.words(id).len();
                for (i, photo) in card.photos.iter().enumerate() {
                    queue.place_photo(id, photo.id, Some(words * i / card.photos.len()), photo.seconds);
                }
                return queue.words_checked(id, HashMap::new());
            }
            Status::Done | Status::Failed | Status::Unusable => return,
            _ => {}
        }
    }
}

fn engine_config(data: PathBuf) -> EngineConfig {
    #[cfg(feature = "engine")]
    {
        let exe = std::env::current_exe().unwrap_or_default();
        EngineConfig { exe, data, fetches: true, env: Vec::new() }
    }
    #[cfg(not(feature = "engine"))]
    {
        let set = |name: &str| std::env::var(name).ok().filter(|value| !value.is_empty());
        let home = set("TALKING_CUT_ENGINE_HOME").map(|home| ("USERPROFILE".to_owned(), home));
        let exe = set("TALKING_CUT_ENGINE").unwrap_or_default().into();
        EngineConfig { exe, data, fetches: false, env: home.into_iter().collect() }
    }
}

fn main() {
    #[cfg(feature = "engine")]
    if engine::serve() {
        return;
    }
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .setup(|tauri| {
            // Tests keep their files away from the person's own.
            let own = std::env::var_os("TALKING_CUT_DATA").map(PathBuf::from);
            let data = own.clone().map_or_else(|| tauri.path().app_data_dir(), Ok)?;
            let cache = own.map_or_else(|| tauri.path().app_cache_dir(), |own| Ok(own.join("cache")))?;
            std::fs::create_dir_all(&data)?;
            let videos = tauri.path().video_dir().or_else(|_| tauri.path().home_dir())?;
            let settings_file = data.join("settings.json");
            let settings = Settings::load(&settings_file, videos.join("Talking Cut"));
            let handle = tauri.handle().clone();
            let queue = Queue::new(engine_config(data.join("engine")), cache.join("jobs"), move || {
                let _ = handle.emit("changed", ());
            });
            // Videos named on the command line are added like dropped ones.
            let named = std::env::args_os().skip(1).map(PathBuf::from).filter(|path| path.is_file());
            let (photos, videos): (Vec<_>, Vec<_>) = named.partition(|path| photos::is_photo(path));
            queue.add(videos);
            tauri.manage(App { queue, settings: Mutex::new(settings), settings_file });
            // The test of the packaged app (tests/mac/test.sh) has nobody to press the button.
            if let Ok(title) = std::env::var("TALKING_CUT_START") {
                let handle = tauri.handle().clone();
                std::thread::spawn(move || press_start(&handle, &title, photos));
            }
            Ok(())
        })
        .on_window_event(|window, event| match event {
            WindowEvent::DragDrop(DragDropEvent::Enter { paths, position }) => {
                let _ = window.emit("dragging", Dragged::new(window, paths, position));
            }
            WindowEvent::DragDrop(DragDropEvent::Over { position }) => {
                let _ = window.emit("dragged", spot(window, position));
            }
            WindowEvent::DragDrop(DragDropEvent::Leave) => drop(window.emit("dragging", ())),
            WindowEvent::DragDrop(DragDropEvent::Drop { paths, position }) => {
                let dragged = Dragged::new(window, paths, position);
                let videos: Vec<_> = paths.iter().filter(|path| !photos::is_photo(path)).cloned().collect();
                let _ = window.emit("dragging", ());
                if !videos.is_empty() {
                    window.state::<App>().queue.add(videos);
                }
                // Which card they fell on is for the page to say.
                if !dragged.photos.is_empty() {
                    let _ = window.emit("photos-dropped", dragged);
                }
            }
            WindowEvent::CloseRequested { api, .. } if window.state::<App>().queue.busy() => {
                api.prevent_close();
                let handle = window.app_handle().clone();
                window
                    .dialog()
                    .message("A video is still being made. If you quit now, it stops. Your original videos are safe.")
                    .title("Quit Talking Cut?")
                    .buttons(MessageDialogButtons::OkCancelCustom("Quit".into(), "Keep going".into()))
                    .show(move |quit| {
                        if quit {
                            handle.exit(0);
                        }
                    });
            }
            _ => {}
        })
        .invoke_handler(tauri::generate_handler![
            view,
            picture,
            set_title,
            photo_picture,
            add_photos,
            remove_photo,
            place_photo,
            pick_photos,
            start,
            cancel,
            remove,
            retry_setup,
            words,
            words_checked,
            settings,
            save_settings,
            pick_videos,
            pick_folder,
            reveal
        ])
        .build(tauri::generate_context!())
        .expect("starting Talking Cut")
        .run(|handle, event| {
            if let RunEvent::Exit = event {
                handle.state::<App>().queue.close();
            }
        });
}
