//! The songs that can play under a video: a list of free ones, downloaded when they are chosen, and the person's own.
//! The list comes from the internet, so nothing in it is used before it was checked: a song can only come from this
//! project's own song releases and can only be written to its own name in the songs folder.
use std::collections::HashMap;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::Result;
use crate::engine::CANCELLED;

/// The list as it was when this version was built.
const SHIPPED: &str = include_str!("../songs.json");
/// The newest list. This release is never the latest one of the project: that is where the app looks for updates.
pub const LIST: &str = "https://github.com/moizali-devs/breezetake/releases/download/songs-1/songs.json";
/// Where songs may come from. A number and the file's name follow.
const RELEASES: &str = "https://github.com/moizali-devs/breezetake/releases/download/songs-";
const LARGEST_LIST: usize = 1_000_000;
const LARGEST_SONG: u64 = 40_000_000;
/// How many of the last songs are offered first.
const RECENT: usize = 3;

pub const AUDIO: [&str; 12] = ["mp3", "m4a", "aac", "wav", "aif", "aiff", "flac", "ogg", "opus", "wma", "caf", "m4b"];

pub fn is_audio(path: &Path) -> bool {
    path.extension().is_some_and(|e| AUDIO.iter().any(|t| e.eq_ignore_ascii_case(t)))
}

/// The moods in the order they are offered.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mood {
    Happy,
    Sad,
    Calm,
    Hype,
    Serious,
    Funny,
    Inspiring,
    Dark,
}

/// Where a song on the list is downloaded from, and what has to arrive.
#[derive(Clone, Debug, PartialEq)]
struct Remote {
    url: String,
    bytes: u64,
    sha256: String,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Song {
    pub id: String,
    pub title: String,
    pub artist: String,
    pub moods: Vec<Mood>,
    pub seconds: f64,
    /// None for the person's own.
    #[serde(skip)]
    remote: Option<Remote>,
}

impl Song {
    pub fn own(&self) -> bool {
        self.remote.is_none()
    }

    pub fn duration_us(&self) -> i64 {
        (self.seconds * 1e6) as i64
    }

    /// Its name in the songs folder. Another version of the same song is another file, so one that is being played or
    /// drawn into a video is never replaced.
    fn file(&self) -> String {
        match &self.remote {
            Some(remote) => format!("{}-{}.m4a", self.id, &remote.sha256[..12]),
            None => format!("own/{}.m4a", self.id),
        }
    }
}

/// Text for the window, from a file or a list: one line of at most `most` characters.
fn line(text: &str, most: usize) -> String {
    let text: String = text.chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
    text.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(most).collect()
}

fn is_name(text: &str, more: &str) -> bool {
    (1..=80).contains(&text.len())
        && text.starts_with(|c: char| c.is_ascii_alphanumeric())
        && text.chars().all(|c| c.is_ascii_alphanumeric() || more.contains(c))
}

/// A song of the list, when everything about it is as it should be.
fn checked(song: &Value) -> Option<Song> {
    let text = |key: &str| song[key].as_str().unwrap_or_default();
    let (id, url, sha256) = (text("id"), text("url"), text("sha256"));
    if !is_name(id, "-_") || id.starts_with("own-") {
        return None;
    }
    let (number, file) = url.strip_prefix(RELEASES)?.split_once('/')?;
    let numbered = (1..=6).contains(&number.len()) && number.bytes().all(|b| b.is_ascii_digit());
    if !numbered || !is_name(file, "-_.") || !file.ends_with(".m4a") || file != text("file") {
        return None;
    }
    if sha256.len() != 64 || !sha256.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')) {
        return None;
    }
    let bytes = song["bytes"].as_u64().filter(|bytes| (1..=LARGEST_SONG).contains(bytes))?;
    let seconds = song["seconds"].as_f64().filter(|seconds| (SHORTEST..=1800.0).contains(seconds))?;
    let title = line(text("title"), 80);
    if title.is_empty() {
        return None;
    }
    // A mood this version does not know is left out; the song is still under All.
    let moods = song["moods"].as_array().into_iter().flatten();
    let moods = moods.filter_map(|mood| serde_json::from_value(mood.clone()).ok()).collect();
    let remote = Some(Remote { url: url.into(), bytes, sha256: sha256.into() });
    Some(Song { id: id.into(), title, artist: line(text("artist"), 80), moods, seconds, remote })
}

