//! Names of finished videos. An existing file is never replaced.
use std::path::{Path, PathBuf};

use crate::Result;

const MAX_NAME: usize = 80;

/// A file name from the title, or from the original's name when there is no title.
pub fn stem(title: &str, source: &Path) -> String {
    let name = clean(title);
    if !name.is_empty() {
        return name;
    }
    let source = clean(&source.file_stem().unwrap_or_default().to_string_lossy());
    if source.is_empty() { "Finished video".into() } else { format!("{source} edited") }
}

fn clean(text: &str) -> String {
    let kept: String = text
        .chars()
        .map(|c| if c.is_control() || r#"/\:*?"<>|"#.contains(c) { ' ' } else { c })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    let short: String = kept.chars().take(MAX_NAME).collect();
    let name = short.trim_matches([' ', '.']).to_owned();
    // Windows keeps these names for devices, with any extension.
    let reserved = ["CON", "PRN", "AUX", "NUL"].contains(&name.to_uppercase().as_str())
        || (name.len() == 4 && ["COM", "LPT"].iter().any(|d| name.to_uppercase().starts_with(d)));
    if reserved { format!("{name} video") } else { name }
}

/// Gives the finished `part` its place in `folder`: `name.mp4`, or `name (2).mp4` and so on when that is taken.
pub fn publish(part: &Path, folder: &Path, name: &str) -> Result<PathBuf> {
    for n in 1..10_000 {
        let file = if n == 1 { format!("{name}.mp4") } else { format!("{name} ({n}).mp4") };
        let path = folder.join(file);
        // Creating the file fails when it exists, also when another video just took the name.
        match std::fs::OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(_) => {
                return std::fs::rename(part, &path).map(|()| path.clone()).map_err(|e| {
                    let _ = std::fs::remove_file(&path);
                    format!("OUTPUT_FOLDER: {e}")
                });
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(format!("OUTPUT_FOLDER: {e}")),
        }
    }
    Err("OUTPUT_FOLDER: no free name".into())
}

/// Whether finished videos can be written to `folder`, which is made when it is not there.
pub fn can_save(folder: &Path) -> Result<()> {
    let probe = folder.join(format!(".breezetake-{}-check", std::process::id()));
    std::fs::create_dir_all(folder)
        .and_then(|()| std::fs::write(&probe, "ok"))
        .and_then(|()| std::fs::remove_file(&probe))
        .map_err(|e| format!("OUTPUT_FOLDER: {e}"))
}

/// A hidden folder for the unfinished video, inside the folder it will end up in so the last step is only a rename.
/// The engine writes its own temporary file beside the name it is given, and all of it goes when the job ends. A note
/// in the app's own folder says where it is, for the next start to delete it after a crash.
pub struct Part {
    folder: PathBuf,
    note: PathBuf,
}

const PART: &str = ".breezetake-";

impl Part {
    /// `job` is the job's own folder; the note goes beside it.
    pub fn new(folder: &Path, job: &Path) -> Result<Self> {
        let id = job.file_name().unwrap_or_default().to_string_lossy();
        let part = Self { folder: folder.join(format!("{PART}{id}")), note: job.with_extension("part") };
        std::fs::write(&part.note, part.folder.to_string_lossy().as_bytes())
            .map_err(|e| format!("WORK_FOLDER: {e}"))?;
        std::fs::create_dir_all(&part.folder).map_err(|e| format!("OUTPUT_FOLDER: {e}"))?;
        Ok(part)
    }

    pub fn file(&self) -> PathBuf {
        self.folder.join("video.mp4")
    }
}

impl Drop for Part {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.folder);
        let _ = std::fs::remove_file(&self.note);
    }
}

/// Deletes the unfinished videos the notes in `work` tell of.
pub fn clear_parts(work: &Path) {
    for entry in std::fs::read_dir(work).into_iter().flatten().flatten() {
        let note = entry.path();
        if note.extension().is_none_or(|e| e != "part") {
            continue;
        }
        let folder = PathBuf::from(std::fs::read_to_string(&note).unwrap_or_default());
        if folder.file_name().is_some_and(|name| name.to_string_lossy().starts_with(PART)) {
            let _ = std::fs::remove_dir_all(folder);
        }
        let _ = std::fs::remove_file(note);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folder_that_cannot_be_written_is_known_before_the_work() {
        let dir = std::env::temp_dir().join(format!("breezetake-save-{}", std::process::id()));
        assert_eq!(can_save(&dir.join("new/one")), Ok(()));
        assert_eq!(std::fs::read_dir(dir.join("new/one")).unwrap().count(), 0);
        std::fs::write(dir.join("file"), "").unwrap();
        assert!(can_save(&dir.join("file")).unwrap_err().starts_with("OUTPUT_FOLDER"));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn after_a_crash_only_our_own_unfinished_video_is_deleted() {
        let dir = std::env::temp_dir().join(format!("breezetake-parts-{}", std::process::id()));
        let (work, out) = (dir.join("work"), dir.join("out"));
        std::fs::create_dir_all(&work).unwrap();
        for other in [".breezetake-other", "Holiday"] {
            std::fs::create_dir_all(out.join(other)).unwrap();
        }
        let part = Part::new(&out, &work.join("12-3-video")).unwrap();
        std::fs::write(part.file(), "half").unwrap();
        // A crash: nothing is dropped.
        std::mem::forget(part);
        std::fs::write(work.join("9-9-video.part"), out.join("Holiday").to_string_lossy().as_bytes()).unwrap();
        clear_parts(&work);
        assert!(!out.join(".breezetake-12-3-video").exists());
        assert!(out.join(".breezetake-other").exists() && out.join("Holiday").exists());
        assert_eq!(std::fs::read_dir(&work).unwrap().count(), 0);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn names_come_from_the_title_or_the_original() {
        let source = Path::new("/x/copy_6A.mov");
        assert_eq!(stem("Start: your brand?", source), "Start your brand");
        assert_eq!(stem("two\nlines", source), "two lines");
        assert_eq!(stem("  ", source), "copy_6A edited");
        assert_eq!(stem("../../etc", source), "etc");
        assert_eq!(stem("con", source), "con video");
        assert_eq!(stem(&"long ".repeat(60), source).chars().count(), 79);
    }

    #[test]
    fn a_taken_name_gets_a_number_and_the_old_file_stays() {
        let dir = std::env::temp_dir().join(format!("breezetake-files-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for (i, name) in ["a.mp4", "a (2).mp4", "a (3).mp4"].iter().enumerate() {
            let part = dir.join("part");
            std::fs::write(&part, format!("{i}")).unwrap();
            assert_eq!(publish(&part, &dir, "a").unwrap(), dir.join(name));
        }
        assert_eq!(std::fs::read_to_string(dir.join("a.mp4")).unwrap(), "0");
        std::fs::remove_dir_all(dir).unwrap();
    }
}
