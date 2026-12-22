//! The videos in the window: one is worked on at a time, the others wait.
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::Duration;

use serde::Serialize;

use crate::engine::{CANCELLED, EngineConfig};
use crate::settings::Settings;
use crate::stages::{self, Clip, Job, Prepared};
use crate::{Word, errors, models};

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    /// Being looked at after the drop.
    Opening,
    /// Waiting for the button.
    Ready,
    Waiting,
    Working,
    /// The person checks the words.
    Checking,
    Done,
    Failed,
    /// Not a video; it can only be removed.
    Unusable,
}

#[derive(Clone, Debug, Serialize)]
pub struct Card {
    pub id: u64,
    pub name: String,
    pub title: String,
    pub status: Status,
    /// What is happening now, in plain words.
    pub stage: String,
    pub progress: f32,
    pub error: Option<String>,
    pub clip: Option<Clip>,
    pub has_picture: bool,
    pub output: Option<PathBuf>,
    /// How long the cut video is, once known.
    pub cut_us: Option<i64>,
}

struct Entry {
    card: Card,
    source: PathBuf,
    picture: Option<String>,
    cancel: Arc<AtomicBool>,
    prepared: Option<Prepared>,
    /// The checked words; set once the person is done with them.
    fixes: Option<HashMap<usize, String>>,
    /// The options when the video was started, so changing one later does not mix two looks.
    settings: Option<Settings>,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum SetupStatus {
    Ready,
    Downloading,
    Failed,
}

#[derive(Clone, Debug, Serialize)]
pub struct Setup {
    pub status: SetupStatus,
    pub progress: f32,
    pub error: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct View {
    pub setup: Setup,
    pub cards: Vec<Card>,
}

struct State {
    setup: Setup,
    entries: Vec<Entry>,
    closing: bool,
}

type Notify = Box<dyn Fn() + Send + Sync>;

struct Shared {
    engine: EngineConfig,
    /// Every job gets a folder of its own in here.
    work: PathBuf,
    state: Mutex<State>,
    wake: Condvar,
    notify: Notify,
    /// Stops the model download when the app closes.
    stop_setup: Arc<AtomicBool>,
}

pub struct Queue {
    shared: Arc<Shared>,
    next: AtomicU64,
    /// Held while the app runs, so a second copy of it leaves this one's job folders alone.
    alone: Option<std::fs::File>,
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|broken| broken.into_inner())
    }

    fn change(&self, id: u64, change: impl FnOnce(&mut Entry)) {
        if let Some(entry) = self.lock().entries.iter_mut().find(|e| e.card.id == id) {
            change(entry);
        }
        self.wake.notify_all();
        (self.notify)();
    }

    fn job(&self, entry: &Entry, kind: &str) -> Job {
        Job {
            engine: self.engine.clone(),
            source: entry.source.clone(),
            folder: self.work.join(format!("{}-{}-{kind}", std::process::id(), entry.card.id)),
            cancel: entry.cancel.clone(),
        }
    }

    fn setup(&self) {
        {
            let mut state = self.lock();
            state.setup = Setup { status: SetupStatus::Downloading, progress: 0.0, error: None };
        }
        (self.notify)();
        let result = models::fetch(&self.engine, &self.stop_setup, &mut |done| {
            self.lock().setup.progress = done;
            (self.notify)();
        });
        self.lock().setup = match result {
            Ok(()) => Setup { status: SetupStatus::Ready, progress: 1.0, error: None },
            Err(error) => {
                self.log(&error);
                Setup { status: SetupStatus::Failed, progress: 0.0, error: Some(errors::plain(&error)) }
            }
        };
        self.wake.notify_all();
        (self.notify)();
    }

    /// The engine's own words, for whoever helps with a problem.
    fn log(&self, error: &str) {
        use std::io::Write;
        let file = std::fs::OpenOptions::new().create(true).append(true).open(self.work.join("problems.log"));
        if let Ok(mut file) = file {
            let _ = writeln!(file, "{error}");
        }
    }
}

