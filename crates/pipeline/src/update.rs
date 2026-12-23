//! What the app says and decides about its own updates. Fetching and installing them is in `src-tauri/src/update.rs`.
use std::io::ErrorKind;
use std::path::Path;

/// Why an update did not happen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Problem {
    /// GitHub could not be reached, or the connection broke.
    Offline,
    /// GitHub answered, but not with an update this app understands.
    Unreadable,
    /// The package is not what was signed for this version. It is never installed.
    NotGenuine,
    /// Nobody typed the password that this folder asks for.
    NotAllowed,
    DiskFull,
    Other,
}

impl Problem {
    pub fn plain(self) -> &'static str {
        match self {
            Self::Offline => {
                "GitHub, where updates come from, could not be reached. Check your internet connection, then try again. Everything else works without it."
            }
            Self::Unreadable => {
                "GitHub did not give a proper answer. Try again in a while. Your Breezetake works as before."
            }
            Self::NotGenuine => {
                "This download failed the safety check, so it was not installed. Your Breezetake is unchanged. Try again later."
            }
            Self::NotAllowed => {
                "Your computer did not allow the change. Try again and enter the password of an administrator when it asks. Your Breezetake is unchanged."
            }
            Self::DiskFull => {
                "There is not enough free space for the update. Make some room, then try again. Your Breezetake is unchanged."
            }
            Self::Other => "The update could not be installed. Your Breezetake is unchanged. Try again.",
        }
    }

    pub fn from_io(kind: ErrorKind) -> Self {
        match kind {
            ErrorKind::PermissionDenied => Self::NotAllowed,
            ErrorKind::StorageFull | ErrorKind::QuotaExceeded => Self::DiskFull,
            _ => Self::Other,
        }
    }
}

pub const MOVE_FIRST: &str = "Breezetake can only update itself in your Applications folder. Quit it, drag it onto Applications, open it from there and check again.";

/// Whether the app at `app` can be swapped for a new one. `trial` is how making a file beside it went.
pub fn can_replace(app: &Path, trial: Result<(), ErrorKind>) -> bool {
    // A downloaded app that was never moved runs from a hidden, read-only copy.
    if app.components().any(|part| part.as_os_str() == "AppTranslocation") {
        return false;
    }
    match trial {
        Ok(()) => true,
        // Somebody without administrator rights is asked for a password there.
        Err(ErrorKind::PermissionDenied) => app.parent() == Some(Path::new("/Applications")),
        Err(_) => false,
    }
}

/// The news of a version as short lines, however long the text that came with it is.
pub fn notes(text: &str) -> Vec<String> {
    let lines = text.lines().map(|line| line.trim().trim_start_matches("- ").trim()).filter(|line| !line.is_empty());
    lines.take(12).map(|line| line.chars().take(400).collect()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_place_that_can_change_is_updated() {
        let home = Path::new("/Applications/Breezetake.app");
        assert!(can_replace(home, Ok(())));
        assert!(can_replace(home, Err(ErrorKind::PermissionDenied)), "a password is asked for");
        assert!(can_replace(Path::new("/Users/me/Applications/Breezetake.app"), Ok(())));
        assert!(!can_replace(Path::new("/Volumes/Breezetake/Breezetake.app"), Err(ErrorKind::ReadOnlyFilesystem)));
        assert!(!can_replace(Path::new("/opt/apps/Breezetake.app"), Err(ErrorKind::PermissionDenied)));
        let hidden = Path::new("/private/var/folders/x/T/AppTranslocation/1-2/d/Breezetake.app");
        assert!(!can_replace(hidden, Ok(())) && !can_replace(hidden, Err(ErrorKind::ReadOnlyFilesystem)));
    }

    #[test]
    fn notes_are_short_plain_lines() {
        assert_eq!(notes("- One.\r\n\n- Two - with a dash.\nThree"), ["One.", "Two - with a dash.", "Three"]);
        assert!(notes("").is_empty());
        let long = notes(&format!("{}\n{}", "\u{e9}".repeat(900), "- a\n".repeat(50)));
        assert_eq!((long.len(), long[0].chars().count()), (12, 400));
    }

    #[test]
    fn problems_read_plainly() {
        use Problem::*;
        assert_eq!(Problem::from_io(ErrorKind::PermissionDenied), NotAllowed);
        assert_eq!(Problem::from_io(ErrorKind::StorageFull), DiskFull);
        assert_eq!(Problem::from_io(ErrorKind::NotFound), Other);
        for problem in [Offline, Unreadable, NotGenuine, NotAllowed, DiskFull, Other] {
            let text = problem.plain();
            assert!(text.contains("ry again") && !text.contains('\u{2014}'), "{text}");
        }
    }
}
