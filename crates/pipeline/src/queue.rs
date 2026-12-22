//! The videos in the window: one is worked on at a time, the others wait.
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::Duration;

use serde::Serialize;

use crate::engine::{CANCELLED, EngineConfig};
use crate::look::{Canvas, Face};
use crate::photos::{self, Anchor, Placed};
use crate::preview::{self, Preview};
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

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum PhotoStatus {
    Opening,
    Ready,
    /// It cannot be read; it can only be removed.
    Unusable,
}

/// A photo on a video's card.
#[derive(Clone, Debug, Serialize)]
pub struct PhotoCard {
    pub id: u64,
    pub name: String,
    pub status: PhotoStatus,
    pub error: Option<String>,
    /// The number of the word it appears on, once the video's words are known and one was chosen.
    pub word: Option<usize>,
    pub seconds: u32,
    /// Width and height in pixels, once it was opened.
    pub size: Option<(i64, i64)>,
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
    /// The stretches of the original that stay, once known: where each starts and how long it is.
    pub kept: Vec<(i64, i64)>,
    /// The loudness and the face were looked at, for a closer preview.
    pub studied: bool,
    pub photos: Vec<PhotoCard>,
}

/// What the window does not need to know about a photo.
struct Photo {
    original: PathBuf,
    /// The app's own copy, so moving or deleting the original later changes nothing.
    file: PathBuf,
    picture: Option<String>,
    anchor: Option<Anchor>,
}

struct Entry {
    card: Card,
    /// By the id of the photo's card.
    photos: HashMap<u64, Photo>,
    source: PathBuf,
    picture: Option<String>,
    cancel: Arc<AtomicBool>,
    /// Nobody has studied it yet; false also when that failed.
    study: bool,
    sound: Vec<f32>,
    faces: Vec<Face>,
    prepared: Option<Prepared>,
    /// The checked words; set once the person is done with them.
    fixes: Option<HashMap<usize, String>>,
    /// The options when the video was started, so changing one later does not mix two looks.
    settings: Option<Settings>,
}

impl Entry {
    /// The person is done with this video and it is being drawn, so its photos stay as they are.
    fn drawing(&self) -> bool {
        self.prepared.is_some() && matches!(self.card.status, Status::Waiting | Status::Working)
    }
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