/// The good songs of a list, or None when it is no list of songs at all.
fn parse(list: &str) -> Option<Vec<Song>> {
    let list: Value = serde_json::from_str(list).ok()?;
    if list["version"] != 1 {
        return None;
    }
    let mut songs: Vec<Song> = Vec::new();
    for song in list["songs"].as_array()?.iter().filter_map(checked) {
        // On a Mac and on Windows two names that differ in capitals are one file.
        if songs.len() < 500 && !songs.iter().any(|known| known.id.eq_ignore_ascii_case(&song.id)) {
            songs.push(song);
        }
    }
    (!songs.is_empty()).then_some(songs)
}

/// The last list that was downloaded, and the version of the app that did. A newer app brings a list of its own.
#[derive(Serialize, Deserialize)]
struct Saved {
    app: String,
    list: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Own {
    id: String,
    title: String,
    seconds: f64,
    /// The file it was made from, to know it again.
    from: String,
}

/// What is remembered between launches.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct Memory {
    /// The song of the last video. None when its music was taken away.
    last: Option<String>,
    recent: Vec<String>,
    own: Vec<Own>,
}

/// A sound shorter than this is no song.
pub const SHORTEST: f64 = 5.0;

/// Reads an address and gives what arrives, piece by piece, to the function. It stops when the flag is set. An error
/// starts with `OFFLINE` when nobody answered.
pub type Get = dyn Fn(&str, &AtomicBool, &mut dyn FnMut(&[u8]) -> Result<()>) -> Result<()> + Send + Sync;

struct State {
    list: Vec<Song>,
    memory: Memory,
    /// Songs on their way, 0 to 1.
    getting: HashMap<String, f32>,
    /// Why the last try for a song did not work.
    failed: HashMap<String, String>,
    /// Whether GitHub answered the last time. None before the first time.
    online: Option<bool>,
}

pub struct Songs {
    folder: PathBuf,
    get: Box<Get>,
    state: Mutex<State>,
}

/// A song in the window's list.
#[derive(Clone, Debug, Serialize)]
pub struct Row {
    #[serde(flatten)]
    song: Song,
    own: bool,
    here: bool,
    /// How much of it has arrived, while it is on its way.
    getting: Option<f32>,
    error: Option<String>,
}

impl Row {
    pub fn id(&self) -> &str {
        &self.song.id
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct Rows {
    pub online: Option<bool>,
    pub songs: Vec<Row>,
    pub own: Vec<Row>,
    /// The numbers of the songs used last, newest first.
    pub recent: Vec<String>,
}

/// What `begin` found.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Begin {
    Here,
    /// Somebody else is getting it already.
    Coming,
    /// Nobody was; the caller does it and says when it is over.
    Yours,
}

fn hash(file: &Path) -> std::io::Result<String> {
    let mut file = std::fs::File::open(file)?;
    let (mut hash, mut buffer) = (Sha256::new(), vec![0; 1 << 16]);
    loop {
        match file.read(&mut buffer)? {
            0 => return Ok(hex(hash)),
            read => hash.update(&buffer[..read]),
        }
    }
}

fn hex(hash: Sha256) -> String {
    hash.finalize().iter().map(|byte| format!("{byte:02x}")).collect()
}

/// Writes a file so that a crash leaves the old one or the new one.
fn write(file: &Path, text: &str) -> std::io::Result<()> {
    let part = file.with_extension("part");
    std::fs::write(&part, text)?;
    std::fs::rename(part, file)
}

impl Songs {
    pub fn new(folder: PathBuf, get: Box<Get>) -> Self {
        let _ = std::fs::create_dir_all(folder.join("own"));
        let saved = std::fs::read(folder.join("list.json")).ok();
        let saved: Option<Saved> = saved.and_then(|text| serde_json::from_slice(&text).ok());
        let saved = saved.filter(|saved| saved.app == env!("CARGO_PKG_VERSION"));
        let list = saved.and_then(|saved| parse(&saved.list)).or_else(|| parse(SHIPPED)).unwrap_or_default();
        let memory = match std::fs::read(folder.join("songs.json")) {
            Ok(text) => match serde_json::from_slice::<Memory>(&text) {
                Ok(memory) => {
                    clear(&folder, &memory);
                    memory
                }
                Err(_) => Memory::default(),
            },
            Err(_) => Memory::default(),
        };
        let state = State { list, memory, getting: HashMap::new(), failed: HashMap::new(), online: None };
        Self { folder, get, state: Mutex::new(state) }
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|broken| broken.into_inner())
    }

