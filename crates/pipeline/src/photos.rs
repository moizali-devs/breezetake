//! Photos that pop up over the video: which files count, when each is on screen, and which word it belongs to.
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::Word;

pub const TYPES: [&str; 6] = ["jpg", "jpeg", "png", "heic", "heif", "webp"];
/// How long a photo stays when the person does not choose.
pub const SECONDS: u32 = 3;
/// A photo on screen for less than this is a flash, not a photo.
const SHORTEST_US: i64 = 1_200_000;

pub fn is_photo(path: &Path) -> bool {
    path.extension().is_some_and(|e| TYPES.iter().any(|t| e.eq_ignore_ascii_case(t)))
}

/// The spoken word a photo appears on. The word's own text is kept beside its number, as recognised before any
/// correction, so the photo finds it again when the video is made again with other cuts.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Anchor {
    pub word: usize,
    pub text: String,
}

impl Anchor {
    /// The word's number in `words`: the same one, or else the nearest that reads the same.
    pub fn find(&self, words: &[Word]) -> Option<usize> {
        let same = |at: &usize| words[*at].text == self.text;
        (0..words.len()).filter(same).min_by_key(|at| at.abs_diff(self.word))
    }
}

/// A photo as the finished video needs it.
#[derive(Clone, Debug, PartialEq)]
pub struct Placed {
    pub file: PathBuf,
    pub word: usize,
    pub seconds: u32,
}

/// When a photo is on screen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shown {
    pub start_us: i64,
    pub end_us: i64,
}

/// Times for photos that want to start at `wanted` (in order) and stay for so long, in a video of `duration_us`.
/// One at a time: a photo leaves when the next one comes, and every photo gets at least [`SHORTEST_US`]. For that the
/// later of two photos on neighbouring words waits a little, and one on the last words comes a little early.
pub fn schedule(wanted: &[(i64, i64)], duration_us: i64) -> Vec<Shown> {
    let least = SHORTEST_US.min(duration_us / wanted.len().max(1) as i64);
    let mut starts: Vec<i64> = Vec::new();
    for (start, _) in wanted {
        starts.push(starts.last().map_or(*start, |last| (*start).max(last + least)));
    }
    let mut limit = duration_us;
    for start in starts.iter_mut().rev() {
        *start = (*start).min(limit - least).max(0);
        limit = *start;
    }
    let ends = starts.iter().skip(1).copied().chain([duration_us]);
    let shown = starts.iter().zip(ends).zip(wanted);
    shown.map(|((&start_us, next), (_, stays))| Shown { start_us, end_us: (start_us + stays).min(next) }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const S: i64 = 1_000_000;

    fn times(wanted: &[(i64, i64)], duration: i64) -> Vec<(i64, i64)> {
        let shown = schedule(wanted, duration);
        for pair in shown.windows(2) {
            assert!(pair[0].end_us <= pair[1].start_us, "{shown:?}");
        }
        assert!(shown.iter().all(|s| s.start_us >= 0 && s.start_us < s.end_us && s.end_us <= duration), "{shown:?}");
        shown.iter().map(|s| (s.start_us, s.end_us)).collect()
    }

    #[test]
    fn photos_start_on_their_word_and_never_share_the_screen() {
        assert_eq!(times(&[(2 * S, 3 * S)], 20 * S), [(2 * S, 5 * S)]);
        assert_eq!(times(&[(2 * S, 3 * S), (4 * S, 3 * S)], 20 * S), [(2 * S, 4 * S), (4 * S, 7 * S)]);
        // Neighbouring words, and the same word: the second waits until the first was seen.
        assert_eq!(times(&[(2 * S, 3 * S), (2_300_000, 2 * S)], 20 * S), [(2 * S, 3_200_000), (3_200_000, 5_200_000)]);
        assert_eq!(times(&[(2 * S, 3 * S); 2], 20 * S)[1].0, 3_200_000);
    }

    #[test]
    fn photos_stay_inside_the_video() {
        assert_eq!(times(&[(0, 5 * S)], 3 * S), [(0, 3 * S)]);
        // The last word: a little early rather than a flash.
        assert_eq!(times(&[(9_800_000, 3 * S)], 10 * S), [(8_800_000, 10 * S)]);
        assert_eq!(
            times(&[(9_500_000, 3 * S), (9_800_000, 3 * S)], 10 * S),
            [(7_600_000, 8_800_000), (8_800_000, 10 * S)]
        );
        // More photos than there is time for.
        assert_eq!(times(&[(0, 3 * S); 10], 5 * S).len(), 10);
        assert!(times(&[], S).is_empty());
    }

    #[test]
    fn a_photo_finds_its_word_again() {
        let words: Vec<Word> = ["buy", "this", "cream", "or", "this", "one"]
            .map(|text| Word { text: text.into(), start_us: 0, end_us: 0, sure: 1.0 })
            .into();
        let at = |word: usize, text: &str| Anchor { word, text: text.into() }.find(&words);
        assert_eq!((at(4, "this"), at(5, "this"), at(0, "this"), at(2, "gone")), (Some(4), Some(4), Some(1), None));
    }

    #[test]
    fn photo_files_are_told_by_their_ending() {
        let photo = |name: &str| is_photo(Path::new(name));
        assert!(photo("IMG_1.HEIC") && photo("a.b.jpeg") && photo("x.WebP"));
        assert!(!photo("clip.mov") && !photo("jpg") && !photo("scan.pdf"));
    }
}