impl Queue {
    pub fn new(engine: EngineConfig, work: PathBuf, notify: impl Fn() + Send + Sync + 'static) -> Self {
        let _ = std::fs::create_dir_all(&work);
        let alone = std::fs::File::create(work.join("open.lock")).ok().filter(|lock| lock.try_lock().is_ok());
        if alone.is_some() {
            clear(&work);
        }
        let ready = models::installed(&engine);
        let status = if ready { SetupStatus::Ready } else { SetupStatus::Downloading };
        let shared = Arc::new(Shared {
            engine,
            work,
            state: Mutex::new(State {
                setup: Setup { status, progress: 0.0, error: None },
                entries: Vec::new(),
                closing: false,
            }),
            wake: Condvar::new(),
            notify: Box::new(notify),
            stop_setup: Arc::default(),
        });
        let (opener, worker) = (shared.clone(), shared.clone());
        std::thread::spawn(move || open_all(&opener));
        std::thread::spawn(move || work_all(&worker));
        if !ready {
            let setup = shared.clone();
            std::thread::spawn(move || setup.setup());
        }
        Self { shared, next: AtomicU64::new(1), alone }
    }

    pub fn view(&self) -> View {
        let state = self.shared.lock();
        View { setup: state.setup.clone(), cards: state.entries.iter().map(|e| e.card.clone()).collect() }
    }

    pub fn picture(&self, id: u64) -> Option<String> {
        self.shared.lock().entries.iter().find(|e| e.card.id == id)?.picture.clone()
    }

    pub fn retry_setup(&self) {
        {
            let mut state = self.shared.lock();
            if state.setup.status != SetupStatus::Failed {
                return;
            }
            state.setup.status = SetupStatus::Downloading;
        }
        let shared = self.shared.clone();
        std::thread::spawn(move || shared.setup());
    }

    /// Adds dropped files. One that is already here and not finished yet is not added twice.
    pub fn add(&self, paths: Vec<PathBuf>) {
        for source in paths {
            let mut state = self.shared.lock();
            if state.entries.iter().any(|e| e.source == source && e.card.status != Status::Done) {
                continue;
            }
            state.entries.push(Entry {
                card: Card {
                    id: self.next.fetch_add(1, Ordering::Relaxed),
                    name: source.file_name().unwrap_or_default().to_string_lossy().into_owned(),
                    title: String::new(),
                    status: Status::Opening,
                    stage: String::new(),
                    progress: 0.0,
                    error: None,
                    clip: None,
                    has_picture: false,
                    output: None,
                    cut_us: None,
                },
                source,
                picture: None,
                cancel: Arc::default(),
                prepared: None,
                fixes: None,
                settings: None,
            });
        }
        self.shared.wake.notify_all();
        (self.shared.notify)();
    }

    pub fn set_title(&self, id: u64, title: String) {
        if let Some(entry) = self.shared.lock().entries.iter_mut().find(|e| e.card.id == id) {
            entry.card.title = title;
        }
    }

    /// Starts one video, or every one that is ready.
    pub fn start(&self, id: Option<u64>, settings: &Settings) {
        let failed = {
            let mut state = self.shared.lock();
            for entry in &mut state.entries {
                let startable = match id {
                    Some(id) => {
                        id == entry.card.id
                            && matches!(entry.card.status, Status::Ready | Status::Failed | Status::Done)
                    }
                    None => entry.card.status == Status::Ready,
                };
                if startable {
                    entry.card.status = Status::Waiting;
                    entry.card.error = None;
                    entry.card.output = None;
                    entry.card.cut_us = None;
                    entry.card.progress = 0.0;
                    entry.card.stage.clear();
                    entry.cancel = Arc::default();
                    entry.prepared = None;
                    entry.fixes = None;
                    entry.settings = Some(settings.clone());
                }
            }
            state.setup.status == SetupStatus::Failed
        };
        if failed {
            self.retry_setup();
        }
        self.shared.wake.notify_all();
        (self.shared.notify)();
    }

    /// Stops a video; it can be started again.
    pub fn cancel(&self, id: u64) {
        self.shared.change(id, |entry| {
            entry.cancel.store(true, Ordering::Relaxed);
            match entry.card.status {
                Status::Waiting | Status::Checking => {
                    entry.card.status = Status::Ready;
                    entry.prepared = None;
                    entry.fixes = None;
                }
                Status::Working => entry.card.stage = "Stopping".into(),
                _ => {}
            }
        });
    }