    fn save(&self, memory: &Memory) {
        let text = serde_json::to_string_pretty(memory).unwrap_or_default();
        let _ = write(&self.folder.join("songs.json"), &text);
    }

    pub fn path(&self, song: &Song) -> PathBuf {
        self.folder.join(song.file())
    }

    /// Whether its file is there. What is in it is only checked before it goes into a video.
    pub fn here(&self, song: &Song) -> bool {
        let file = std::fs::metadata(self.path(song));
        file.is_ok_and(|file| song.remote.as_ref().map_or(file.len() > 0, |remote| file.len() == remote.bytes))
    }

    pub fn rows(&self) -> Rows {
        let state = self.lock();
        let row = |song: Song| Row {
            own: song.own(),
            here: self.here(&song),
            getting: state.getting.get(&song.id).copied(),
            error: state.failed.get(&song.id).cloned(),
            song,
        };
        let own: Vec<Row> = state.memory.own.iter().rev().map(|own| row(own.song())).collect();
        let songs: Vec<Row> = state.list.iter().cloned().map(row).collect();
        let known = |id: &&String| songs.iter().chain(&own).any(|row| row.song.id == **id);
        let recent = state.memory.recent.iter().filter(known).take(RECENT).cloned().collect();
        Rows { online: state.online, recent, songs, own }
    }

    pub fn find(&self, id: &str) -> Option<Song> {
        let state = self.lock();
        let own = || state.memory.own.iter().find(|own| own.id == id).map(Own::song);
        state.list.iter().find(|song| song.id == id).cloned().or_else(own)
    }

    /// The song a new video starts with: the one used last, if it is still offered.
    pub fn last(&self) -> Option<Song> {
        let last = self.lock().memory.last.clone()?;
        self.find(&last)
    }

    /// This song was chosen, or none.
    pub fn remember(&self, song: Option<&str>) {
        let mut state = self.lock();
        state.memory.last = song.map(str::to_owned);
        if let Some(song) = song {
            state.memory.recent.retain(|id| id != song);
            state.memory.recent.insert(0, song.to_owned());
            state.memory.recent.truncate(12);
        }
        self.save(&state.memory);
    }

    /// Asks for the newest list. The one there is stays when nobody answers or the answer is no good.
    pub fn check(&self, stop: &AtomicBool) {
        let mut list = Vec::new();
        let went = (self.get)(LIST, stop, &mut |piece| {
            list.extend_from_slice(piece);
            if list.len() > LARGEST_LIST { Err("TOO_LARGE".into()) } else { Ok(()) }
        });
        let answered = !went.as_ref().is_err_and(|error| error.starts_with("OFFLINE"));
        let list = went.ok().and_then(|()| String::from_utf8(list).ok());
        let songs = list.as_deref().and_then(parse);
        let mut state = self.lock();
        state.online = Some(answered);
        if let (Some(songs), Some(list)) = (songs, list) {
            state.list = songs;
            let saved = Saved { app: env!("CARGO_PKG_VERSION").into(), list };
            let _ = write(&self.folder.join("list.json"), &serde_json::to_string(&saved).unwrap_or_default());
        }
    }

    /// Says who gets a song that is wanted. After [`Begin::Yours`] comes `done`.
    pub fn begin(&self, song: &Song) -> Begin {
        let mut state = self.lock();
        if state.getting.contains_key(&song.id) {
            return Begin::Coming;
        }
        if self.here(song) {
            return Begin::Here;
        }
        state.failed.remove(&song.id);
        state.getting.insert(song.id.clone(), 0.0);
        Begin::Yours
    }

