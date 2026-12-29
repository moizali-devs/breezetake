//! The videos in the window: one is worked on at a time, the others wait.
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::Duration;

use serde::Serialize;

use crate::broll::{Design, Kind, Visual};
use crate::engine::{CANCELLED, EngineConfig};
use crate::look::{Canvas, Face, Spot};
use crate::music::Music;
use crate::photos::{self, Anchor, Placed};
use crate::preview::{self, Preview};
use crate::settings::Settings;
use crate::settings::{Cuts, Look};
use crate::songs::{self, Begin, Rows, Song, Songs};
use crate::stages::{self, Clip, Clipped, Extras, Job, Prepared, Stage, Study};
use crate::{Word, errors, files, models};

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
    /// Where the person dragged it and how large. It stays, whatever word the photo is on.
    pub spot: Option<Spot>,
}

/// A visual on the list of a video.
#[derive(Clone, Debug, Serialize)]
pub struct BrollCard {
    pub id: u64,
    /// What it looks like; not known for a new card without words.
    pub design: Option<Design>,
    /// The first and the last word it is on screen for.
    pub words: Option<(usize, usize)>,
    /// When it is on screen. None while it has no words, is off, or something else is shown then.
    pub time: Option<(i64, i64)>,
    /// How many designs fit these words.
    pub choices: usize,
    /// The name of the person's own file.
    pub file: Option<String>,
    pub off: bool,
    pub error: Option<String>,
    /// Counts its stills; 0 before the first. An older one is shown until the next is there.
    pub still: u32,
    pub drawing: bool,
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
    pub broll: Vec<BrollCard>,
    /// The song under it.
    pub song: Option<Song>,
    /// It is the song of the video before, which nobody chose for this one.
    pub song_before: bool,
    /// The song that takes its place as soon as it has arrived, and how much of it has.
    pub song_coming: Option<(String, f32)>,
    /// Why the song that was chosen is not there.
    pub song_error: Option<String>,
    /// The changed words by number, empty for one to leave out. They stay when the video is stopped or made again.
    pub fixes: BTreeMap<usize, String>,
    /// How many changes from before fit no word any more. They are not used.
    pub lost: usize,
    /// The person is done with it and it is being drawn, so its photos stay as they are.
    pub drawing: bool,
    /// How often it was finished.
    pub made: u32,
    /// The finished video is not what it would be now: the title, an option, a word or a photo is different.
    pub changed: bool,
    /// Its pauses would be cut anew for that, so it cannot be shown before.
    pub recut: bool,
    /// It failed because of the folder finished videos go to.
    pub bad_folder: bool,
    /// It failed because of its song.
    pub bad_song: bool,
}

/// What the window does not need to know about a photo.
struct Photo {
    original: PathBuf,
    /// The app's own copy, so moving or deleting the original later changes nothing.
    file: PathBuf,
    picture: Option<String>,
    anchor: Option<Anchor>,
}

/// A visual with its number, its time in the cut video and what its still shows.
type Timed = (u64, Clipped, Option<(i64, i64)>, String);

/// A visual, proposed by the app or added by the person.
struct Shot {
    id: u64,
    /// Where it was put, and which words those are now.
    anchors: Option<(Anchor, Anchor)>,
    words: Option<(usize, usize)>,
    design: Option<Design>,
    file: Option<PathBuf>,
    /// The person put it on its words.
    chosen: bool,
    off: bool,
    error: Option<String>,
    /// What the still shows, the still, and how many there were.
    drawn: String,
    picture: Option<String>,
    stills: u32,
}

struct Entry {
    card: Card,
    shots: Vec<Shot>,
    /// The app made its proposals. They stay with their words from then on.
    proposed: bool,
    /// Stops the stills that are being drawn.
    still: Arc<AtomicBool>,
    /// By the id of the photo's card.
    photos: HashMap<u64, Photo>,
    source: PathBuf,
    picture: Option<String>,
    cancel: Arc<AtomicBool>,
    /// Nobody has studied it yet; false also when that failed.
    study: bool,
    sound: Vec<f32>,
    /// How loud the original is, for the song to stay under it.
    voice: Option<f64>,
    faces: Vec<Face>,
    /// The song that was clicked last and is still on its way.
    wants: Option<Song>,
    prepared: Option<Prepared>,
    /// The changed words, each with the place it belongs to.
    fixes: Vec<(Anchor, String)>,
    /// The words are to be checked, or photos to be placed, before it is drawn.
    asks: bool,
    /// The person is done with that.
    checked: bool,
    /// The options when the video was started, so changing one later does not mix two looks.
    settings: Option<Settings>,
    /// The last finished video.
    made: Option<Made>,
    /// Taken off the list, but it can still be put back.
    gone: bool,
    /// Start it again as soon as it has stopped.
    restart: bool,
}

/// A finished video: how it was cut and what went into it.
#[derive(Clone)]
struct Made {
    prepared: Prepared,
    recipe: Recipe,
}

/// Everything that makes one finished video different from another of the same original.
#[derive(Clone, Debug, PartialEq)]
struct Recipe {
    title: String,
    fades: bool,
    look: Look,
    cuts: Cuts,
    names: Vec<String>,
    photos: Vec<(u64, Option<usize>, u32, Option<Spot>)>,
    song: Option<String>,
    fixes: BTreeMap<usize, String>,
    broll: Option<Vec<(u64, usize, usize, Design)>>,
}

impl Entry {
    /// The visuals that are to be in the video, in order, with their ids.
    fn visuals(&self) -> Vec<(u64, Clipped)> {
        let on = self.shots.iter().filter(|shot| !shot.off);
        let mut found: Vec<_> = on
            .filter_map(|shot| {
                let ((from, to), design) = (shot.words?, shot.design?);
                Some((
                    shot.id,
                    Clipped { visual: Visual { from, to, design }, chosen: shot.chosen, file: shot.file.clone() },
                ))
            })
            .collect();
        found.sort_by_key(|(_, clipped)| (clipped.visual.from, clipped.visual.to));
        found
    }

    /// Where cards can go in this video.
    fn stage(&self) -> Option<Stage> {
        let settings = self.settings.clone().unwrap_or_default();
        self.prepared.as_ref().map(|prepared| Stage::new(prepared, &self.card.title, &settings))
    }

    /// Each visual with its time and a text that says all that its still depends on.
    fn timed(&self) -> Vec<Timed> {
        let Some(prepared) = &self.prepared else { return Vec::new() };
        let visuals = self.visuals();
        let clipped: Vec<Clipped> = visuals.iter().map(|(_, clipped)| clipped.clone()).collect();
        let times = stages::broll_times(prepared, &clipped, &placed(self));
        let options = self.settings.as_ref().map(|settings| (settings.look, settings.title_fades));
        let all = visuals.into_iter().zip(times);
        all.map(|((id, clipped), time)| {
            let Visual { from, to, .. } = clipped.visual;
            let fixes: Vec<_> = self.card.fixes.range(from..=to).collect();
            let drawn = format!("{clipped:?} {time:?} {fixes:?} {} {options:?} {}", self.card.title, self.proposed);
            (id, clipped, time, drawn)
        })
        .collect()
    }

    fn broll_cards(&self) -> Vec<BrollCard> {
        let timed = self.timed();
        let stage = if self.shots.is_empty() { None } else { self.stage() };
        let card = |shot: &Shot| {
            let now = timed.iter().find(|(id, ..)| *id == shot.id);
            let time = now.and_then(|(_, _, time, _)| *time);
            let designs = |(from, to)| match (&self.prepared, &stage) {
                (Some(prepared), Some(stage)) => stage.designs(&prepared.words, from, to).len(),
                _ => 0,
            };
            BrollCard {
                id: shot.id,
                design: shot.design,
                words: shot.words,
                time,
                choices: if shot.file.is_some() { 2 } else { shot.words.map_or(0, designs) },
                file: shot.file.as_ref().map(|f| f.file_name().unwrap_or_default().to_string_lossy().into_owned()),
                off: shot.off,
                error: shot.error.clone(),
                still: shot.stills,
                drawing: time.is_some() && now.is_some_and(|(.., drawn)| *drawn != shot.drawn),
            }
        };
        let mut cards: Vec<BrollCard> = self.shots.iter().map(card).collect();
        // New ones without words are on top, where the person looks for them.
        cards.sort_by_key(|card| card.words);
        cards
    }

