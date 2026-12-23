//! Finds a new version on GitHub, downloads it and puts it in this one's place. Each step is a click of the person,
//! except the look for a new version when the app opens. Tauri's updater checks that the package was signed with the
//! key in `tauri.conf.json`, for exactly the version that was announced, before anything on the disk changes.
use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use breezetake_pipeline::queue::Unfinished;
use breezetake_pipeline::update::{self, MOVE_FIRST, Problem};
use serde_json::json;
use tauri::{AppHandle, Emitter, State};
use tauri_plugin_updater::{Error, Update, UpdaterExt};

use crate::App;

#[derive(Default)]
pub struct Updates {
    found: Mutex<Option<Update>>,
    /// The downloaded and checked package, kept until it is installed.
    package: Mutex<Option<Vec<u8>>>,
    /// Stops the download that is running.
    stop: Mutex<Option<Box<dyn Fn() + Send>>>,
    installing: AtomicBool,
    reopen: AtomicBool,
}

impl Updates {
    /// Nothing new is started while the app is being replaced.
    pub fn installing(&self) -> bool {
        self.installing.load(Ordering::Relaxed)
    }
}

#[derive(serde::Serialize)]
pub struct Offer {
    version: String,
    notes: Vec<String>,
}

/// True for an answer that is not JSON. A connection that breaks in the middle is a "decode" error as well.
fn not_json(error: &(dyn std::error::Error + 'static)) -> bool {
    error.is::<serde_json::Error>() || error.source().is_some_and(not_json)
}

fn problem(error: &Error) -> Problem {
    eprintln!("update: {error:?}");
    match error {
        Error::Reqwest(error) if not_json(error) => Problem::Unreadable,
        Error::Reqwest(_) => Problem::Offline,
        Error::Minisign(_)
        | Error::Base64(_)
        | Error::SignatureUtf8(_)
        | Error::SignedVersionMismatch { .. }
        | Error::MissingSignedVersion => Problem::NotGenuine,
        Error::Io(error) => Problem::from_io(error.kind()),
        Error::ReleaseNotFound
        | Error::Network(_)
        | Error::Serialization(_)
        | Error::TargetNotFound(_)
        | Error::TargetsNotFound(_) => Problem::Unreadable,
        _ => Problem::Other,
    }
}

fn plain(error: &Error) -> String {
    if let Error::PreviousAppNotRestored(kept) = error {
        return format!(
            "The update could not be put in place. Your Breezetake is now at {}. Move it to Applications.",
            kept.display()
        );
    }
    problem(error).plain().to_owned()
}

/// Asks GitHub for the newest version. None when this is the newest.
#[tauri::command]
pub async fn check_update(handle: AppHandle, updates: State<'_, Updates>) -> Result<Option<Offer>, String> {
    let builder = handle.updater_builder().timeout(Duration::from_secs(20));
    // The window as it is developed may look elsewhere. The app that people get has no such setting.
    #[cfg(not(feature = "engine"))]
    let (builder, elsewhere) = match std::env::var("BREEZETAKE_UPDATES").ok().and_then(|url| url.parse().ok()) {
        Some(url) => (builder.endpoints(vec![url]).map_err(|error| plain(&error))?, true),
        None => (builder, false),
    };
    #[cfg(feature = "engine")]
    let elsewhere = false;
    let builder = builder.configure_client(move |client| {
        // Also where GitHub sends the download on to. A connection that says nothing for a while is a broken one.
        client.https_only(!elsewhere).connect_timeout(Duration::from_secs(15)).read_timeout(Duration::from_secs(30))
    });
    let found = async { builder.build()?.check().await }.await.map_err(|error| plain(&error))?;
    let mut known = updates.found.lock().unwrap();
    let same = |a: &Update, b: &Update| a.version == b.version && a.signature == b.signature;
    if !matches!((&*known, &found), (Some(a), Some(b)) if same(a, b)) {
        *updates.package.lock().unwrap() = None;
    }
    *known = found;
    Ok(known.as_ref().map(|update| Offer {
        version: update.version.clone(),
        notes: update::notes(update.body.as_deref().unwrap_or_default()),
    }))
}

/// This app, `Breezetake.app` on a Mac.
fn this_app() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let app = if cfg!(target_os = "macos") { exe.ancestors().nth(3)? } else { &exe };
    Some(app.to_owned())
}