    pub fn coming(&self, id: &str) -> Option<f32> {
        self.lock().getting.get(id).copied()
    }

    /// Getting the song is over; an error is shown on its row.
    pub fn done(&self, song: &Song, error: Option<String>) {
        let mut state = self.lock();
        state.getting.remove(&song.id);
        if let Some(error) = error {
            state.failed.insert(song.id.clone(), error);
        }
    }

    /// Downloads a song. Only a file that is exactly the one on the list gets its name.
    pub fn download(&self, song: &Song, stop: &AtomicBool, progress: &mut dyn FnMut()) -> Result<()> {
        let Some(remote) = &song.remote else { return Err("SONG_GONE".into()) };
        let file = self.path(song);
        let part = file.with_extension("part");
        let went = self.arrive(song, remote, &part, stop, progress);
        let went = went.and_then(|()| std::fs::rename(&part, &file).map_err(|e| format!("SONG_FAILED: {e}")));
        if went.is_err() {
            let _ = std::fs::remove_file(&part);
        }
        match &went {
            Ok(()) => self.lock().online = Some(true),
            Err(error) if error.contains("OFFLINE") => self.lock().online = Some(false),
            Err(_) => {}
        }
        went
    }

    fn arrive(
        &self,
        song: &Song,
        remote: &Remote,
        part: &Path,
        stop: &AtomicBool,
        progress: &mut dyn FnMut(),
    ) -> Result<()> {
        let failed = |e: std::io::Error| format!("SONG_FAILED: {e}");
        let mut file = std::fs::File::create(part).map_err(failed)?;
        let (mut hash, mut done, mut told) = (Sha256::new(), 0, 0.0);
        (self.get)(&remote.url, stop, &mut |piece| {
            done += piece.len() as u64;
            if done > remote.bytes {
                return Err("SONG_FAILED: more than the list says".into());
            }
            hash.update(piece);
            file.write_all(piece).map_err(failed)?;
            let share = done as f32 / remote.bytes as f32;
            if share - told >= 0.02 {
                told = share;
                if let Some(getting) = self.lock().getting.get_mut(&song.id) {
                    *getting = share;
                }
                progress();
            }
            Ok(())
        })
        .map_err(|error| if error == CANCELLED { error } else { format!("SONG_FAILED: {error}") })?;
        if done != remote.bytes || hex(hash) != remote.sha256 {
            return Err("SONG_FAILED: not the file on the list".into());
        }
        file.sync_all().map_err(failed)
    }

    /// The song's file for a video that is being made, checked, and downloaded again when it is gone or damaged.
    pub fn ready(&self, song: &Song, stop: &AtomicBool) -> Result<PathBuf> {
        let file = self.path(song);
        loop {
            if stop.load(Ordering::Relaxed) {
                return Err(CANCELLED.into());
            }
            match self.begin(song) {
                Begin::Coming => std::thread::sleep(Duration::from_millis(80)),
                Begin::Here => match &song.remote {
                    Some(remote) if hash(&file).ok().as_deref() != Some(&remote.sha256) => {
                        std::fs::remove_file(&file).map_err(|e| format!("SONG_FAILED: {e}"))?;
                    }
                    _ => return Ok(file),
                },
                Begin::Yours => {
                    let went = self.download(song, stop, &mut || {});
                    self.done(song, None);
                    return went.map(|()| file);
                }
            }
        }
    }

    /// The person's own song made from this file before, if it is still here.
    pub fn known(&self, from: &str) -> Option<Song> {
        let own = self.lock().memory.own.iter().find(|own| own.from == from).map(Own::song);
        own.filter(|song| self.here(song))
    }

    /// A song that will be made from the person's file `name`. `seconds` are known when it is.
    pub fn new_own(&self, name: &Path) -> Song {
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos();
        let title = line(&name.file_stem().unwrap_or_default().to_string_lossy(), 80);
        let title = if title.is_empty() { "My song".into() } else { title };
        Song { id: format!("own-{now:x}"), title, artist: String::new(), moods: Vec::new(), seconds: 0.0, remote: None }
    }

