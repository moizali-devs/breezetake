//! Photos that pop up over the video: which files count, when each is on screen, and which word it belongs to.
use std::path::{Path, PathBuf};

use crate::Word;
use crate::look::Spot;

pub const TYPES: [&str; 6] = ["jpg", "jpeg", "png", "heic", "heif", "webp"];
/// How long a photo stays when the person does not choose.
pub const SECONDS: u32 = 3;
/// A photo on screen for less than this is a flash, not a photo.
const SHORTEST_US: i64 = 1_200_000;

pub fn is_photo(path: &Path) -> bool {
    path.extension().is_some_and(|e| TYPES.iter().any(|t| e.eq_ignore_ascii_case(t)))
}

/// A word a photo appears on or that was corrected: when it is said in the original, and its text as recognised, so it
/// is found again when the video is made again with other cuts.
#[derive(Clone, Debug, PartialEq)]
pub struct Anchor {
    source_us: i64,
    text: String,
}

/// The same word is recognised at the same moment each time. Farther away it is another one that sounds the same.
const NEAR_US: i64 = 700_000;

impl Anchor {
    /// `kept` are the stretches of the original that stay: where each starts and how long it is.
    pub fn new(word: usize, words: &[Word], kept: &[(i64, i64)]) -> Option<Self> {
        let word = words.get(word)?;
        Some(Self { source_us: in_source(word.start_us, kept), text: letters(&word.text) })
    }

    /// The word's number in `words`, if it is still there.
    pub fn find(&self, words: &[Word], kept: &[(i64, i64)]) -> Option<usize> {
        self.nearest(words, kept, |word| letters(&word.text) == self.text)
    }

    /// As [`find`](Self::find), or else the word said at that moment: a photo belongs to the moment.
    pub fn find_near(&self, words: &[Word], kept: &[(i64, i64)]) -> Option<usize> {
        self.find(words, kept).or_else(|| self.nearest(words, kept, |_| true))
    }

    fn nearest(&self, words: &[Word], kept: &[(i64, i64)], fits: impl Fn(&Word) -> bool) -> Option<usize> {
        let far = |word: &Word| (in_source(word.start_us, kept) - self.source_us).abs();
        let near = words.iter().enumerate().filter(|(_, word)| fits(word) && far(word) <= NEAR_US);
        near.min_by_key(|(_, word)| far(word)).map(|(at, _)| at)
    }
}

/// Capitals and punctuation may change with the list of names.
fn letters(text: &str) -> String {
    text.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

/// Where a time of the cut video is in the original.
fn in_source(at: i64, kept: &[(i64, i64)]) -> i64 {
    let mut before = 0;
    for (from, long) in kept {
        if at < before + long {
            return from + at - before;
        }
        before += long;
    }
    kept.last().map_or(at, |(from, long)| from + long + at - before)
}

/// A photo as the finished video needs it.
#[derive(Clone, Debug, PartialEq)]
pub struct Placed {
    pub file: PathBuf,
    pub word: usize,
    pub seconds: u32,
    /// Where the person dragged it; none leaves it to the layout.
    pub spot: Option<Spot>,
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
        let said = |starts: [i64; 6]| -> Vec<Word> {
            words.iter().zip(starts).map(|(word, at)| Word { start_us: at * S / 10, ..word.clone() }).collect()
        };
        // The original has words at 0, 1, 2, 7, 8 and 9 s; the pause in it is cut to 1 s, then to 0.2 s.
        let natural = (said([0, 10, 20, 40, 50, 60]), vec![(0, 3 * S), (6 * S, 4 * S)]);
        let tight = (said([0, 10, 20, 24, 34, 44]), vec![(0, 2_200_000), (6_800_000, 3 * S)]);
        for word in 0..6 {
            let anchor = Anchor::new(word, &natural.0, &natural.1).unwrap();
            assert_eq!(anchor.find(&tight.0, &tight.1), Some(word));
        }
        // Another word is heard there: a correction does not fit it, a photo still belongs to the moment. When nothing
        // is said there any more, neither has a word.
        let anchor = Anchor::new(4, &natural.0, &natural.1).unwrap();
        let mut other = tight.0.clone();
        other[4].text = "that".into();
        assert_eq!((anchor.find(&other, &tight.1), anchor.find_near(&other, &tight.1)), (None, Some(4)));
        other.remove(4);
        assert_eq!(anchor.find_near(&other, &tight.1), None);
        assert_eq!(Anchor::new(6, &natural.0, &natural.1), None);
    }

    #[test]
    fn photo_files_are_told_by_their_ending() {
        let photo = |name: &str| is_photo(Path::new(name));
        assert!(photo("IMG_1.HEIC") && photo("a.b.jpeg") && photo("x.WebP"));
        assert!(!photo("clip.mov") && !photo("jpg") && !photo("scan.pdf"));
    }
}