    /// Fills the list once, for the words of this cut.
    fn propose(&mut self, settings: &Settings, next: &AtomicU64) {
        let Some(prepared) = self.prepared.as_ref().filter(|_| settings.broll && !self.proposed) else { return };
        let anchor = |word| Anchor::new(word, &prepared.words, &prepared.kept);
        let found = stages::propose(prepared, &self.card.title, settings);
        let shots = found.into_iter().filter_map(|Visual { from, to, design }| {
            let mut shot = Shot::new(next.fetch_add(1, Ordering::Relaxed), None);
            shot.anchors = Some((anchor(from)?, anchor(to)?));
            shot.words = Some((from, to));
            shot.design = Some(design);
            Some(shot)
        });
        self.shots.extend(shots);
        self.proposed = true;
    }

    /// The person is done with this video and it is being drawn, so its photos stay as they are.
    fn drawing(&self) -> bool {
        self.prepared.is_some() && !self.asks && matches!(self.card.status, Status::Waiting | Status::Working)
    }

    fn recipe(&self, settings: &Settings) -> Recipe {
        let words = |line: &str| line.split_whitespace().collect::<Vec<_>>().join(" ");
        let title = self.card.title.lines().map(words).filter(|line| !line.is_empty()).collect::<Vec<_>>().join("\n");
        let photos = self.card.photos.iter().filter(|photo| photo.status != PhotoStatus::Unusable);
        Recipe {
            fades: settings.title_fades && !title.is_empty() && self.card.cut_us.is_none_or(|long| long > 5_000_000),
            title,
            look: settings.look,
            cuts: settings.cuts,
            names: settings.words.clone(),
            photos: photos.map(|photo| (photo.id, photo.word, photo.seconds, photo.spot)).collect(),
            fixes: self.card.fixes.clone(),
            broll: settings.broll.then(|| {
                let of =
                    |(id, clipped): (u64, Clipped)| (id, clipped.visual.from, clipped.visual.to, clipped.visual.design);
                self.visuals().into_iter().map(of).collect()
            }),
            song: self.card.song.as_ref().map(|song| song.id.clone()),
        }
    }

    /// Gives it a song, or none. One that is on its way does not come any more.
    fn sing(&mut self, song: Option<Song>) {
        self.card.song = song;
        self.card.song_before = false;
        self.card.song_error = None;
        self.wants = None;
    }

    /// Waits for its turn with these options. What the person corrected and placed stays, as does the last finished
    /// video.
    fn begin(&mut self, settings: &Settings) {
        self.card.status = Status::Waiting;
        self.card.error = None;
        self.card.bad_folder = false;
        self.card.bad_song = false;
        // Who starts a video while its song is on its way wants it with that song.
        if let Some(song) = self.wants.take() {
            self.sing(Some(song));
        }
        self.card.cut_us = None;
        self.card.kept.clear();
        self.card.progress = 0.0;
        self.card.stage.clear();
        self.cancel = Arc::default();
        self.prepared = None;
        self.still.store(true, Ordering::Relaxed);
        self.asks = false;
        self.checked = false;
        self.restart = false;
        self.settings = Some(settings.clone());
        // The words are looked up again in the new cut.
        self.settle();
    }

    /// Starts once more with the options it had.
    fn again(&mut self) {
        let settings = self.settings.clone().unwrap_or_default();
        self.begin(&settings);
    }

    /// Stopped by the person: as it was before it was started.
    fn stopped(&mut self) {
        self.still.store(true, Ordering::Relaxed);
        let made = self.made.as_ref().map(|made| made.prepared.clone());
        self.card.status = if made.is_some() { Status::Done } else { Status::Ready };
        self.card.progress = if made.is_some() { 1.0 } else { 0.0 };
        self.card.stage.clear();
        self.asks = false;
        self.take(made);
    }

    fn take(&mut self, prepared: Option<Prepared>) {
        self.card.cut_us = prepared.as_ref().map(|prepared| prepared.duration_us);
        self.card.kept = prepared.as_ref().map(|prepared| prepared.kept.clone()).unwrap_or_default();
        self.prepared = prepared;
        self.settle();
    }

    /// Finds the words that were changed and those with a photo in the words there are now.
    fn settle(&mut self) {
        self.card.fixes.clear();
        self.card.lost = 0;
        self.card.photos.iter_mut().for_each(|photo| photo.word = None);
        self.shots.iter_mut().for_each(|shot| shot.words = None);
        let Some(prepared) = &self.prepared else { return };
        for (anchor, text) in &self.fixes {
            match anchor.find(&prepared.words, &prepared.kept) {
                Some(word) => drop(self.card.fixes.insert(word, text.clone())),
                None => self.card.lost += 1,
            }
        }
        for card in self.card.photos.iter_mut().filter(|card| card.status != PhotoStatus::Unusable) {
            let anchor = self.photos.get(&card.id).and_then(|photo| photo.anchor.as_ref());
            card.word = anchor.and_then(|anchor| anchor.find_near(&prepared.words, &prepared.kept));
        }
        let find = |anchor: &Anchor| anchor.find_near(&prepared.words, &prepared.kept);
        for shot in &mut self.shots {
            let words = shot.anchors.as_ref().and_then(|(from, to)| Some((find(from)?, find(to)?)));
            shot.words = words.filter(|(from, to)| from <= to);
        }
    }
}

impl Shot {
    fn new(id: u64, file: Option<PathBuf>) -> Self {
        Self {
            id,
            anchors: None,
            words: None,
            design: file.is_some().then_some(Design { kind: Kind::Own, full: true }),
            file,
            chosen: false,
            off: false,
            error: None,
            drawn: String::new(),
            picture: None,
            stills: 0,
        }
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
    songs: Songs,
    checking_songs: AtomicBool,
    /// The next free number, for videos and what is on them.
    next: AtomicU64,
    /// Stops all downloads when the app closes.
    stop_setup: Arc<AtomicBool>,
}

pub struct Queue {
    shared: Arc<Shared>,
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

    fn entry<T>(&self, id: u64, ask: impl FnOnce(&Entry) -> T) -> Option<T> {
        self.lock().entries.iter().find(|e| e.card.id == id).map(ask)
    }

    /// Getting a song is over: whoever still wants it has it now, or the reason why not.
    fn song_done(&self, song: &Song, went: crate::Result<()>) {
        let error = went.err().filter(|error| error != CANCELLED).map(|error| {
            self.log(&format!("{}: {error}", song.title));
            song_error(&error)
        });
        self.songs.done(song, error.clone());
        self.give(song, error.as_deref());
    }

    /// Gives a song that has arrived to every video that waits for it, or says why it did not come.
    fn give(&self, song: &Song, error: Option<&str>) {
        let mut taken = false;
        for entry in &mut self.lock().entries {
            // Somebody may be getting it again already. Then that one says how it went.
            let waits = entry.wants.as_ref().is_some_and(|wanted| wanted.id == song.id);
            if waits && self.songs.coming(&song.id).is_none() {
                match error {
                    None => entry.sing(Some(song.clone())),
                    Some(error) => {
                        entry.wants = None;
                        entry.card.song_error = Some(error.to_owned());
                    }
                }
                taken |= error.is_none();
            }
        }
        if taken {
            self.songs.remember(Some(&song.id));
        }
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
    pub fn new(engine: EngineConfig, work: PathBuf, songs: Songs, notify: impl Fn() + Send + Sync + 'static) -> Self {
        let _ = std::fs::create_dir_all(&work);
        let alone = std::fs::File::create(work.join("open.lock")).ok().filter(|lock| lock.try_lock().is_ok());
        if alone.is_some() {
            // After a crash the unfinished video is still beside the finished ones.
            files::clear_parts(&work);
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
            songs,
            checking_songs: AtomicBool::new(false),
            next: AtomicU64::new(1),
            stop_setup: Arc::default(),
        });
        let (opener, worker, student, artist) = (shared.clone(), shared.clone(), shared.clone(), shared.clone());
        std::thread::spawn(move || draw_all(&artist));
        std::thread::spawn(move || study_all(&student));
        std::thread::spawn(move || open_all(&opener));
        std::thread::spawn(move || work_all(&worker));
        if !ready {
            let setup = shared.clone();
            std::thread::spawn(move || setup.setup());
        }
        Self { shared, alone }
    }