    /// The person's song is made and in its place.
    pub fn keep_own(&self, song: &Song, from: String) {
        let mut state = self.lock();
        state.memory.own.retain(|own| own.from != from);
        let Song { id, title, seconds, .. } = song.clone();
        state.memory.own.push(Own { id, title, seconds, from });
        self.save(&state.memory);
    }

    /// Takes an own song off the list. Its file goes at once, or with the next start when a video still has it.
    pub fn remove_own(&self, id: &str, used: bool) {
        let mut state = self.lock();
        let Some(at) = state.memory.own.iter().position(|own| own.id == id) else { return };
        let own = state.memory.own.remove(at);
        state.memory.recent.retain(|recent| recent != id);
        if state.memory.last.as_deref() == Some(id) {
            state.memory.last = None;
        }
        self.save(&state.memory);
        if !used {
            let _ = std::fs::remove_file(self.path(&own.song()));
        }
    }
}

impl Own {
    fn song(&self) -> Song {
        Song {
            id: self.id.clone(),
            title: self.title.clone(),
            artist: String::new(),
            moods: Vec::new(),
            seconds: self.seconds,
            remote: None,
        }
    }
}

/// Deletes half downloads and own songs that were taken off the list. Only when it is known which are on it.
fn clear(folder: &Path, memory: &Memory) {
    let files = |folder: &Path| std::fs::read_dir(folder).into_iter().flatten().flatten().map(|file| file.path());
    for file in files(folder).filter(|file| file.extension().is_some_and(|e| e == "part")) {
        let _ = std::fs::remove_file(file);
    }
    for file in files(&folder.join("own")) {
        let name = file.file_stem().unwrap_or_default().to_string_lossy().into_owned();
        if name.starts_with("own-") && !memory.own.iter().any(|own| own.id == name) {
            let _ = std::fs::remove_file(file);
        }
    }
}

/// A file as it is now, to know it again: its place, its size and when it was changed.
pub fn mark(file: &Path) -> String {
    let about = std::fs::metadata(file).ok();
    let changed = about.as_ref().and_then(|about| about.modified().ok());
    let changed = changed.and_then(|at| at.duration_since(std::time::UNIX_EPOCH).ok()).unwrap_or_default().as_millis();
    format!("{}|{}|{changed}", file.display(), about.map_or(0, |about| about.len()))
}

/// Songs for the tests here and of the queue: one that is served by `get` as the bytes "one", and so on.
#[cfg(test)]
pub(crate) mod test {
    use super::*;

    pub fn list(ids: &[&str]) -> String {
        let songs = ids.iter().map(|id| {
            let file = format!("{id}.m4a");
            let sha256 = hex(Sha256::new_with_prefix(id));
            serde_json::json!({"id": id, "title": format!("Song {id}"), "artist": "Someone", "moods": ["calm", "new"],
                "seconds": 20.5, "url": format!("{RELEASES}1/{file}"), "file": file, "bytes": id.len(),
                "sha256": sha256, "license": "CC0-1.0", "source": "https://example.org"})
        });
        serde_json::json!({"version": 1, "songs": songs.collect::<Vec<_>>()}).to_string()
    }

    pub fn folder(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("breezetake-songs-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        folder
    }

    /// Songs whose list is `ids`, and what `get` does.
    pub fn songs(name: &str, ids: &[&str], get: Box<Get>) -> Songs {
        let songs = Songs::new(folder(name), get);
        songs.lock().list = parse(&list(ids)).unwrap();
        songs
    }

    /// Gives each song what is on the list for it.
    pub fn good() -> Box<Get> {
        Box::new(|url, _, take| take(url.rsplit('/').next().unwrap().trim_end_matches(".m4a").as_bytes()))
    }
}

#[cfg(test)]
mod tests {
    use super::test::{folder, good, list, songs};
    use super::*;

    static GO: AtomicBool = AtomicBool::new(false);

    #[test]
    fn the_shipped_list_is_good() {
        let all: Value = serde_json::from_str(SHIPPED).unwrap();
        let bad = |song: &&Value| checked(song).is_none();
        assert_eq!(all["songs"].as_array().unwrap().iter().find(bad), None);
        assert_eq!(parse(SHIPPED).unwrap().len(), all["songs"].as_array().unwrap().len(), "an id is there twice");
    }