/// What the person has to do before this app can be replaced, if anything.
#[tauri::command(async)]
pub fn update_place() -> Option<&'static str> {
    let Some(app) = this_app() else { return Some(MOVE_FIRST) };
    let trial = app.with_file_name(format!(".breezetake-{}", std::process::id()));
    let went = std::fs::OpenOptions::new().write(true).create_new(true).open(&trial).map(drop);
    if went.is_ok() {
        let _ = std::fs::remove_file(&trial);
    }
    (!update::can_replace(&app, went.map_err(|error| error.kind()))).then_some(MOVE_FIRST)
}

/// Downloads the version that was found and checks its signature. False when it was stopped.
#[tauri::command]
pub async fn download_update(handle: AppHandle, updates: State<'_, Updates>) -> Result<bool, String> {
    if updates.package.lock().unwrap().is_some() {
        return Ok(true);
    }
    let Some(update) = updates.found.lock().unwrap().clone() else { return Err(Problem::Other.plain().to_owned()) };
    let (mut done, mut told) = (0, Instant::now());
    let tell = move |bytes: usize, total: Option<u64>| {
        done += bytes as u64;
        if told.elapsed() > Duration::from_millis(100) || Some(done) == total {
            told = Instant::now();
            let _ = handle.emit("update", json!({"done": done, "total": total}));
        }
    };
    let task = tauri::async_runtime::spawn(async move { update.download(tell, || {}).await });
    let stop = task.inner().abort_handle();
    *updates.stop.lock().unwrap() = Some(Box::new(move || stop.abort()));
    let went = task.await;
    *updates.stop.lock().unwrap() = None;
    match went {
        Ok(Ok(package)) => {
            *updates.package.lock().unwrap() = Some(package);
            Ok(true)
        }
        Ok(Err(error)) => Err(plain(&error)),
        Err(_) => Ok(false),
    }
}

#[tauri::command]
pub fn stop_update(updates: State<Updates>) {
    if let Some(stop) = &*updates.stop.lock().unwrap() {
        stop();
    }
}

/// Puts the downloaded version in this one's place and opens it. Says what is unfinished instead when a video is being
/// made, or when words and photos would be lost and the person did not say that this is all right (`lose`).
#[tauri::command]
pub async fn install_update(
    handle: AppHandle,
    app: State<'_, App>,
    updates: State<'_, Updates>,
    lose: bool,
) -> Result<Option<&'static str>, String> {
    if updates.installing.swap(true, Ordering::Relaxed) {
        return Ok(None);
    }
    let went = match app.queue.unfinished() {
        Some(Unfinished::Video) => Ok(Some("video")),
        Some(Unfinished::Words) if !lose => Ok(Some("words")),
        _ => replace(&updates).await.map(|()| None),
    };
    match &went {
        // From here the app closes as usual, which also stops the engine, and `reopen` opens the new one.
        Ok(None) => {
            updates.reopen.store(true, Ordering::Relaxed);
            handle.exit(0);
        }
        _ => updates.installing.store(false, Ordering::Relaxed),
    }
    went
}

async fn replace(updates: &Updates) -> Result<(), String> {
    let nothing = || Problem::Other.plain().to_owned();
    let update = updates.found.lock().unwrap().clone().ok_or_else(nothing)?;
    let package = updates.package.lock().unwrap().take().ok_or_else(nothing)?;
    let (went, package) = tauri::async_runtime::spawn_blocking(move || {
        // There are no packages for other systems.
        let went = if cfg!(target_os = "macos") { update.install(&package) } else { Err(Error::UnsupportedOs) };
        (went, package)
    })
    .await
    .map_err(|_| nothing())?;
    went.map_err(|error| {
        *updates.package.lock().unwrap() = Some(package);
        plain(&error)
    })
}

/// Opens the new version once this one is gone, the way the Finder does. Called when the app has closed everything.
pub fn reopen(updates: &Updates) {
    let Some(app) = this_app().filter(|_| cfg!(target_os = "macos") && updates.reopen.load(Ordering::Relaxed)) else {
        return;
    };
    // The numbers are 0.1 seconds: after 20 it is opened in any case.
    let wait = r#"for i in $(seq 200); do kill -0 "$1" 2>/dev/null || break; sleep 0.1; done; exec /usr/bin/open "$2""#;
    let _ = std::process::Command::new("/bin/sh")
        .args(["-c", wait, "sh", &std::process::id().to_string()])
        .arg(app)
        .stdin(std::process::Stdio::null())
        .spawn();
}