    pub fn remove(&self, id: u64) {
        {
            let mut state = self.shared.lock();
            if let Some(entry) = state.entries.iter().find(|e| e.card.id == id) {
                entry.cancel.store(true, Ordering::Relaxed);
            }
            state.entries.retain(|e| e.card.id != id);
        }
        self.shared.wake.notify_all();
        (self.shared.notify)();
    }

    pub fn words(&self, id: u64) -> Vec<Word> {
        let state = self.shared.lock();
        let entry = state.entries.iter().find(|e| e.card.id == id && e.card.status == Status::Checking);
        entry.and_then(|e| e.prepared.as_ref()).map(|p| p.words.clone()).unwrap_or_default()
    }

    /// The person is done checking: `fixes` holds the changed words by number, empty for one to leave out.
    pub fn words_checked(&self, id: u64, fixes: HashMap<usize, String>) {
        self.shared.change(id, |entry| {
            if entry.card.status == Status::Checking {
                entry.fixes = Some(fixes);
                entry.card.status = Status::Waiting;
            }
        });
    }

    pub fn output(&self, id: u64) -> Option<PathBuf> {
        self.shared.lock().entries.iter().find(|e| e.card.id == id)?.card.output.clone()
    }

    pub fn busy(&self) -> bool {
        self.shared.lock().entries.iter().any(|e| matches!(e.card.status, Status::Waiting | Status::Working))
    }

    /// Stops everything and waits a moment for the engine to be gone, so no process or half a video is left behind.
    pub fn close(&self) {
        self.shared.stop_setup.store(true, Ordering::Relaxed);
        {
            let mut state = self.shared.lock();
            state.closing = true;
            state.entries.iter().for_each(|e| e.cancel.store(true, Ordering::Relaxed));
        }
        self.shared.wake.notify_all();
        for _ in 0..50 {
            let working = |e: &Entry| matches!(e.card.status, Status::Working | Status::Opening);
            if !self.shared.lock().entries.iter().any(working) {
                break;
            }
            std::thread::sleep(Duration::from_millis(60));
        }
        if self.alone.is_some() {
            clear(&self.shared.work);
        }
    }
}

/// Deletes job folders, also those a crash left behind. The log of problems stays.
fn clear(work: &Path) {
    for entry in std::fs::read_dir(work).into_iter().flatten().flatten() {
        if entry.path().is_dir() {
            let _ = std::fs::remove_dir_all(entry.path());
        }
    }
}

fn open_all(shared: &Shared) {
    loop {
        let (id, job) = {
            let mut state = shared.lock();
            loop {
                if state.closing {
                    return;
                }
                if let Some(entry) = state.entries.iter().find(|e| e.card.status == Status::Opening) {
                    break (entry.card.id, shared.job(entry, "look"));
                }
                state = shared.wake.wait(state).unwrap_or_else(|broken| broken.into_inner());
            }
        };
        let seen = stages::look_at(&job);
        let _ = std::fs::remove_dir_all(&job.folder);
        shared.change(id, |entry| match seen {
            Ok((clip, picture)) => {
                entry.card.clip = Some(clip);
                entry.card.has_picture = picture.is_some();
                entry.picture = picture;
                entry.card.status = Status::Ready;
            }
            Err(error) => {
                shared.log(&error);
                entry.card.error = Some(errors::plain(&error));
                entry.card.status = Status::Unusable;
            }
        });
    }
}

fn work_all(shared: &Shared) {
    loop {
        let (id, job, prepared, fixes, settings) = {
            let mut state = shared.lock();
            loop {
                if state.closing {
                    return;
                }
                // A video whose words were just checked goes first: the person is waiting for it.
                let setup = state.setup.status;
                let next = state
                    .entries
                    .iter_mut()
                    .filter(|e| e.card.status == Status::Waiting)
                    .min_by_key(|e| e.fixes.is_none());
                if let Some(entry) = next {
                    match setup {
                        SetupStatus::Ready => {
                            entry.card.status = Status::Working;
                            entry.card.stage = "Starting".into();
                            break (
                                entry.card.id,
                                shared.job(entry, "video"),
                                entry.prepared.clone(),
                                entry.fixes.clone(),
                                entry.settings.clone().unwrap_or_default(),
                            );
                        }
                        SetupStatus::Failed => {
                            let error = state.setup.error.clone();
                            for entry in state.entries.iter_mut().filter(|e| e.card.status == Status::Waiting) {
                                entry.card.status = Status::Failed;
                                entry.card.error = error.clone();
                            }
                            drop(state);
                            (shared.notify)();
                            state = shared.lock();
                            continue;
                        }
                        SetupStatus::Downloading => {}
                    }
                }
                state = shared.wake.wait(state).unwrap_or_else(|broken| broken.into_inner());
            }
        };
        (shared.notify)();
        work(shared, id, &job, prepared, fixes, &settings);
    }
}