    #[test]
    fn nothing_in_a_list_is_taken_on_trust() {
        let good: Value = serde_json::from_str(&list(&["one"])).unwrap();
        let good = good["songs"][0].clone();
        let song = checked(&good).unwrap();
        assert_eq!((song.moods.as_slice(), song.own()), ([Mood::Calm].as_slice(), false));
        let evil = "https://github.com/moizali-devs/breezetake/releases/download";
        for (key, value) in [
            ("id", "../one".into()),
            ("id", "a/b".into()),
            ("id", "C:one".into()),
            ("id", "".into()),
            ("id", "own-1".into()),
            ("id", "x".repeat(200)),
            ("url", "http://github.com/moizali-devs/breezetake/releases/download/songs-1/one.m4a".into()),
            ("url", "https://github.com.example.org/one.m4a".into()),
            ("url", "https://github.com/someone/breezetake/releases/download/songs-1/one.m4a".into()),
            ("url", format!("{evil}/v0.5.0/one.m4a")),
            ("url", format!("{evil}/songs-1/../v0.5.0/one.m4a")),
            ("url", format!("{evil}/songs-/one.m4a")),
            ("url", format!("{evil}/songs-1/two.m4a")),
            ("url", format!("{evil}/songs-1/one.m4a?x=.m4a")),
            ("file", "..\\one.m4a".into()),
            ("sha256", "AB".repeat(32)),
            ("sha256", "ab".into()),
            ("title", " \n".into()),
        ] {
            let mut song = good.clone();
            song[key] = value.clone().into();
            assert_eq!(checked(&song), None, "{key}: {value}");
        }
        for (key, value) in [("bytes", 0.into()), ("bytes", 99_000_000_000u64.into()), ("bytes", Value::Null)]
            .into_iter()
            .chain([("seconds", 0.into()), ("seconds", 1e9.into()), ("seconds", "20".into())])
        {
            let mut song = good.clone();
            song[key] = value;
            assert_eq!(checked(&song), None, "{key}");
        }
        for bad in ["", "<html>", "[]", r#"{"version": 2, "songs": []}"#, r#"{"version": 1, "songs": []}"#] {
            assert_eq!(parse(bad), None, "{bad}");
        }
        // A bad song takes no other with it, and one name is one song.
        let some = list(&["one", "../two", "ONE", "three"]);
        let ids: Vec<_> = parse(&some).unwrap().into_iter().map(|song| song.id).collect();
        assert_eq!(ids, ["one", "three"]);
    }

    #[test]
    fn only_the_file_on_the_list_is_kept() {
        let bad: [(&str, fn() -> Box<Get>); 4] = [
            ("another", || Box::new(|_, _, take| take(b"eno"))),
            ("longer", || Box::new(|_, _, take| (0..9).try_for_each(|_| take(b"one")))),
            ("shorter", || Box::new(|_, _, take| take(b"on"))),
            ("broken off", || Box::new(|_, _, take| take(b"o").and(Err("OFFLINE: gone".into())))),
        ];
        for (name, get) in bad {
            let songs = songs(name, &["one"], get());
            let one = songs.find("one").unwrap();
            assert!(songs.download(&one, &GO, &mut || {}).unwrap_err().starts_with("SONG_FAILED"), "{name}");
            assert!(!songs.here(&one));
            assert_eq!(std::fs::read_dir(&songs.folder).unwrap().count(), 1, "{name}: only the folder for own songs");
            assert_eq!(songs.lock().online, (name == "broken off").then_some(false));
            std::fs::remove_dir_all(&songs.folder).unwrap();
        }
        let songs = songs("good", &["one"], good());
        let one = songs.find("one").unwrap();
        assert_eq!(songs.begin(&one), Begin::Yours);
        assert_eq!(songs.begin(&one), Begin::Coming);
        songs.download(&one, &GO, &mut || {}).unwrap();
        songs.done(&one, None);
        assert_eq!((songs.begin(&one), songs.rows().songs[0].here), (Begin::Here, true));
        // Damaged or deleted, it is there again when a video needs it.
        std::fs::write(songs.path(&one), "eno").unwrap();
        assert_eq!(std::fs::read(songs.ready(&one, &GO).unwrap()).unwrap(), b"one");
        std::fs::remove_file(songs.path(&one)).unwrap();
        assert_eq!(std::fs::read(songs.ready(&one, &GO).unwrap()).unwrap(), b"one");
        std::fs::remove_dir_all(&songs.folder).unwrap();
    }