    /// `settings` are the options of the window.
    pub fn view(&self, settings: &Settings) -> View {
        let state = self.shared.lock();
        let card = |entry: &Entry| {
            let now = entry.recipe(settings);
            let made = entry.made.as_ref().filter(|_| entry.card.status == Status::Done).map(|made| &made.recipe);
            let coming = |song: &Song| (song.title.clone(), self.shared.songs.coming(&song.id).unwrap_or_default());
            Card {
                song_coming: entry.wants.as_ref().map(coming),
                drawing: entry.drawing(),
                broll: if entry.card.status == Status::Checking { entry.broll_cards() } else { Vec::new() },
                changed: made.is_some_and(|made| *made != now),
                recut: made.is_some_and(|made| {
                    made.cuts != now.cuts || made.names != now.names || made.broll.is_some() != now.broll.is_some()
                }),
                ..entry.card.clone()
            }
        };
        View { setup: state.setup.clone(), cards: state.entries.iter().filter(|e| !e.gone).map(card).collect() }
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

    /// Adds dropped files. One that is already here and not finished yet is not added twice; those are returned.
    pub fn add(&self, paths: Vec<PathBuf>) -> Vec<u64> {
        let mut here = Vec::new();
        let song = self.shared.songs.last();
        for source in paths {
            let mut state = self.shared.lock();
            let same = |e: &&Entry| !e.gone && e.source == source && e.card.status != Status::Done;
            if let Some(entry) = state.entries.iter().find(same) {
                here.push(entry.card.id);
                continue;
            }
            state.entries.push(Entry {
                card: Card {
                    id: self.shared.next.fetch_add(1, Ordering::Relaxed),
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
                    broll: Vec::new(),
                    song_before: song.is_some(),
                    song: song.clone(),
                    song_coming: None,
                    song_error: None,
                    fixes: BTreeMap::new(),
                    lost: 0,
                    drawing: false,
                    made: 0,
                    changed: false,
                    recut: false,
                    bad_folder: false,
                    bad_song: false,
                },
                shots: Vec::new(),
                proposed: false,
                still: Arc::default(),
                photos: HashMap::new(),
                source,
                picture: None,
                cancel: Arc::default(),
                study: true,
                sound: Vec::new(),
                voice: None,
                faces: Vec::new(),
                wants: None,
                prepared: None,
                fixes: Vec::new(),
                asks: false,
                checked: false,
                settings: None,
                made: None,
                gone: false,
                restart: false,
            });
        }
        self.shared.wake.notify_all();
        (self.shared.notify)();
        here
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
                let photo = self.shared.next.fetch_add(1, Ordering::Relaxed);
                let ending = original.extension().unwrap_or_default().to_string_lossy().to_lowercase();
                entry.card.photos.push(PhotoCard {
                    id: photo,
                    name: original.file_name().unwrap_or_default().to_string_lossy().into_owned(),
                    status: PhotoStatus::Opening,
                    error: None,
                    word: None,
                    seconds: photos::SECONDS,
                    size: None,
                    spot: None,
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
            let anchor = word.and_then(|at| {
                let prepared = entry.prepared.as_ref()?;
                Anchor::new(at, &prepared.words, &prepared.kept)
            });
            card.word = word.filter(|_| anchor.is_some());
            if let Some(photo) = entry.photos.get_mut(&photo) {
                photo.anchor = anchor;
            }
        });
    }

    /// Puts a photo where the person dragged it, or as near as it fits; `None` leaves its place to the layout again. Also
    /// after the video is finished, which it then differs from.
    pub fn move_photo(&self, id: u64, photo: u64, spot: Option<Spot>) {
        self.shared.change(id, |entry| {
            if entry.drawing() {
                return;
            }
            let Some(clip) = &entry.card.clip else { return };
            let canvas = Canvas { width: clip.width, height: clip.height };
            let Some(card) = entry.card.photos.iter_mut().find(|card| card.id == photo) else { return };
            let Some(size) = card.size else { return };
            match spot {
                None => card.spot = None,
                Some(spot) => card.spot = spot.inside(size, canvas).or(card.spot),
            }
        });
    }

    /// Changes the list of visuals, which is there while the words are shown.
    fn shots(&self, id: u64, change: impl FnOnce(&mut Vec<Shot>, &Prepared, &Stage)) {
        self.shared.change(id, |entry| {
            let stage = entry.stage();
            if let (Some(prepared), Some(stage)) =
                (entry.prepared.as_ref().filter(|_| entry.card.status == Status::Checking), stage)
            {
                change(&mut entry.shots, prepared, &stage);
            }
        });
    }

    /// Puts the person's own pictures and clips on the list, or without any a new card. They still need words.
    pub fn add_broll(&self, id: u64, files: Vec<PathBuf>) {
        let files: Vec<_> = if files.is_empty() { vec![None] } else { files.into_iter().map(Some).collect() };
        let new = |file| Shot::new(self.shared.next.fetch_add(1, Ordering::Relaxed), file);
        self.shots(id, |shots, _, _| shots.extend(files.into_iter().map(new)));
    }

    /// Shows a visual from the start of one word to the end of another.
    pub fn place_broll(&self, id: u64, shot: u64, from: usize, to: usize) {
        self.shots(id, |shots, prepared, stage| {
            let (from, to) = (from.min(to), from.max(to));
            let anchor = |word| Anchor::new(word, &prepared.words, &prepared.kept);
            let (Some(first), Some(last)) = (anchor(from), anchor(to)) else { return };
            let Some(shot) = shots.iter_mut().find(|one| one.id == shot) else { return };
            shot.anchors = Some((first, last));
            shot.words = Some((from, to));
            shot.chosen = true;
            shot.off = false;
            if shot.file.is_none() {
                // The design stays when it fits the new words too.
                let fits = stage.designs(&prepared.words, from, to);
                shot.design = shot.design.filter(|design| fits.contains(design)).or(fits.first().copied());
            }
        });
    }

    /// Shows a visual in the next design that fits its words, and after the last in the first again.
    pub fn swap_broll(&self, id: u64, shot: u64) {
        self.shots(id, |shots, prepared, stage| {
            let Some(shot) = shots.iter_mut().find(|one| one.id == shot) else { return };
            let (Some((from, to)), Some(design)) = (shot.words, shot.design) else { return };
            if shot.file.is_some() {
                shot.design = Some(Design { full: !design.full, ..design });
                return;
            }
            let fits = stage.designs(&prepared.words, from, to);
            let next = fits.iter().position(|one| *one == design).map_or(0, |at| at + 1);
            shot.design = fits.get(next).or(fits.first()).copied().or(shot.design);
        });
    }

    /// Leaves a visual out, or takes it in again. One that never got words is gone.
    pub fn turn_broll(&self, id: u64, shot: u64, on: bool) {
        self.shots(id, |shots, _, _| {
            shots.retain(|one| one.id != shot || one.words.is_some());
            if let Some(shot) = shots.iter_mut().find(|one| one.id == shot) {
                shot.off = !on;
            }
        });
    }

    /// The still of a visual, as a data URL.
    pub fn broll_picture(&self, id: u64, shot: u64) -> Option<String> {
        self.shared.entry(id, |entry| entry.shots.iter().find(|one| one.id == shot)?.picture.clone()).flatten()
    }

    pub fn songs(&self) -> Rows {
        self.shared.songs.rows()
    }

    /// Looks for a newer list of songs, one check at a time. It takes as long as the internet does, so it has a thread.
    pub fn check_songs(&self) {
        if self.shared.checking_songs.swap(true, Ordering::Relaxed) {
            return;
        }
        let shared = self.shared.clone();
        std::thread::spawn(move || {
            shared.songs.check(&shared.stop_setup);
            shared.checking_songs.store(false, Ordering::Relaxed);
            (shared.notify)();
        });
    }

    /// Puts a song under a video, at once when it is on this computer and otherwise as soon as it has arrived, unless
    /// something else is chosen until then.
    pub fn choose_song(&self, id: u64, song: &str) {
        let of_video = self.shared.entry(id, |entry| entry.card.song.clone()).flatten();
        let Some(song) = self.shared.songs.find(song).or(of_video.filter(|known| known.id == song)) else { return };
        let begin = self.want_song(id, &song);
        if begin == Some(Begin::Yours) {
            let shared = self.shared.clone();
            std::thread::spawn(move || {
                let went = shared.songs.download(&song, &shared.stop_setup, &mut || (shared.notify)());
                shared.song_done(&song, went);
            });
        }
    }

    /// Notes that the video wants this song and says who gets it. None when it is too late for the video.
    fn want_song(&self, id: u64, song: &Song) -> Option<Begin> {
        let mut begin = None;
        self.shared.change(id, |entry| {
            if entry.drawing() || entry.card.status == Status::Unusable {
                return;
            }
            // Asked while the videos are held, so a song that arrives at this moment finds this one waiting.
            let found = self.shared.songs.begin(song);
            begin = Some(found);
            entry.card.song_error = None;
            if found == Begin::Here {
                entry.sing(Some(song.clone()));
            } else {
                entry.wants = Some(song.clone());
            }
        });
        if begin == Some(Begin::Here) {
            self.shared.songs.remember(Some(&song.id));
        }
        begin
    }

    /// Makes a song of the person's own file and puts it under the video. The app works with its own copy.
    pub fn add_song(&self, id: u64, original: PathBuf) {
        let from = songs::mark(&original);
        if let Some(song) = self.shared.songs.known(&from) {
            self.want_song(id, &song);
            return;
        }
        let mut song = self.shared.songs.new_own(&original);
        if self.want_song(id, &song) != Some(Begin::Yours) {
            return;
        }
        let shared = self.shared.clone();
        std::thread::spawn(move || {
            let folder = shared.work.join(format!("{}-{}-song", std::process::id(), song.id));
            let cancel = shared.stop_setup.clone();
            let job = Job { engine: shared.engine.clone(), source: original, folder, cancel };
            let went = stages::take_sound(&job, &shared.songs.path(&song));
            let _ = std::fs::remove_dir_all(&job.folder);
            let went = went.map(|seconds| {
                song.seconds = seconds;
                shared.songs.keep_own(&song, from);
                // A video that was started in the meantime has it already, without its length.
                for entry in &mut shared.lock().entries {
                    if entry.card.song.as_ref().is_some_and(|known| known.id == song.id) {
                        entry.card.song = Some(song.clone());
                    }
                }
            });
            shared.song_done(&song, went);
        });
    }

    /// Takes the music away from a video. The next new one starts without music as well.
    pub fn remove_song(&self, id: u64) {
        let mut done = false;
        self.shared.change(id, |entry| {
            if !entry.drawing() {
                entry.sing(None);
                done = true;
            }
        });
        if done {
            self.shared.songs.remember(None);
        }
    }

    /// Takes one of the person's own songs off the list. Videos that have it keep it.
    pub fn forget_song(&self, song: &str) {
        let has = |entry: &Entry| [&entry.card.song, &entry.wants].into_iter().flatten().any(|one| one.id == song);
        let used = self.shared.lock().entries.iter().any(has);
        self.shared.songs.remove_own(song, used);
        (self.shared.notify)();
    }

    /// The file of a video's song, for the preview to play. One that is gone is downloaded again, once.
    pub fn song_file(&self, id: u64) -> Option<PathBuf> {
        let (song, tried) = self.shared.entry(id, |entry| {
            let tried = entry.card.song_error.is_some() || entry.wants.is_some();
            Some((entry.card.song.clone()?, tried))
        })??;
        if self.shared.songs.here(&song) {
            return Some(self.shared.songs.path(&song));
        }
        if !tried && song.own() {
            self.shared.change(id, |entry| entry.card.song_error = Some(song_error("SONG_GONE")));
        } else if !tried {
            self.choose_song(id, &song.id);
        }
        None
    }

    /// Starts a video without its song, after that could not be had. The next new video still starts with it.
    pub fn start_without_song(&self, id: u64, settings: &Settings) {
        self.shared.change(id, |entry| {
            if entry.card.status == Status::Failed {
                entry.sing(None);
            }
        });
        self.start(Some(id), settings);
    }

    /// Changes a word in the captions, to nothing for one to leave out; `None` gives it back as it was heard. Only
    /// while the words are shown.
    pub fn fix_word(&self, id: u64, word: usize, text: Option<String>) {
        self.shared.change(id, |entry| {
            let Some(prepared) = entry.prepared.as_ref().filter(|_| entry.card.status == Status::Checking) else {
                return;
            };
            let Some(anchor) = Anchor::new(word, &prepared.words, &prepared.kept) else { return };
            entry.fixes.retain(|(old, _)| old.find(&prepared.words, &prepared.kept) != Some(word));
            entry.fixes.extend(text.map(|text| (anchor, text)));
            entry.settle();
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
                if startable && !entry.gone {
                    entry.begin(settings);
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

    /// Stops a video; it can be started again, with the words and photos the person already did.
    pub fn cancel(&self, id: u64) {
        self.shared.change(id, |entry| {
            entry.cancel.store(true, Ordering::Relaxed);
            match entry.card.status {
                Status::Waiting | Status::Checking => entry.stopped(),
                Status::Working => entry.card.stage = "Stopping".into(),
                _ => {}
            }
        });
    }

    /// Takes a video off the list and stops it. For a while it can be put back with everything done to it.
    pub fn remove(&self, id: u64) {
        self.hide(id);
        let shared = self.shared.clone();
        std::thread::spawn(move || {
            std::thread::sleep(UNDO);
            forget(&shared, id);
        });
    }

    fn hide(&self, id: u64) {
        self.shared.change(id, |entry| {
            entry.gone = true;
            entry.still.store(true, Ordering::Relaxed);
            // One the person already stopped does not start again when it is put back.
            if entry.card.status == Status::Working && !entry.cancel.swap(true, Ordering::Relaxed) {
                entry.restart = true;
            }
        });
    }

    /// Puts a video back that was just removed. False when it is too late.
    pub fn restore(&self, id: u64) -> bool {
        let mut back = false;
        self.shared.change(id, |entry| {
            back = entry.gone;
            entry.gone = false;
            // One that is still stopping starts again when it has.
            if entry.restart && entry.card.status != Status::Working {
                entry.again();
            }
        });
        back
    }

    pub fn words(&self, id: u64) -> Vec<Word> {
        let state = self.shared.lock();
        let entry = state.entries.iter().find(|e| e.card.id == id && e.card.status == Status::Checking);
        entry.and_then(|e| e.prepared.as_ref()).map(|p| p.words.clone()).unwrap_or_default()
    }

    /// The person is done with the words and the photos.
    pub fn words_checked(&self, id: u64) {
        self.shared.change(id, |entry| {
            if entry.card.status == Status::Checking {
                entry.still.store(true, Ordering::Relaxed);
                entry.asks = false;
                entry.checked = true;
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
    pub fn preview(&self, id: u64, settings: &Settings) -> Option<Preview> {
        let state = self.shared.lock();
        let entry = state.entries.iter().find(|e| e.card.id == id)?;
        let clip = entry.card.clip.as_ref()?;
        let started = matches!(entry.card.status, Status::Waiting | Status::Working | Status::Checking);
        let settings = entry.settings.as_ref().filter(|_| started).unwrap_or(settings);
        let wanted: Vec<_> = entry
            .card
            .photos
            .iter()
            .filter_map(|photo| Some((photo.id, photo.word?, photo.seconds, photo.size?, photo.spot)))
            .collect();
        let canvas = Canvas { width: clip.width, height: clip.height };
        let words = entry.prepared.as_ref().map(|prepared| (prepared, &entry.card.fixes));
        // Those of the cut video are the ones the finished video goes by.
        let faces = entry.prepared.as_ref().filter(|p| !p.faces.is_empty()).map_or(&entry.faces, |p| &p.faces);
        let mut shown = preview::preview(canvas, &entry.card.title, settings, faces, words, &wanted);
        let long = entry.prepared.as_ref().map_or(clip.duration_us, |prepared| prepared.duration_us);
        shown.music = entry.card.song.as_ref().map(|song| Music::new(song.duration_us(), long, entry.voice));
        Some(shown)
    }

    pub fn output(&self, id: u64) -> Option<PathBuf> {
        self.shared.lock().entries.iter().find(|e| e.card.id == id)?.card.output.clone()
    }

    /// What would be lost if the app closed now.
    pub fn unfinished(&self) -> Option<Unfinished> {
        let state = self.shared.lock();
        let open = || state.entries.iter().filter(|e| !e.gone);
        if open().any(|e| matches!(e.card.status, Status::Waiting | Status::Working)) {
            return Some(Unfinished::Video);
        }
        let by_hand = |e: &Entry| !e.fixes.is_empty() || e.photos.values().any(|photo| photo.anchor.is_some());
        let words = |e: &Entry| e.card.status == Status::Checking || (e.card.status != Status::Done && by_hand(e));
        open().any(words).then_some(Unfinished::Words)
    }

    /// Stops everything and waits a moment for the engine to be gone, so no process or half a video is left behind.
    pub fn close(&self) {
        self.shared.stop_setup.store(true, Ordering::Relaxed);
        {
            let mut state = self.shared.lock();
            state.closing = true;
            for entry in &state.entries {
                entry.cancel.store(true, Ordering::Relaxed);
                entry.still.store(true, Ordering::Relaxed);
            }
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

/// What the window says about a song that did not come.
fn song_error(error: &str) -> String {
    let full = ["os error 28", "os error 112", "No space left"].iter().any(|part| error.contains(part));
    if error.starts_with("SONG_FAILED") && !full {
        "This song did not download. Try again.".into()
    } else if error.starts_with("SONG_GONE") {
        "This song is gone. Pick another one, or choose your file again.".into()
    } else {
        errors::plain(error)
    }
}

/// How long a removed video can be put back. The window offers it for a little less.
const UNDO: Duration = Duration::from_secs(12);

/// Deletes what is left of a removed video, unless it was put back.
fn forget(shared: &Shared, id: u64) {
    let mut left = None;
    shared.lock().entries.retain(|entry| {
        let over = entry.card.id == id && entry.gone;
        if over {
            left = (entry.card.status != Status::Working).then(|| shared.job(entry, "video").folder);
            entry.cancel.store(true, Ordering::Relaxed);
        }
        !over
    });
    if let Some(folder) = left {
        let _ = std::fs::remove_dir_all(folder);
        let _ = std::fs::remove_dir_all(shared.photo_folder(id));
    }
    shared.wake.notify_all();
}

/// What the person would lose.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Unfinished {
    /// A video is being made.
    Video,
    /// Words were corrected or photos placed for a video that is not made yet.
    Words,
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
    state.entries.iter().filter(|e| !e.gone).find_map(|entry| {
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
    let busy = |e: &Entry| !e.gone && is(e, &[Status::Opening, Status::Waiting, Status::Working]);
    if state.setup.status != SetupStatus::Ready {
        return None;
    }
    let next: &[Status] = if state.entries.iter().any(busy) {
        &[Status::Working]
    } else {
        &[Status::Ready, Status::Checking, Status::Done]
    };
    let entry = state.entries.iter_mut().find(|e| e.study && !e.gone && is(e, next))?;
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
        if let Ok(Study { sound, voice, faces }) = studied {
            shared.change(id, |entry| {
                entry.sound = sound;
                entry.voice = voice;
                entry.faces = faces;
                entry.card.studied = true;
            });
        }
    }
}

/// What stills are missing of one video that waits for the person: the job, what goes in, and which of the visuals. One
/// of the person's own files comes alone, so a file that cannot be read keeps no other from being drawn.
struct Stills {
    id: u64,
    job: Job,
    cut: PathBuf,
    prepared: Prepared,
    title: String,
    settings: Settings,
    fixes: BTreeMap<usize, String>,
    photos: Vec<Placed>,
    visuals: Vec<Timed>,
    wanted: Vec<usize>,
}

fn undrawn(shared: &Shared, state: &mut State) -> Option<Stills> {
    let waits = |e: &&mut Entry| !e.gone && e.card.status == Status::Checking;
    state.entries.iter_mut().filter(waits).find_map(|entry| {
        let visuals = entry.timed();
        let missing = |(_, (id, _, time, drawn)): &(usize, &Timed)| {
            time.is_some() && entry.shots.iter().any(|shot| shot.id == *id && shot.drawn != *drawn)
        };
        let all: Vec<usize> = visuals.iter().enumerate().filter(missing).map(|(n, _)| n).collect();
        let first = *all.first()?;
        let own = |n: &usize| visuals[*n].1.file.is_some();
        let wanted = if own(&first) { vec![first] } else { all.into_iter().filter(|n| !own(n)).collect() };
        entry.still = Arc::default();
        let mut job = shared.job(entry, "broll");
        job.cancel = entry.still.clone();
        Some(Stills {
            id: entry.card.id,
            job,
            cut: shared.job(entry, "video").project(),
            prepared: entry.prepared.clone()?,
            title: entry.card.title.clone(),
            settings: entry.settings.clone().unwrap_or_default(),
            fixes: entry.card.fixes.clone(),
            photos: placed(entry),
            visuals,
            wanted,
        })
    })
}

/// Draws the stills of the visuals while the person looks through them.
fn draw_all(shared: &Shared) {
    loop {
        let next = {
            let mut state = shared.lock();
            loop {
                if state.closing {
                    return;
                }
                if let Some(next) = undrawn(shared, &mut state) {
                    break next;
                }
                state = shared.wake.wait(state).unwrap_or_else(|broken| broken.into_inner());
            }
        };
        let Stills { id, job, cut, prepared, title, settings, fixes, photos, visuals, wanted } = next;
        let broll: Vec<Clipped> = visuals.iter().map(|(_, clipped, ..)| clipped.clone()).collect();
        let extras = Extras { fixes: Some(&fixes), photos: &photos, broll: &broll, song: None };
        let note = |n: usize, still: std::result::Result<String, &str>| {
            shared.change(id, |entry| {
                let (shot, _, _, drawn) = &visuals[n];
                let Some(shot) = entry.shots.iter_mut().find(|one| one.id == *shot) else { return };
                shot.drawn = drawn.clone();
                shot.error = still.as_ref().err().map(|error| errors::plain(error));
                if let Ok(picture) = still {
                    shot.picture = Some(picture);
                    shot.stills += 1;
                }
            });
        };
        let mut left = wanted.clone();
        let went = stages::stills(&job, &cut, &prepared, extras, &title, &settings, &wanted, &mut |n, picture| {
            left.retain(|one| *one != n);
            note(n, Ok(picture));
        });
        let _ = std::fs::remove_dir_all(&job.folder);
        if let Err(error) = went.as_ref().err().filter(|error| *error != CANCELLED).map_or(Ok(()), Err) {
            shared.log(&format!("B-roll: {error}"));
            // Not tried again until it is changed. A card is drawn in the video all the same.
            for n in left {
                if broll[n].file.is_some() {
                    note(n, Err(error));
                } else {
                    note(n, Ok(String::new()));
                }
            }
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
                if let Some(entry) = state.entries.iter().find(|e| !e.gone && e.card.status == Status::Opening) {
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
        let (id, job, prepared, settings) = {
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
                    .filter(|e| !e.gone && e.card.status == Status::Waiting)
                    .min_by_key(|e| !e.checked);
                if let Some(entry) = next {
                    match setup {
                        SetupStatus::Ready => {
                            entry.card.status = Status::Working;
                            entry.card.stage = "Starting".into();
                            break (
                                entry.card.id,
                                shared.job(entry, "video"),
                                entry.prepared.clone(),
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
        work(shared, id, &job, prepared, &settings);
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

fn work(shared: &Shared, id: u64, job: &Job, prepared: Option<Prepared>, settings: &Settings) {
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
        // Before the long work: a song that cannot be had is better known now.
        song_ready(shared, id, job)?;
        let prepared = match prepared {
            Some(prepared) => prepared,
            None => {
                let mut prepared = stages::prepare(job, settings, &mut progress)?;
                // The cuts are shown while the face is looked for.
                shared.change(id, |entry| {
                    // Photos need their words chosen, whatever the option says.
                    let photo = entry.card.photos.iter().any(|card| card.status != PhotoStatus::Unusable);
                    entry.asks = settings.check_words || settings.broll || photo;
                    entry.take(Some(prepared.clone()));
                });
                prepared.faces = stages::find_faces(job, &prepared, &mut progress)?;
                let mut asks = false;
                shared.change(id, |entry| {
                    entry.prepared = Some(prepared.clone());
                    entry.propose(settings, &shared.next);
                    asks = entry.asks;
                });
                if asks {
                    return Ok(None);
                }
                prepared
            }
        };
        // Read only now: the title can still be typed while the video is being listened to.
        let chosen = shared.lock().entries.iter().find(|e| e.card.id == id).map(|e| {
            let broll = if settings.broll { e.visuals() } else { Vec::new() };
            let broll: Vec<Clipped> = broll.into_iter().map(|(_, clipped)| clipped).collect();
            (e.card.title.clone(), placed(e), broll, Made { recipe: e.recipe(settings), prepared: prepared.clone() })
        });
        let (title, photos, broll, made) = chosen.ok_or(CANCELLED)?;
        let song = song_ready(shared, id, job)?;
        let extras = Extras { fixes: Some(&made.recipe.fixes), photos: &photos, broll: &broll, song: song.as_deref() };
        let output = stages::finish(job, &prepared, extras, &title, settings, &mut progress)?;
        Ok(Some((output, made)))
    })();
    // Whatever the engine says, that is why.
    let result =
        result.map_err(
            |error| {
                if error != CANCELLED && !job.source.is_file() { format!("FILE_GONE: {error}") } else { error }
            },
        );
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
            Ok(Some((output, made))) => {
                entry.card.status = Status::Done;
                entry.card.progress = 1.0;
                entry.card.output = Some(output);
                entry.card.made += 1;
                entry.made = Some(made);
                entry.restart = false;
            }
            Ok(None) => entry.stopped(),
            Err(error) if error == CANCELLED || entry.cancel.load(Ordering::Relaxed) => entry.stopped(),
            Err(error) => {
                entry.card.status = Status::Failed;
                entry.card.bad_folder = error.starts_with("OUTPUT_FOLDER");
                entry.card.bad_song = error.starts_with("SONG_");
                entry.card.error = Some(errors::plain(&error));
            }
        }
        // It was removed and put back while it stopped.
        if entry.restart && !entry.gone {
            entry.again();
        }
    });
    if !shared.lock().entries.iter().any(|e| e.card.id == id) {
        let _ = std::fs::remove_dir_all(shared.photo_folder(id));
    }
    // Removed from the window, or stopped, while its words waited to be checked: its folder is not needed.
    if !shared.lock().entries.iter().any(|e| e.card.id == id && e.card.status == Status::Checking) {
        let _ = std::fs::remove_dir_all(&job.folder);
    }
}

/// The file of the song of a video that is being made, downloaded again when it is gone. A video never loses its music
/// silently: without the file this is an error.
fn song_ready(shared: &Shared, id: u64, job: &Job) -> crate::Result<Option<PathBuf>> {
    let Some(song) = shared.entry(id, |entry| entry.card.song.clone()).flatten() else { return Ok(None) };
    if !shared.songs.here(&song) {
        shared.change(id, |entry| {
            if !entry.cancel.load(Ordering::Relaxed) {
                entry.card.stage = "Getting your song".into();
            }
        });
    }
    let went = shared.songs.ready(&song, &job.cancel);
    // Another video may have waited for this download.
    let error = went.as_ref().err().map(|error| song_error(if error == CANCELLED { "SONG_FAILED" } else { error }));
    shared.give(&song, error.as_deref());
    went.map(Some)
}

/// The photos that have a word, for the finished video.
fn placed(entry: &Entry) -> Vec<Placed> {
    let ready = entry.card.photos.iter().filter(|card| card.status == PhotoStatus::Ready);
    ready
        .filter_map(|card| {
            let file = entry.photos.get(&card.id)?.file.clone();
            Some(Placed { file, word: card.word?, seconds: card.seconds, spot: card.spot })
        })
        .collect()
}

fn keep_log(shared: &Shared, job: &Job) {
    if let Ok(log) = std::fs::read_to_string(job.folder.join("engine.log")) {
        let tail: Vec<&str> = log.lines().rev().take(20).collect();
        shared.log(&tail.into_iter().rev().collect::<Vec<_>>().join("\n"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const S: i64 = 1_000_000;

    /// A queue without its threads, with one video that is ready.
    fn queue() -> Queue {
        queue_with(songs::test::good())
    }

    fn queue_with(get: Box<songs::Get>) -> Queue {
        static COUNT: AtomicU64 = AtomicU64::new(0);
        let name = format!("queue{}", COUNT.fetch_add(1, Ordering::Relaxed));
        let work = songs::test::folder(&name).with_extension("work");
        std::fs::create_dir_all(&work).unwrap();
        let shared = Shared {
            engine: EngineConfig { exe: PathBuf::new(), data: PathBuf::new(), fetches: false, env: Vec::new() },
            work,
            state: Mutex::new(State {
                setup: Setup { status: SetupStatus::Ready, progress: 1.0, error: None },
                entries: Vec::new(),
                closing: false,
            }),
            wake: Condvar::new(),
            notify: Box::new(|| {}),
            songs: songs::test::songs(&name, &["one", "two"], get),
            checking_songs: AtomicBool::new(false),
            next: AtomicU64::new(1),
            stop_setup: Arc::default(),
        };
        let queue = Queue { shared: Arc::new(shared), alone: None };
        queue.add(vec!["a.mov".into()]);
        queue.shared.change(1, |entry| entry.card.status = Status::Ready);
        queue
    }

    /// The words of "one two three two", which start every second, with the pause before the third cut to `pause`.
    fn prepared(pause: i64) -> Prepared {
        let texts = ["one", "two", "three", "two"];
        let words = texts.iter().enumerate().map(|(i, text)| {
            let start_us = i as i64 * S - if i > 1 { S - pause } else { 0 };
            Word { text: (*text).into(), start_us, end_us: start_us + S / 4, sure: 1.0 }
        });
        let kept = vec![(0, S + pause), (2 * S, 2 * S)];
        Prepared { clip: Clip::default(), words: words.collect(), duration_us: 3 * S + pause, kept, faces: Vec::new() }
    }

    fn check(queue: &Queue, pause: i64) {
        queue.shared.change(1, |entry| {
            entry.asks = true;
            entry.take(Some(prepared(pause)));
            entry.card.status = Status::Checking;
        });
    }

    fn finish(queue: &Queue, settings: &Settings) {
        queue.shared.change(1, |entry| {
            entry.made = Some(Made { recipe: entry.recipe(settings), prepared: entry.prepared.clone().unwrap() });
            entry.card.status = Status::Done;
            entry.card.output = Some("a edited.mp4".into());
        });
    }

    fn card(queue: &Queue, settings: &Settings) -> Card {
        queue.view(settings).cards.remove(0)
    }

    #[test]
    fn corrections_and_photos_stay_when_a_video_is_stopped_or_made_again() {
        let (queue, natural) = (queue(), Settings::default());
        let tight = Settings { cuts: Cuts::Tight, ..natural.clone() };
        queue.add_photos(1, vec!["a.jpg".into()]);
        let photo = card(&queue, &natural).photos[0].id;
        let done = |fixes: &[(usize, &str)], place| {
            let card = card(&queue, &natural);
            let is: Vec<_> = card.fixes.iter().map(|(at, text)| (*at, text.as_str())).collect();
            assert_eq!((is.as_slice(), card.photos[0].word, card.lost), (fixes, place, 0));
        };
        queue.start(Some(1), &natural);
        check(&queue, S / 2);
        queue.fix_word(1, 3, Some("too".into()));
        queue.fix_word(1, 0, Some(String::new()));
        queue.place_photo(1, photo, Some(2), 3);
        done(&[(0, ""), (3, "too")], Some(2));
        // Stopped and started again, with other cuts.
        queue.cancel(1);
        assert_eq!(card(&queue, &natural).status, Status::Ready);
        assert_eq!(queue.unfinished(), Some(Unfinished::Words));
        queue.start(Some(1), &tight);
        check(&queue, S / 5);
        done(&[(0, ""), (3, "too")], Some(2));
        // Finished and made again.
        queue.words_checked(1);
        assert!(card(&queue, &tight).drawing);
        finish(&queue, &tight);
        assert_eq!(queue.unfinished(), None);
        queue.start(Some(1), &natural);
        check(&queue, S / 2);
        done(&[(0, ""), (3, "too")], Some(2));
        assert_eq!(queue.unfinished(), Some(Unfinished::Words));
        // Given back as it was heard.
        queue.fix_word(1, 0, None);
        done(&[(3, "too")], Some(2));
    }

    #[test]
    fn a_dragged_photo_keeps_its_place_through_everything() {
        let (queue, natural) = (queue(), Settings::default());
        let tight = Settings { cuts: Cuts::Tight, ..natural.clone() };
        queue.add_photos(1, vec!["a.jpg".into()]);
        let photo = card(&queue, &natural).photos[0].id;
        let spot = Spot { x: 0.3, y: 0.7, width: 0.4 };
        let is = |settings: &Settings| card(&queue, settings).photos[0].spot;
        // Not before it was looked at.
        queue.move_photo(1, photo, Some(spot));
        assert_eq!(is(&natural), None);
        queue.shared.change(1, |entry| {
            entry.card.clip = Some(Clip { width: 1080, height: 1920, ..Clip::default() });
            entry.card.photos[0].size = Some((3000, 4000));
            entry.card.photos[0].status = PhotoStatus::Ready;
        });
        queue.start(Some(1), &natural);
        check(&queue, S / 2);
        queue.place_photo(1, photo, Some(2), 3);
        queue.move_photo(1, photo, Some(spot));
        assert_eq!(is(&natural), Some(spot));
        // Another word, another time, a corrected word.
        queue.place_photo(1, photo, Some(1), 5);
        queue.fix_word(1, 3, Some("too".into()));
        assert_eq!(is(&natural), Some(spot));
        // Stopped and started again with other cuts, removed and put back.
        queue.cancel(1);
        queue.start(Some(1), &tight);
        check(&queue, S / 5);
        queue.hide(1);
        assert!(queue.restore(1));
        let now = card(&queue, &tight);
        assert_eq!((now.photos[0].spot, now.photos[0].word, now.photos[0].seconds), (Some(spot), Some(1), 5));
        // The finished video gets it, and while that is drawn it stays.
        queue.words_checked(1);
        queue.move_photo(1, photo, None);
        assert_eq!(placed(&queue.shared.lock().entries[0])[0].spot, Some(spot));
        finish(&queue, &tight);
        assert!(!card(&queue, &tight).changed);
        // Moved after that the video is not the same any more, until the photo is back.
        queue.move_photo(1, photo, Some(Spot { x: 0.31, ..spot }));
        let now = card(&queue, &tight);
        assert!(now.changed && !now.recut);
        assert_eq!(queue.preview(1, &tight).unwrap().photos[0].x, 0.31);
        queue.move_photo(1, photo, Some(spot));
        assert!(!card(&queue, &tight).changed);
        queue.move_photo(1, photo, None);
        assert!(card(&queue, &tight).changed && !queue.preview(1, &tight).unwrap().photos[0].own);
        // Made again it is where it was put last.
        queue.move_photo(1, photo, Some(Spot { x: 9.0, ..spot }));
        queue.start(Some(1), &natural);
        check(&queue, S / 2);
        assert_eq!(is(&natural), Some(Spot { x: 0.8, ..spot }));
        // Nonsense is not taken.
        queue.move_photo(1, photo, Some(Spot { y: f64::NAN, ..spot }));
        assert_eq!(is(&natural), Some(Spot { x: 0.8, ..spot }));
    }

    #[test]
    fn a_correction_whose_word_is_not_heard_any_more_is_not_put_on_another() {
        let (queue, settings) = (queue(), Settings::default());
        check(&queue, S / 2);
        queue.fix_word(1, 3, Some("too".into()));
        queue.shared.change(1, |entry| {
            let mut other = prepared(S / 2);
            other.words[3].text = "tune".into();
            entry.take(Some(other));
        });
        let now = card(&queue, &settings);
        assert_eq!((now.fixes.len(), now.lost), (0, 1));
    }

    #[test]
    fn stopping_a_remake_brings_the_finished_video_back() {
        let (queue, settings) = (queue(), Settings::default());
        check(&queue, S / 2);
        finish(&queue, &settings);
        queue.start(Some(1), &settings);
        assert_eq!(card(&queue, &settings).cut_us, None);
        queue.cancel(1);
        let now = card(&queue, &settings);
        assert_eq!((now.status, now.changed), (Status::Done, false));
        assert_eq!((now.cut_us, now.output), (Some(3 * S + S / 2), Some("a edited.mp4".into())));
    }

    #[test]
    fn a_finished_video_tells_when_it_would_be_different_now() {
        let (queue, settings) = (queue(), Settings::default());
        check(&queue, S / 2);
        finish(&queue, &settings);
        let changed = |settings: &Settings| card(&queue, settings).changed;
        assert!(!changed(&settings));
        assert!(changed(&Settings { look: Look::Box, ..settings.clone() }));
        // Without a title it does not matter how long it stays, and checking the words changes nothing by itself.
        assert!(!changed(&Settings { title_fades: true, check_words: true, ..settings.clone() }));
        queue.set_title(1, "  ".into());
        assert!(!changed(&settings));
        queue.set_title(1, "New".into());
        assert!(changed(&settings));
    }

    #[test]
    fn a_removed_video_can_be_put_back_with_what_was_done_to_it() {
        let (queue, settings) = (queue(), Settings::default());
        check(&queue, S / 2);
        queue.fix_word(1, 3, Some("too".into()));
        queue.hide(1);
        assert!(queue.view(&settings).cards.is_empty() && queue.unfinished().is_none());
        assert!(queue.restore(1));
        assert_eq!(card(&queue, &settings).fixes.len(), 1);
        // One that was being made stops at once and starts again when it is put back.
        queue.shared.change(1, |entry| entry.card.status = Status::Working);
        queue.hide(1);
        assert!(queue.shared.lock().entries[0].cancel.load(Ordering::Relaxed));
        queue.shared.change(1, Entry::stopped);
        assert!(queue.restore(1));
        assert_eq!(card(&queue, &settings).status, Status::Waiting);
        // Later it is gone for good.
        queue.hide(1);
        forget(&queue.shared, 1);
        assert!(!queue.restore(1) && queue.shared.lock().entries.is_empty());
    }

    /// Waits until no song is on its way.
    fn arrived(queue: &Queue) {
        for _ in 0..500 {
            if queue.songs().songs.iter().all(|row| queue.shared.songs.coming(row.id()).is_none())
                && queue.shared.lock().entries.iter().all(|entry| entry.wants.is_none())
            {
                return;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        panic!("a song is still on its way");
    }

    fn tune(queue: &Queue, at: usize) -> Option<String> {
        queue.view(&Settings::default()).cards[at].song.as_ref().map(|song| song.id.clone())
    }

    #[test]
    fn the_last_song_that_was_clicked_wins() {
        // "one" arrives only after "two".
        let two = Arc::new(AtomicBool::new(false));
        let seen = two.clone();
        let queue = queue_with(Box::new(move |url, stop, take| {
            while url.ends_with("one.m4a") && !seen.load(Ordering::Relaxed) {
                std::thread::sleep(Duration::from_millis(5));
            }
            songs::test::good()(url, stop, take)
        }));
        let settings = Settings::default();
        queue.choose_song(1, "one");
        queue.choose_song(1, "two");
        assert_eq!(card(&queue, &settings).song_coming.unwrap().0, "Song two");
        while queue.shared.songs.coming("two").is_some() || tune(&queue, 0).is_none() {
            std::thread::sleep(Duration::from_millis(5));
        }
        two.store(true, Ordering::Relaxed);
        arrived(&queue);
        assert_eq!((tune(&queue, 0), queue.songs().recent), (Some("two".into()), vec!["two".to_owned()]));
        // Both are here now. The first one is chosen at once, and taken away again.
        queue.choose_song(1, "one");
        assert_eq!(tune(&queue, 0).as_deref(), Some("one"));
        queue.remove_song(1);
        assert_eq!(tune(&queue, 0), None);
    }

    #[test]
    fn a_song_that_does_not_come_changes_nothing() {
        let queue = queue_with(Box::new(|url, stop, take| {
            if url.ends_with("two.m4a") { Err("OFFLINE: no".into()) } else { songs::test::good()(url, stop, take) }
        }));
        let settings = Settings::default();
        queue.choose_song(1, "one");
        arrived(&queue);
        queue.choose_song(1, "two");
        arrived(&queue);
        let now = card(&queue, &settings);
        assert_eq!(now.song_error.as_deref(), Some("This song did not download. Try again."));
        assert_eq!((now.song.unwrap().id.as_str(), queue.songs().online), ("one", Some(false)));
        // What was never on the list is not a song.
        queue.choose_song(1, "../three");
        assert_eq!(tune(&queue, 0).as_deref(), Some("one"));
        // Started while it is on its way, the video wants it all the same, and says so when it does not come.
        let two = queue.shared.songs.find("two").unwrap();
        queue.shared.change(1, |entry| entry.wants = Some(two));
        queue.start(Some(1), &settings);
        assert_eq!(tune(&queue, 0).as_deref(), Some("two"));
        let job = queue.shared.job(&queue.shared.lock().entries[0], "video");
        assert!(song_ready(&queue.shared, 1, &job).unwrap_err().starts_with("SONG_FAILED"));
        queue.shared.change(1, |entry| entry.card.status = Status::Failed);
        queue.start_without_song(1, &settings);
        assert_eq!((tune(&queue, 0), card(&queue, &settings).status), (None, Status::Waiting));
        assert_eq!(song_ready(&queue.shared, 1, &job), Ok(None));
    }

    #[test]
    fn who_clicks_a_song_that_is_being_downloaded_for_another_video_gets_it_too() {
        for good in [true, false] {
            let (asked, go) = (Arc::new(AtomicBool::new(false)), Arc::new(AtomicBool::new(false)));
            let (seen, wait) = (asked.clone(), go.clone());
            let queue = queue_with(Box::new(move |url, stop, take| {
                seen.store(true, Ordering::Relaxed);
                while !wait.load(Ordering::Relaxed) {
                    std::thread::sleep(Duration::from_millis(5));
                }
                if good { songs::test::good()(url, stop, take) } else { Err("OFFLINE: no".into()) }
            }));
            queue.add(vec!["b.mov".into()]);
            let id = queue.view(&Settings::default()).cards[1].id;
            queue.shared.change(id, |entry| entry.card.status = Status::Ready);
            // The first video is being made, and its song had to be downloaded again.
            let one = queue.shared.songs.find("one").unwrap();
            queue.shared.change(1, |entry| entry.sing(Some(one)));
            let job = queue.shared.job(&queue.shared.lock().entries[0], "video");
            let shared = queue.shared.clone();
            let work = std::thread::spawn(move || song_ready(&shared, 1, &job).is_ok());
            while !asked.load(Ordering::Relaxed) {
                std::thread::sleep(Duration::from_millis(5));
            }
            queue.choose_song(id, "one");
            assert!(queue.view(&Settings::default()).cards[1].song_coming.is_some());
            go.store(true, Ordering::Relaxed);
            assert_eq!(work.join().unwrap(), good);
            arrived(&queue);
            let second = queue.view(&Settings::default()).cards.remove(1);
            assert_eq!((second.song.is_some(), second.song_error.is_some()), (good, !good));
        }
    }

    #[test]
    fn every_video_has_its_own_song_and_a_new_one_starts_with_the_last() {
        let (queue, settings) = (queue(), Settings::default());
        assert_eq!(tune(&queue, 0), None);
        queue.choose_song(1, "one");
        arrived(&queue);
        queue.add(vec!["b.mov".into()]);
        let id = queue.view(&settings).cards[1].id;
        assert!(queue.view(&settings).cards[1].song_before && !card(&queue, &settings).song_before);
        queue.shared.change(id, |entry| entry.card.status = Status::Ready);
        queue.choose_song(id, "two");
        arrived(&queue);
        assert_eq!((tune(&queue, 0).as_deref(), tune(&queue, 1).as_deref()), (Some("one"), Some("two")));
        // Without music from here on, until a song is chosen again.
        queue.remove_song(id);
        queue.add(vec!["c.mov".into()]);
        assert_eq!((tune(&queue, 0).as_deref(), tune(&queue, 2)), (Some("one"), None));
    }

    #[test]
    fn another_song_makes_a_finished_video_different() {
        let (queue, settings) = (queue(), Settings::default());
        queue.choose_song(1, "one");
        arrived(&queue);
        check(&queue, S / 2);
        finish(&queue, &settings);
        let changed = || card(&queue, &settings).changed;
        assert!(!changed());
        queue.choose_song(1, "two");
        arrived(&queue);
        assert!(changed() && !card(&queue, &settings).recut);
        queue.choose_song(1, "one");
        assert!(!changed());
        queue.remove_song(1);
        assert!(changed());
        // While a video is drawn its song stays.
        queue.choose_song(1, "one");
        queue.start(Some(1), &settings);
        check(&queue, S / 2);
        queue.words_checked(1);
        queue.choose_song(1, "two");
        queue.remove_song(1);
        assert_eq!(tune(&queue, 0).as_deref(), Some("one"));
        assert_eq!(queue.preview(1, &settings), None, "it was never looked at");
        queue.shared.change(1, |entry| {
            entry.card.clip = Some(Clip { width: 1080, height: 1920, duration_us: 9 * S, ..Clip::default() });
        });
        assert_eq!(queue.preview(1, &settings).unwrap().music, Some(Music::new(20_500_000, 3 * S + S / 2, None)));
    }

    #[test]
    fn a_song_that_was_deleted_is_downloaded_again() {
        let queue = queue();
        queue.choose_song(1, "one");
        arrived(&queue);
        let file = queue.song_file(1).unwrap();
        std::fs::remove_file(&file).unwrap();
        assert_eq!(queue.song_file(1), None);
        arrived(&queue);
        assert_eq!(queue.song_file(1), Some(file));
        // One of the person's own cannot come back.
        let own = queue.shared.songs.new_own(Path::new("mine.mp3"));
        queue.shared.change(1, |entry| entry.sing(Some(own)));
        assert_eq!(queue.song_file(1), None);
        assert!(card(&queue, &Settings::default()).song_error.unwrap().contains("gone"));
    }

    #[test]
    fn visuals_stay_with_their_words_and_are_only_there_when_wanted() {
        let queue = queue();
        let on = Settings { broll: true, ..Settings::default() };
        let off = Settings::default();
        queue.start(Some(1), &on);
        check(&queue, S / 2);
        queue.add_broll(1, vec!["a.png".into()]);
        queue.add_broll(1, Vec::new());
        let ids: Vec<u64> = card(&queue, &on).broll.iter().map(|one| one.id).collect();
        assert!(card(&queue, &on).broll.iter().all(|one| one.words.is_none() && one.time.is_none()));
        // The words may be clicked in either order.
        queue.place_broll(1, ids[0], 1, 0);
        queue.place_broll(1, ids[1], 2, 3);
        let now = card(&queue, &on).broll;
        assert_eq!([now[0].words, now[1].words], [Some((0, 1)), Some((2, 3))]);
        assert!(now[0].design.unwrap().full && now[1].design.is_some());
        queue.swap_broll(1, ids[0]);
        assert!(!card(&queue, &on).broll[0].design.unwrap().full);
        finish(&queue, &on);
        assert!(!card(&queue, &on).changed);
        assert!(card(&queue, &off).changed && card(&queue, &off).recut);
        // Made again with other cuts.
        queue.start(Some(1), &on);
        check(&queue, S / 4);
        assert_eq!(card(&queue, &on).broll[1].words, Some((2, 3)));
        queue.turn_broll(1, ids[1], false);
        assert!(card(&queue, &on).broll[1].off && card(&queue, &on).broll[1].time.is_none());
        finish(&queue, &on);
        assert_eq!(queue.shared.entry(1, |entry| entry.visuals().len()), Some(1));
    }
}
