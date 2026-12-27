//! What the person reads when something goes wrong. The engine's own words go to the log.

pub fn plain(error: &str) -> String {
    let has = |parts: &[&str]| parts.iter().any(|part| error.contains(part));
    let text = if has(&["CANCELLED"]) {
        "Stopped."
    } else if has(&["FILE_GONE", "MEDIA_MISSING"]) {
        "The original video is gone. It was moved, renamed or deleted. Put it back or drop it in again."
    } else if has(&["NO_SPEECH"]) {
        "I could not hear anyone talking in this video, so there is nothing to cut or caption. Check that it has sound."
    } else if has(&["NO_PICTURE"]) {
        "This file has sound but no picture. Drop a video instead."
    } else if has(&["DOWNLOAD_FAILED", "MODEL_INVALID"]) {
        "The speech tools could not be downloaded. Check your internet connection, then press Try again. What was already downloaded is kept."
    } else if has(&["MODEL_MISSING", "MODEL_"]) {
        "The speech tools are not on this computer yet. Connect to the internet, then press Try again."
    } else if has(&["No space left", "not enough space", "os error 28", "os error 112", "DISK_FULL"]) {
        "This computer is out of space. Free up some room, then press Try again."
    } else if has(&["SONG_GONE"]) {
        "The song for this video is gone. Choose it again or pick another one, or make the video without music."
    } else if has(&["SONG_FAILED"]) {
        "The song for this video did not download, so the video was not made. Check your internet connection, then press Try again. Or make it without music."
    } else if has(&["SONG_SILENT"]) {
        "There is no sound in this file. Choose another one."
    } else if has(&["SONG_SHORT"]) {
        "This sound is shorter than 5 seconds. Choose a longer one."
    } else if has(&["SONG_UNREADABLE"]) {
        "I cannot read the sound of this file. MP3, M4A and WAV files work, and so do videos."
    } else if has(&["NOT_A_PHOTO"]) {
        "I cannot read this photo. Save it as a JPG or PNG and add it again. JPG, PNG, HEIC and WebP work."
    } else if has(&["BROLL_UNREADABLE"]) {
        "I cannot read one of your B-roll files. Take it off the B-roll list, or save it as a JPG or MP4 and add it again."
    } else if has(&["BROLL_GONE"]) {
        "I could not find one of your B-roll files any more. Take it off the B-roll list, or put it back where it was."
    } else if has(&["PHOTO_GONE"]) {
        "I could not find this photo any more. Remove it and add it again."
    } else if has(&["Permission denied", "Operation not permitted", "os error 13", "os error 5)", "OUTPUT_FOLDER"]) {
        "I cannot save in that folder. Choose another one at Save to, then start again."
    } else if has(&["NOT_A_VIDEO"]) {
        "This does not look like a video I can open. MOV and MP4 files from a phone or camera work best."
    } else if has(&["ENGINE_STOPPED", "ENGINE_STUCK"]) {
        "The video tool stopped in the middle of this one. Press Try again. Your original video is safe."
    } else if has(&["ENGINE_MISSING"]) {
        "Part of the app is missing. Install Breezetake again."
    } else {
        "Something went wrong with this video. Press Try again. Your original video is safe."
    };
    text.to_owned()
}

#[cfg(test)]
mod tests {
    use super::plain;

    #[test]
    fn errors_read_plainly() {
        for (error, says) in [
            ("DOWNLOAD_FAILED: speech model: dns error", "internet"),
            ("writing: No space left on device (os error 28)", "out of space"),
            ("NO_SPEECH", "could not hear"),
            ("NOT_A_VIDEO: a.txt", "does not look like a video"),
            ("BROLL_UNREADABLE: NOT_A_VIDEO: x", "B-roll files"),
            ("NOT_A_PHOTO: NOT_A_VIDEO: x", "cannot read this photo"),
            ("OUTPUT_FOLDER: The system cannot find the path specified. (os error 3)", "Save to"),
            ("FILE_GONE: ENGINE_STOPPED: writing: os error 5)", "is gone"),
            ("SONG_FAILED: OFFLINE: x", "without music"),
            ("SONG_FAILED: No space left on device (os error 28)", "out of space"),
            ("SONG_UNREADABLE: NOT_A_VIDEO: x", "sound of this file"),
            ("anything else", "original video is safe"),
        ] {
            let text = plain(error);
            assert!(text.contains(says), "{error}: {text}");
            assert!(!text.contains('\u{2014}') && !text.contains('_'), "{text}");
        }
    }
}