    #[test]
    fn the_newest_good_list_is_used() {
        let place = folder("list");
        let answer = |text: &'static str| -> Box<Get> {
            Box::new(move |url, _, take| {
                assert_eq!(url, LIST);
                if text.is_empty() { Err("OFFLINE: no".into()) } else { take(text.as_bytes()) }
            })
        };
        let new: &'static str = list(&["one", "two"]).leak();
        let ids = |songs: &Songs| songs.rows().songs.into_iter().map(|row| row.song.id).collect::<Vec<_>>();
        let shipped = ids(&Songs::new(place.clone(), answer("")));
        let songs = Songs::new(place.clone(), answer(new));
        songs.check(&GO);
        assert_eq!((ids(&songs), songs.rows().online), (vec!["one".into(), "two".into()], Some(true)));
        // The next start has it as well, and neither no answer nor nonsense takes it away.
        for (text, online) in [("", false), ("<html>", true), (r#"{"version": 1, "songs": [{}]}"#, true)] {
            let songs = Songs::new(place.clone(), answer(text));
            songs.check(&GO);
            assert_eq!((ids(&songs), songs.rows().online), (vec!["one".into(), "two".into()], Some(online)), "{text}");
        }
        // A newer app starts from its own list, and a damaged file is no list.
        let saved = std::fs::read_to_string(place.join("list.json")).unwrap();
        std::fs::write(place.join("list.json"), saved.replace(env!("CARGO_PKG_VERSION"), "0.0.1")).unwrap();
        assert_eq!(ids(&Songs::new(place.clone(), answer(""))), shipped);
        std::fs::write(place.join("list.json"), "{").unwrap();
        assert_eq!(ids(&Songs::new(place.clone(), answer(""))), shipped);
        std::fs::remove_dir_all(place).unwrap();
    }

    #[test]
    fn own_songs_and_the_last_one_are_there_after_a_restart() {
        let place = folder("own");
        let songs = Songs::new(place.clone(), good());
        let mut mine = songs.new_own(Path::new("/x/My  tune.mp3"));
        assert_eq!((mine.title.as_str(), mine.own()), ("My tune", true));
        mine.seconds = 30.0;
        std::fs::write(songs.path(&mine), "sound").unwrap();
        songs.keep_own(&mine, "a".into());
        songs.remember(Some(&mine.id));
        std::fs::write(place.join("half.part"), "").unwrap();
        std::fs::write(place.join("own/own-gone.m4a"), "").unwrap();
        let songs = Songs::new(place.clone(), good());
        assert_eq!((songs.last(), songs.known("a")), (Some(mine.clone()), Some(mine.clone())));
        assert_eq!(songs.rows().recent, [mine.id.clone()]);
        assert!(!place.join("half.part").exists() && !place.join("own/own-gone.m4a").exists());
        // Gone from the list its file waits for the next start when a video still has it.
        songs.remove_own(&mine.id, true);
        assert!(songs.last().is_none() && songs.rows().own.is_empty() && songs.here(&mine));
        assert!(!Songs::new(place.clone(), good()).here(&mine));
        // Without the file that says what is whose, nothing of the person is deleted.
        std::fs::write(songs.path(&mine), "sound").unwrap();
        std::fs::write(place.join("songs.json"), "{").unwrap();
        assert!(Songs::new(place.clone(), good()).here(&mine));
        std::fs::remove_dir_all(place).unwrap();
    }

    #[test]
    fn sound_files_are_told_by_their_ending() {
        assert!(is_audio(Path::new("a.MP3")) && is_audio(Path::new("b.wav")));
        assert!(!is_audio(Path::new("a.mp4")) && !is_audio(Path::new("mp3")));
    }
}
