#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
//! The window of Breezetake. The same program is also the video engine: started with `mcp` it serves one project
//! to the window's pipeline (`crates/pipeline/src/engine.rs`), and with `fetch-models` it downloads the models.
#[cfg(feature = "engine")]
mod engine;
mod songs;
mod update;

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use breezetake_pipeline::engine::EngineConfig;
use breezetake_pipeline::look::Spot;
use breezetake_pipeline::preview::Preview;
use breezetake_pipeline::queue::{PhotoStatus, Queue, Status, Unfinished, View};
use breezetake_pipeline::settings::Settings;
use breezetake_pipeline::songs::{AUDIO, Rows, Songs, is_audio};
use breezetake_pipeline::{errors, files, photos};
use serde_json::{Value, json};
use tauri::{
    AppHandle, DragDropEvent, Emitter, LogicalPosition, LogicalSize, Manager, PhysicalPosition, RunEvent, State,
    WebviewWindow, Window, WindowEvent,
};
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_opener::OpenerExt;

use update::Updates;

struct App {
    queue: Queue,
    settings: Mutex<Settings>,
    settings_file: PathBuf,
    /// The list of songs is open, so a video that is dropped is there for its sound.
    choosing: AtomicBool,
}

impl App {
    fn options(&self) -> Settings {
        self.settings.lock().unwrap().clone()
    }

    /// Adds videos. The page says which of them were in the list already.
    fn add(&self, handle: &AppHandle, videos: Vec<PathBuf>) {
        let here = self.queue.add(videos);
        if !here.is_empty() {
            let _ = handle.emit("already", here);
        }
    }
}

const VIDEOS: [&str; 8] = ["mov", "mp4", "m4v", "mkv", "webm", "avi", "mts", "3gp"];

#[tauri::command]
fn view(app: State<App>) -> View {
    app.queue.view(&app.options())
}

#[tauri::command]
fn picture(app: State<App>, id: u64) -> Option<String> {
    app.queue.picture(id)
}

/// What to draw over the video while it is not made yet.
#[tauri::command]
fn preview(app: State<App>, id: u64) -> Option<Preview> {
    app.queue.preview(id, &app.options())
}

#[tauri::command]
fn sound(app: State<App>, id: u64) -> Vec<f32> {
    app.queue.sound(id)
}

/// The original and the finished video, for the page to play. It may read these files and no others.
#[tauri::command]
fn films(handle: AppHandle, app: State<App>, id: u64) -> (Option<PathBuf>, Option<PathBuf>) {
    let open = |file: Option<PathBuf>| {
        file.filter(|file| file.is_file() && handle.asset_protocol_scope().allow_file(file).is_ok())
    };
    (open(app.queue.source(id)), open(app.queue.output(id)))
}

