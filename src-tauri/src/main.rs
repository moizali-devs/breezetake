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
use talking_cut_pipeline::queue::{Queue, Status, View};
use talking_cut_pipeline::settings::Settings;
use tauri::{AppHandle, DragDropEvent, Emitter, Manager, RunEvent, State, WindowEvent};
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

/// Gives every video `title` and starts them once they are open.
fn press_start(handle: &AppHandle, title: &str) {
    let app = handle.state::<App>();
    loop {
        std::thread::sleep(Duration::from_millis(500));
        let cards = app.queue.view().cards;
        if !cards.is_empty() && cards.iter().all(|card| card.status != Status::Opening) {
            cards.iter().for_each(|card| app.queue.set_title(card.id, title.to_owned()));
            let settings = app.settings.lock().unwrap().clone();
            return app.queue.start(None, &settings);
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
            queue.add(std::env::args_os().skip(1).map(PathBuf::from).filter(|path| path.is_file()).collect());
            tauri.manage(App { queue, settings: Mutex::new(settings), settings_file });
            // The test of the packaged app (scripts/test-mac.sh) has nobody to press the button.
            if let Ok(title) = std::env::var("TALKING_CUT_START") {
                let handle = tauri.handle().clone();
                std::thread::spawn(move || press_start(&handle, &title));
            }
            Ok(())
        })
        .on_window_event(|window, event| match event {
            WindowEvent::DragDrop(DragDropEvent::Enter { .. }) => drop(window.emit("dragging", true)),
            WindowEvent::DragDrop(DragDropEvent::Leave) => drop(window.emit("dragging", false)),
            WindowEvent::DragDrop(DragDropEvent::Drop { paths, .. }) => {
                let _ = window.emit("dragging", false);
                window.state::<App>().queue.add(paths.clone());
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
