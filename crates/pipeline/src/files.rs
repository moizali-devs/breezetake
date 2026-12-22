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

#[cfg(test)]
mod tests {
    use super::*;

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
        let dir = std::env::temp_dir().join(format!("talking-cut-files-{}", std::process::id()));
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