/// The app's copy of a photo, for the page to show it as sharp as it is.
#[tauri::command]
fn photo_file(handle: AppHandle, app: State<App>, id: u64, photo: u64) -> Option<PathBuf> {
    let file = app.queue.photo_file(id, photo)?;
    handle.asset_protocol_scope().allow_file(&file).ok().map(|()| file)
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
fn move_photo(app: State<App>, id: u64, photo: u64, spot: Option<Spot>) {
    app.queue.move_photo(id, photo, spot);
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
fn pick_broll(handle: AppHandle, id: u64) {
    let picked = handle.clone();
    let types: Vec<&str> = photos::TYPES.into_iter().chain(VIDEOS).collect();
    handle.dialog().file().add_filter("Pictures and videos", &types).set_title("Choose pictures or videos").pick_files(
        move |files| {
            let paths: Vec<PathBuf> = files.into_iter().flatten().filter_map(|file| file.into_path().ok()).collect();
            if !paths.is_empty() {
                picked.state::<App>().queue.add_broll(id, paths);
            }
        },
    );
}

#[tauri::command]
fn add_broll_card(app: State<App>, id: u64) {
    app.queue.add_broll(id, Vec::new());
}

#[tauri::command]
fn place_broll(app: State<App>, id: u64, shot: u64, from: usize, to: usize) {
    app.queue.place_broll(id, shot, from, to);
}

#[tauri::command]
fn swap_broll(app: State<App>, id: u64, shot: u64) {
    app.queue.swap_broll(id, shot);
}

#[tauri::command]
fn turn_broll(app: State<App>, id: u64, shot: u64, on: bool) {
    app.queue.turn_broll(id, shot, on);
}

#[tauri::command]
fn broll_picture(app: State<App>, id: u64, shot: u64) -> Option<String> {
    app.queue.broll_picture(id, shot)
}

#[tauri::command(async)]
fn songs(app: State<App>) -> Rows {
    app.queue.songs()
}

/// Asks GitHub for the newest list of songs.
#[tauri::command]
fn check_songs(app: State<App>) {
    app.queue.check_songs();
}

#[tauri::command]
fn choosing_song(app: State<App>, open: bool) {
    app.choosing.store(open, Ordering::Relaxed);
}

#[tauri::command(async)]
fn choose_song(app: State<App>, id: u64, song: String) {
    app.queue.choose_song(id, &song);
}

#[tauri::command(async)]
fn add_song(app: State<App>, id: u64, path: PathBuf) {
    app.queue.add_song(id, path);
}

#[tauri::command]
fn pick_song(handle: AppHandle, id: u64) {
    let picked = handle.clone();
    let kinds: Vec<&str> = AUDIO.into_iter().chain(VIDEOS).collect();
    let dialog = handle.dialog().file().add_filter("Songs and videos", &kinds).set_title("Choose a song");
    dialog.pick_file(move |file| {
        if let Some(path) = file.and_then(|file| file.into_path().ok()) {
            picked.state::<App>().queue.add_song(id, path);
        }
    });
}

#[tauri::command(async)]
fn remove_song(app: State<App>, id: u64) {
    app.queue.remove_song(id);
}

/// Takes one of the person's own songs off the list.
#[tauri::command(async)]
fn forget_song(app: State<App>, song: String) {
    app.queue.forget_song(&song);
}

/// The file of a video's song, for the page to play.
#[tauri::command(async)]
fn song_file(handle: AppHandle, app: State<App>, id: u64) -> Option<PathBuf> {
    let file = app.queue.song_file(id)?;
    handle.asset_protocol_scope().allow_file(&file).ok().map(|()| file)
}

#[tauri::command]
fn set_title(app: State<App>, id: u64, title: String) {
    app.queue.set_title(id, title);
}

/// Starts one video or every one that is ready, unless finished videos cannot be saved: then it says why. Not on the
/// window's own thread, because a folder on a network can take a while to answer.
#[tauri::command(async)]
fn start(app: State<App>, updates: State<Updates>, id: Option<u64>, no_song: Option<bool>) -> Result<(), String> {
    if updates.installing() {
        return Err("Breezetake is being updated. It opens again in a moment.".to_owned());
    }
    let settings = app.options();
    files::can_save(&settings.folder).map_err(|error| errors::plain(&error))?;
    match id {
        // Its song could not be had, and the person wants the video all the same.
        Some(id) if no_song == Some(true) => app.queue.start_without_song(id, &settings),
        _ => app.queue.start(id, &settings),
    }
    Ok(())
}

#[tauri::command]
fn cancel(app: State<App>, id: u64) {
    app.queue.cancel(id);
}

#[tauri::command]
fn remove(app: State<App>, id: u64) {
    app.queue.remove(id);
}

/// Puts a video back that was just removed. False when it is too late.
#[tauri::command]
fn restore(app: State<App>, id: u64) -> bool {
    app.queue.restore(id)
}

#[tauri::command]
fn retry_setup(app: State<App>) {
    app.queue.retry_setup();
}

#[tauri::command]
fn words(app: State<App>, id: u64) -> Value {
    json!(app.queue.words(id))
}

/// Changes a word in the captions; without `text` it is as it was heard.
#[tauri::command]
fn fix_word(app: State<App>, id: u64, word: usize, text: Option<String>) {
    app.queue.fix_word(id, word, text);
}

#[tauri::command]
fn words_checked(app: State<App>, id: u64) {
    app.queue.words_checked(id);
}

/// The person was asked and wants to quit.
#[tauri::command]
fn quit(handle: AppHandle) {
    handle.exit(0);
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
        picked.state::<App>().add(&picked, paths);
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
    /// A sound file, or a video while the list of songs is open.
    song: Option<PathBuf>,
    videos: bool,
    at: (f64, f64),
}

impl Dragged {
    fn new(window: &Window, paths: &[PathBuf], position: &PhysicalPosition<f64>) -> Self {
        let choosing = window.state::<App>().choosing.load(Ordering::Relaxed);
        let song = |path: &&PathBuf| is_audio(path) || (choosing && !photos::is_photo(path));
        Self {
            photos: paths.iter().filter(|path| photos::is_photo(path)).cloned().collect(),
            song: paths.iter().find(song).cloned(),
            videos: !choosing && paths.iter().any(|path| is_video(path)),
            at: spot(window, position),
        }
    }
}

/// Everything that is no photo and no sound is taken for a video; the engine says whether it is one.
fn is_video(path: &Path) -> bool {
    !photos::is_photo(path) && !is_audio(path)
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
        let cards = app.queue.view(&app.options()).cards;
        if !cards.is_empty() && cards.iter().all(|card| card.status != Status::Opening) {
            cards.iter().for_each(|card| app.queue.set_title(card.id, title.to_owned()));
            let first = cards[0].id;
            let placing = !photos.is_empty();
            app.queue.add_photos(first, photos);
            app.queue.start(None, &app.options());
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
        let Some(card) = queue.view(&Settings::default()).cards.into_iter().find(|card| card.id == id) else { return };
        let opening = card.photos.iter().any(|photo| photo.status == PhotoStatus::Opening);
        match card.status {
            Status::Checking if !opening => {
                let words = queue.words(id).len();
                for (i, photo) in card.photos.iter().enumerate() {
                    queue.place_photo(id, photo.id, Some(words * i / card.photos.len()), photo.seconds);
                }
                return queue.words_checked(id);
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
        let home = set("BREEZETAKE_ENGINE_HOME").map(|home| ("USERPROFILE".to_owned(), home));
        let exe = set("BREEZETAKE_ENGINE").unwrap_or_default().into();
        EngineConfig { exe, data, fetches: false, env: home.into_iter().collect() }
    }
}

/// Up to version 0.2.0 the app had another name and kept its files, 1.3 GB of speech tools among them, under it.
const OLD_NAME: &str = "Talking Cut";
fn move_in(data: &Path) {
    let old = data.with_file_name("local.talkingcut.desktop");
    if !data.exists() && old.is_dir() {
        let _ = std::fs::rename(old, data);
    }
}

/// The menus of a Mac app. What they do beyond the usual is done by the page.
#[cfg(target_os = "macos")]
fn menus(handle: &AppHandle) -> tauri::Result<tauri::menu::Menu<tauri::Wry>> {
    use tauri::menu::{MenuBuilder, MenuItemBuilder, SubmenuBuilder};
    let item = |id: &str, text: &str, keys: &str| {
        let item = MenuItemBuilder::with_id(id, text);
        if keys.is_empty() { item.build(handle) } else { item.accelerator(keys).build(handle) }
    };
    let app = SubmenuBuilder::new(handle, "Breezetake")
        .item(&item("about", "About Breezetake", "")?)
        .item(&item("updates", "Check for Updates\u{2026}", "")?)
        .separator()
        .services()
        .separator()
        .hide()
        .hide_others()
        .show_all()
        .separator()
        .item(&item("quit", "Quit Breezetake", "Cmd+Q")?)
        .build()?;
    let file = SubmenuBuilder::new(handle, "File")
        .item(&item("add", "Add Videos\u{2026}", "Cmd+O")?)
        .item(&item("photos", "Add Photos\u{2026}", "Cmd+Shift+O")?)
        .separator()
        .item(&item("make", "Make Video", "Cmd+Return")?)
        .item(&item("reveal", "Show in Finder", "Cmd+Shift+R")?)
        .separator()
        // Its keys, Cmd and Backspace, are the page's: in a text field they delete text.
        .item(&item("remove", "Remove Video from List", "")?)
        .separator()
        .close_window()
        .build()?;
    let edit =
        SubmenuBuilder::new(handle, "Edit").undo().redo().separator().cut().copy().paste().select_all().build()?;
    let view = SubmenuBuilder::new(handle, "View").fullscreen().build()?;
    let window = SubmenuBuilder::new(handle, "Window").minimize().maximize().build()?;
    MenuBuilder::new(handle).items(&[&app, &file, &edit, &view, &window]).build()
}

/// Makes the window smaller when the screen, without its menu bar and Dock or taskbar, has no room for all of it.
fn fit_screen(window: &WebviewWindow) -> tauri::Result<()> {
    let Some(monitor) = window.current_monitor()? else { return Ok(()) };
    let area = monitor.work_area().size.to_logical::<f64>(monitor.scale_factor());
    let size = window.inner_size()?.to_logical::<f64>(monitor.scale_factor());
    let room = LogicalSize::new(area.width - 24.0, area.height - 48.0);
    if size.width > room.width || size.height > room.height {
        let size = LogicalSize::new(size.width.min(room.width), size.height.min(room.height));
        let corner = monitor.work_area().position.to_logical::<f64>(monitor.scale_factor());
        window.set_size(size)?;
        // `center` would still count with the size of before.
        window.set_position(LogicalPosition::new(
            corner.x + (area.width - size.width) / 2.0,
            corner.y + (area.height - size.height) / 4.0,
        ))?;
    }
    Ok(())
}

fn main() {
    #[cfg(feature = "engine")]
    if engine::serve() {
        return;
    }
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(Updates::default())
        .setup(|tauri| {
            // Tests keep their files away from the person's own.
            let own = std::env::var_os("BREEZETAKE_DATA").map(PathBuf::from);
            if own.is_none() {
                move_in(&tauri.path().app_data_dir()?);
            }
            let data = own.clone().map_or_else(|| tauri.path().app_data_dir(), Ok)?;
            let cache = own.map_or_else(|| tauri.path().app_cache_dir(), |own| Ok(own.join("cache")))?;
            std::fs::create_dir_all(&data)?;
            let videos = tauri.path().video_dir().or_else(|_| tauri.path().home_dir())?;
            let settings_file = data.join("settings.json");
            let mut settings = Settings::load(&settings_file, videos.join("Breezetake"));
            if settings.folder == videos.join(OLD_NAME) {
                settings.folder = videos.join("Breezetake");
            }
            let handle = tauri.handle().clone();
            let songs = Songs::new(data.join("songs"), Box::new(songs::get));
            let queue = Queue::new(engine_config(data.join("engine")), cache.join("jobs"), songs, move || {
                let _ = handle.emit("changed", ());
            });
            // Videos named on the command line are added like dropped ones.
            let named = std::env::args_os().skip(1).map(PathBuf::from).filter(|path| path.is_file());
            let (photos, videos): (Vec<_>, Vec<_>) = named.partition(|path| photos::is_photo(path));
            queue.add(videos);
            tauri.manage(App {
                queue,
                settings: Mutex::new(settings),
                settings_file,
                choosing: AtomicBool::new(false),
            });
            #[cfg(target_os = "macos")]
            {
                tauri.set_menu(menus(tauri.handle())?)?;
                tauri.on_menu_event(|handle, event| match event.id().as_ref() {
                    // Closing the window asks first when a video is being made.
                    "quit" => drop(handle.get_webview_window("main").map(|window| window.close())),
                    other => drop(handle.emit("menu", other.to_owned())),
                });
            }
            if let Some(window) = tauri.get_webview_window("main") {
                fit_screen(&window)?;
            }
            // The test of the packaged app (tests/mac/test.sh) has nobody to press the button.
            if let Ok(title) = std::env::var("BREEZETAKE_START") {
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
                let _ = window.emit("dragging", ());
                if dragged.videos {
                    let videos = paths.iter().filter(|path| is_video(path)).cloned().collect();
                    window.state::<App>().add(window.app_handle(), videos);
                }
                // Which card they fell on is for the page to say.
                if dragged.song.is_some() {
                    let _ = window.emit("song-dropped", dragged.clone());
                }
                if !dragged.photos.is_empty() {
                    let _ = window.emit("photos-dropped", dragged);
                }
            }
            WindowEvent::CloseRequested { api, .. } => {
                // The page asks, with staying as the answer that Return and Esc give.
                if let Some(unfinished) = window.state::<App>().queue.unfinished() {
                    api.prevent_close();
                    let _ = window.unminimize();
                    let _ = window.set_focus();
                    let _ = window.emit("quit", unfinished == Unfinished::Words);
                }
            }
            _ => {}
        })
        .invoke_handler(tauri::generate_handler![
            view,
            picture,
            set_title,
            preview,
            sound,
            films,
            photo_file,
            photo_picture,
            add_photos,
            remove_photo,
            place_photo,
            move_photo,
            pick_photos,
            pick_broll,
            add_broll_card,
            place_broll,
            swap_broll,
            turn_broll,
            broll_picture,
            songs,
            check_songs,
            choosing_song,
            choose_song,
            add_song,
            pick_song,
            remove_song,
            forget_song,
            song_file,
            start,
            cancel,
            remove,
            restore,
            retry_setup,
            words,
            fix_word,
            words_checked,
            quit,
            settings,
            save_settings,
            pick_videos,
            pick_folder,
            reveal,
            update::check_update,
            update::update_place,
            update::download_update,
            update::stop_update,
            update::install_update
        ])
        .build(tauri::generate_context!())
        .expect("starting Breezetake")
        .run(|handle, event| {
            if let RunEvent::Exit = event {
                handle.state::<App>().queue.close();
                update::reopen(&handle.state::<Updates>());
            }
        });
}