    /// Where the copies of a video's photos are.
    fn photo_folder(&self, id: u64) -> PathBuf {
        self.work.join(format!("{}-{id}-photos", std::process::id()))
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
        let (opener, worker, student) = (shared.clone(), shared.clone(), shared.clone());
        std::thread::spawn(move || study_all(&student));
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
                    kept: Vec::new(),
                    studied: false,
                    photos: Vec::new(),
                },
                photos: HashMap::new(),
                source,
                picture: None,
                cancel: Arc::default(),
                study: true,
                sound: Vec::new(),
                faces: Vec::new(),
                prepared: None,
                fixes: None,
                settings: None,
            });
        }
        self.shared.wake.notify_all();
        (self.shared.notify)();
    }

    /// Adds photos to a video. Files of other kinds are left out. Returns false when it is too late for this video.
    pub fn add_photos(&self, id: u64, paths: Vec<PathBuf>) -> bool {
        let mut added = false;
        self.shared.change(id, |entry| {
            if entry.card.status == Status::Unusable || entry.drawing() {
                return;
            }
            added = true;
            for original in paths.into_iter().filter(|path| photos::is_photo(path)) {
                let photo = self.next.fetch_add(1, Ordering::Relaxed);
                let ending = original.extension().unwrap_or_default().to_string_lossy().to_lowercase();
                entry.card.photos.push(PhotoCard {
                    id: photo,
                    name: original.file_name().unwrap_or_default().to_string_lossy().into_owned(),
                    status: PhotoStatus::Opening,
                    error: None,
                    word: None,
                    seconds: photos::SECONDS,
                    size: None,
                });
                let file = self.shared.photo_folder(id).join(format!("{photo}.{ending}"));
                entry.photos.insert(photo, Photo { original, file, picture: None, anchor: None });
            }
        });
        added
    }

    pub fn remove_photo(&self, id: u64, photo: u64) {
        self.shared.change(id, |entry| {
            if entry.drawing() {
                return;
            }
            entry.card.photos.retain(|card| card.id != photo);
            if let Some(photo) = entry.photos.remove(&photo) {
                let _ = std::fs::remove_file(photo.file);
            }
        });
    }

    pub fn photo_picture(&self, id: u64, photo: u64) -> Option<String> {
        self.shared.lock().entries.iter().find(|e| e.card.id == id)?.photos.get(&photo)?.picture.clone()
    }

    pub fn photo_file(&self, id: u64, photo: u64) -> Option<PathBuf> {
        Some(self.shared.lock().entries.iter().find(|e| e.card.id == id)?.photos.get(&photo)?.file.clone())
    }

    /// Chooses the word a photo appears on, or none, and how long it stays. Only while the words are shown.
    pub fn place_photo(&self, id: u64, photo: u64, word: Option<usize>, seconds: u32) {
        self.shared.change(id, |entry| {
            let Some(card) = entry.card.photos.iter_mut().find(|card| card.id == photo) else { return };
            card.seconds = seconds.clamp(1, 10);
            if entry.card.status != Status::Checking {
                return;
            }
            let said = word.and_then(|at| Some((at, entry.prepared.as_ref()?.words.get(at)?)));
            card.word = said.map(|(at, _)| at);
            if let Some(photo) = entry.photos.get_mut(&photo) {
                photo.anchor = said.map(|(word, said)| Anchor { word, text: said.text.clone() });
            }
        });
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
                    entry.card.kept.clear();
                    entry.card.progress = 0.0;
                    entry.card.stage.clear();
                    entry.cancel = Arc::default();
                    entry.prepared = None;
                    entry.fixes = None;
                    entry.settings = Some(settings.clone());
                    // Their words are looked up again in the new cut.
                    entry.card.photos.iter_mut().for_each(|photo| photo.word = None);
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
                    entry.card.cut_us = None;
                    entry.card.kept.clear();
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
        let _ = std::fs::remove_dir_all(self.shared.photo_folder(id));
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

    /// The original, for the preview to play.
    pub fn source(&self, id: u64) -> Option<PathBuf> {
        self.shared.lock().entries.iter().find(|e| e.card.id == id).map(|e| e.source.clone())
    }

    /// How loud the original is from start to end, 0 to 1.
    pub fn sound(&self, id: u64) -> Vec<f32> {
        self.shared.lock().entries.iter().find(|e| e.card.id == id).map(|e| e.sound.clone()).unwrap_or_default()
    }

    /// What to draw over the video. `settings` are the options of the window; a video that was started keeps its own.
    pub fn preview(&self, id: u64, settings: &Settings, fixes: &HashMap<usize, String>) -> Option<Preview> {
        let state = self.shared.lock();
        let entry = state.entries.iter().find(|e| e.card.id == id)?;
        let clip = entry.card.clip.as_ref()?;
        let started = matches!(entry.card.status, Status::Waiting | Status::Working | Status::Checking);
        let settings = entry.settings.as_ref().filter(|_| started).unwrap_or(settings);
        let fixes = entry.fixes.as_ref().unwrap_or(fixes);
        let wanted: Vec<_> = entry
            .card
            .photos
            .iter()
            .filter_map(|photo| Some((photo.id, photo.word?, photo.seconds, photo.size?)))
            .collect();
        let canvas = Canvas { width: clip.width, height: clip.height };
        let words = entry.prepared.as_ref().map(|prepared| (prepared, fixes));
        Some(preview::preview(canvas, &entry.card.title, settings, &entry.faces, words, &wanted))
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

/// Copies a photo into the app's folder and looks at the copy.
fn open_photo(shared: &Shared, id: u64, photo: u64, original: &Path, job: &Job) {
    let copied = job.source.parent().map_or(Ok(()), std::fs::create_dir_all);
    let seen = match copied.and_then(|()| std::fs::copy(original, &job.source)) {
        Ok(_) => stages::look_at_photo(job),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Err("PHOTO_GONE".into()),
        Err(e) => Err(format!("NOT_A_PHOTO: {e}")),
    };
    let _ = std::fs::remove_dir_all(&job.folder);
    let mut kept = false;
    shared.change(id, |entry| {
        let Some(card) = entry.card.photos.iter_mut().find(|card| card.id == photo) else { return };
        kept = true;
        match seen {
            Ok((picture, size)) => {
                card.status = PhotoStatus::Ready;
                card.size = Some(size);
                if let Some(photo) = entry.photos.get_mut(&photo) {
                    photo.picture = Some(picture);
                }
            }
            Err(error) => {
                shared.log(&error);
                card.error = Some(errors::plain(&error));
                card.status = PhotoStatus::Unusable;
            }
        }
    });
    if !kept {
        let _ = std::fs::remove_file(&job.source);
    }
}

/// The next photo nobody has looked at yet: its video, its own number, the original and the job for it.
fn unopened_photo(shared: &Shared, state: &State) -> Option<(u64, u64, PathBuf, Job)> {
    state.entries.iter().find_map(|entry| {
        let card = entry.card.photos.iter().find(|photo| photo.status == PhotoStatus::Opening)?;
        let photo = entry.photos.get(&card.id)?;
        let mut job = shared.job(entry, "photo");
        job.source = photo.file.clone();
        // Stopping the video does not stop its photos from being looked at.
        job.cancel = Arc::default();
        Some((entry.card.id, card.id, photo.original.clone(), job))
    })
}

/// The next video to study. The one being made comes first, because its cuts are shown on its sound; others wait until
/// nothing is being made. The face model has to be there.
fn unstudied(shared: &Shared, state: &mut State) -> Option<(u64, Job)> {
    let is = |e: &Entry, status: &[Status]| status.contains(&e.card.status);
    let busy = |e: &Entry| is(e, &[Status::Opening, Status::Waiting, Status::Working]);
    if state.setup.status != SetupStatus::Ready {
        return None;
    }
    let next: &[Status] = if state.entries.iter().any(busy) {
        &[Status::Working]
    } else {
        &[Status::Ready, Status::Checking, Status::Done]
    };
    let entry = state.entries.iter_mut().find(|e| e.study && is(e, next))?;
    entry.study = false;
    let mut job = shared.job(entry, "study");
    job.cancel = shared.stop_setup.clone();
    Some((entry.card.id, job))
}

fn study_all(shared: &Shared) {
    loop {
        let (id, job) = {
            let mut state = shared.lock();
            loop {
                if state.closing {
                    return;
                }
                if let Some(next) = unstudied(shared, &mut state) {
                    break next;
                }
                state = shared.wake.wait(state).unwrap_or_else(|broken| broken.into_inner());
            }
        };
        let studied = stages::study(&job);
        let _ = std::fs::remove_dir_all(&job.folder);
        // Without it the preview puts the text at its usual place.
        if let Ok((sound, faces)) = studied {
            shared.change(id, |entry| {
                entry.sound = sound;
                entry.faces = faces;
                entry.card.studied = true;
            });
        }
    }
}

fn open_all(shared: &Shared) {
    loop {
        let mut next_photo = None;
        let next = {
            let mut state = shared.lock();
            loop {
                if state.closing {
                    return;
                }
                if let Some(entry) = state.entries.iter().find(|e| e.card.status == Status::Opening) {
                    break Some((entry.card.id, shared.job(entry, "look")));
                }
                next_photo = unopened_photo(shared, &state);
                if next_photo.is_some() {
                    break None;
                }
                state = shared.wake.wait(state).unwrap_or_else(|broken| broken.into_inner());
            }
        };
        if let Some((id, photo, original, job)) = next_photo {
            open_photo(shared, id, photo, &original, &job);
        }
        let Some((id, job)) = next else { continue };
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
                let mut photos = false;
                shared.change(id, |entry| {
                    entry.card.cut_us = Some(prepared.duration_us);
                    entry.card.kept = prepared.kept.clone();
                    entry.prepared = Some(prepared.clone());
                    for card in entry.card.photos.iter_mut().filter(|card| card.status != PhotoStatus::Unusable) {
                        photos = true;
                        let anchor = entry.photos.get(&card.id).and_then(|photo| photo.anchor.as_ref());
                        card.word = anchor.and_then(|anchor| anchor.find(&prepared.words));
                    }
                });
                // Photos need their words chosen, whatever the option says.
                if settings.check_words || photos {
                    return Ok(None);
                }
                prepared
            }
        };
        // Read only now: the title can still be typed while the video is being listened to.
        let chosen = shared.lock().entries.iter().find(|e| e.card.id == id).map(|e| (e.card.title.clone(), placed(e)));
        let (title, photos) = chosen.ok_or(CANCELLED)?;
        let fixes = fixes.unwrap_or_default();
        stages::finish(job, &prepared, &fixes, &photos, &title, settings, &mut progress).map(Some)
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
                entry.card.kept.clear();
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

/// The photos that have a word, for the finished video.
fn placed(entry: &Entry) -> Vec<Placed> {
    let ready = entry.card.photos.iter().filter(|card| card.status == PhotoStatus::Ready);
    ready
        .filter_map(|card| {
            Some(Placed { file: entry.photos.get(&card.id)?.file.clone(), word: card.word?, seconds: card.seconds })
        })
        .collect()
}

fn keep_log(shared: &Shared, job: &Job) {
    if let Ok(log) = std::fs::read_to_string(job.folder.join("engine.log")) {
        let tail: Vec<&str> = log.lines().rev().take(20).collect();
        shared.log(&tail.into_iter().rev().collect::<Vec<_>>().join("\n"));
    }
}