/// How much of the whole each step takes, in the order they come: its start and its length.
fn overall(stage: &str, done: f32) -> f32 {
    let (from, length) = match stage {
        "Opening the video" => (0.0, 0.02),
        "Listening to what you say" => (0.02, 0.28),
        "Cutting the quiet parts" => (0.30, 0.03),
        "Finding room for the words" => (0.33, 0.09),
        "Adding captions and title" => (0.42, 0.02),
        _ => (0.44, 0.56),
    };
    from + length * done.clamp(0.0, 1.0)
}

fn work(
    shared: &Shared,
    id: u64,
    job: &Job,
    prepared: Option<Prepared>,
    fixes: Option<HashMap<usize, String>>,
    settings: &Settings,
) {
    let mut last = (String::new(), -1.0_f32);
    let mut progress = |stage: &'static str, done: f32| {
        let whole = overall(stage, done);
        // The window needs no more than a step it can show.
        if last.0 == stage && whole - last.1 < 0.004 {
            return;
        }
        last = (stage.to_owned(), whole);
        shared.change(id, |entry| {
            if !entry.cancel.load(Ordering::Relaxed) {
                entry.card.stage = stage.to_owned();
                entry.card.progress = whole;
            }
        });
    };
    let result = (|| {
        let prepared = match prepared {
            Some(prepared) => prepared,
            None => {
                let prepared = stages::prepare(job, settings, &mut progress)?;
                shared.change(id, |entry| {
                    entry.card.cut_us = Some(prepared.duration_us);
                    entry.prepared = Some(prepared.clone());
                });
                if settings.check_words {
                    return Ok(None);
                }
                prepared
            }
        };
        // Read only now: the title can still be typed while the video is being listened to.
        let title = shared.lock().entries.iter().find(|e| e.card.id == id).map(|e| e.card.title.clone());
        let title = title.ok_or(CANCELLED)?;
        stages::finish(job, &prepared, &fixes.unwrap_or_default(), &title, settings, &mut progress).map(Some)
    })();
    let checks = matches!(result, Ok(None)) && !job.cancel.load(Ordering::Relaxed);
    if !checks {
        if let Err(error) = &result
            && error != CANCELLED
        {
            shared.log(&format!("{}: {error}", job.source.display()));
            keep_log(shared, job);
        }
        let _ = std::fs::remove_dir_all(&job.folder);
    }
    shared.change(id, |entry| {
        entry.card.stage.clear();
        match result {
            Ok(None) if checks => entry.card.status = Status::Checking,
            Ok(Some(output)) => {
                entry.card.status = Status::Done;
                entry.card.progress = 1.0;
                entry.card.output = Some(output);
                entry.prepared = None;
            }
            // Stopped by the person: ready to start again.
            Ok(None) => entry.card.status = Status::Ready,
            Err(error) if error == CANCELLED || entry.cancel.load(Ordering::Relaxed) => {
                entry.card.status = Status::Ready;
                entry.card.cut_us = None;
            }
            Err(error) => {
                entry.card.status = Status::Failed;
                entry.card.error = Some(errors::plain(&error));
            }
        }
        if entry.card.status == Status::Ready {
            entry.card.progress = 0.0;
        }
    });
    // Removed from the window, or stopped, while its words waited to be checked: its folder is not needed.
    if !shared.lock().entries.iter().any(|e| e.card.id == id && e.card.status == Status::Checking) {
        let _ = std::fs::remove_dir_all(&job.folder);
    }
}

fn keep_log(shared: &Shared, job: &Job) {
    if let Ok(log) = std::fs::read_to_string(job.folder.join("engine.log")) {
        let tail: Vec<&str> = log.lines().rev().take(20).collect();
        shared.log(&tail.into_iter().rev().collect::<Vec<_>>().join("\n"));
    }
}
