//! Splits the speech into captions: short, broken where a speaker would pause, and long enough on screen to read.
use std::collections::BTreeMap;

use crate::Word;
use crate::look::{self, CaptionLook};

/// Below this a caption flashes by.
pub const SHORTEST_US: i64 = 350_000;
/// A caption stays until the next one when that comes within this time, so captions never blink.
const BRIDGE_US: i64 = 600_000;
/// How long a caption stays after its last word before a longer pause.
const HOLD_US: i64 = 250_000;
/// The most words one caption can take, to bound the search.
const MOST_WORDS: usize = 14;

#[derive(Clone, Debug, PartialEq)]
pub struct Caption {
    pub start_us: i64,
    pub end_us: i64,
    pub text: String,
}

/// The words as captions show them: with the person's corrections, by word number. An empty correction hides its word.
pub fn corrected(words: &[Word], fixes: &BTreeMap<usize, String>) -> Vec<Word> {
    let mut out = Vec::new();
    for (i, word) in words.iter().enumerate() {
        let text = fixes.get(&i).unwrap_or(&word.text).split_whitespace().collect::<Vec<_>>().join(" ");
        if !text.is_empty() {
            out.push(Word { text, ..word.clone() });
        }
    }
    out
}

/// Where the words `from..=to` are in [`corrected`] words, or none when all of them are hidden.
pub fn place(from: usize, to: usize, fixes: &BTreeMap<usize, String>) -> Option<(usize, usize)> {
    let hidden = |before: usize| fixes.range(..before).filter(|(_, text)| text.trim().is_empty()).count();
    let (from, after) = (from - hidden(from), to + 1 - hidden(to + 1));
    (from < after).then(|| (from, after - 1))
}

/// Gives names on the person's list their spelling where recognition wrote them with other capitals, such as
/// "TikTok shop". A listed word without capitals changes nothing, so "Creators" can still start a sentence.
pub fn spell(words: &mut [Word], list: &[String]) {
    for (at, name) in found(words, list) {
        for (word, part) in words[at..].iter_mut().zip(name.split_whitespace()) {
            if name.chars().any(char::is_uppercase) {
                let said = bare(&word.text).to_owned();
                word.text = word.text.replacen(&said, part, 1);
            }
        }
    }
}

fn bare(text: &str) -> &str {
    text.trim_matches(|c: char| !c.is_alphanumeric())
}

/// Where the names of `list` are said: the number of their first word, and the name.
fn found<'a>(words: &[Word], list: &'a [String]) -> Vec<(usize, &'a String)> {
    let said: Vec<String> = words.iter().map(|w| bare(&w.text).to_lowercase()).collect();
    let mut found = Vec::new();
    for name in list {
        let parts: Vec<String> = name.split_whitespace().map(|part| bare(part).to_lowercase()).collect();
        if parts.is_empty() || parts.iter().any(String::is_empty) {
            continue;
        }
        let at = said.windows(parts.len()).enumerate().filter(|(_, said)| *said == parts).map(|(at, _)| at);
        found.extend(at.map(|at| (at, name)));
    }
    found
}

/// Words that belong to what follows, so a caption should not end on them.
#[rustfmt::skip]
const LEANING: &[&str] = &["a", "an", "the", "to", "of", "in", "on", "at", "for", "and", "or", "but", "my", "your",
    "our", "their", "his", "her", "its", "i", "i'm", "i've", "you're", "we're", "they're", "it's", "is", "are", "with",
    "from", "by", "as", "if", "that's", "this", "these", "than", "very", "so", "not"];

fn ends_sentence(text: &str) -> bool {
    text.trim_end_matches(['"', '\u{201d}', '\'', ')']).ends_with(['.', '!', '?', '\u{2026}'])
}

/// The text of a caption: the pause at its end says what a full stop or comma would, so those go, as in the
/// references. Question and exclamation marks stay.
fn shown(words: &[Word]) -> String {
    let text = words.iter().map(|w| w.text.as_str()).collect::<Vec<_>>().join(" ");
    text.trim_end_matches(['.', ',', ';', ':', '\u{2026}', '-', '\u{2013}', '\u{2014}', ' ']).to_owned()
}

/// Splits `words` into captions of `look`. `phrases` are names that should stay on one caption. Every word is on
/// exactly one caption, in order. `end_us` is where the video ends.
pub fn split(words: &[Word], look: CaptionLook, phrases: &[String], end_us: i64) -> Vec<Caption> {
    let n = words.len();
    let until = |to: usize| {
        let end = words[to - 1].end_us;
        match words.get(to) {
            Some(next) if next.start_us - end <= BRIDGE_US => next.start_us,
            Some(_) => end + HOLD_US,
            None => (end + HOLD_US).min(end_us.max(end)),
        }
    };
    let glued = glued(words, phrases);
    // best[i]: the cheapest way to caption the first i words, and where its last caption starts.
    let mut best: Vec<(f64, usize)> = vec![(0.0, 0)];
    for to in 1..=n {
        let mut cheapest = (f64::INFINITY, to - 1);
        for from in (to.saturating_sub(MOST_WORDS)..to).rev() {
            let text = shown(&words[from..to]);
            let wide = look::width(&text, look.size, look.weight);
            let fits = wide <= look.line * look.lines as f64
                && look::balance(&text, look.size, look.weight, look.line).len() <= look.lines;
            // One word too wide for a line still has to be shown; the engine wraps it.
            if !fits && to - from > 1 {
                break;
            }
            let shown_us = until(to) - words[from].start_us;
            let mut cost = 5.0 + best[from].0;
            if shown_us < SHORTEST_US {
                cost += 300.0 + (SHORTEST_US - shown_us) as f64 / 1_000.0;
            } else if shown_us < 550_000 {
                cost += 8.0;
            }
            cost += (wide - look.aim).max(0.0) / look.aim * 60.0;
            cost += (to - from).saturating_sub(look.words) as f64 * 9.0;
            for i in from + 1..to {
                let before = &words[i - 1];
                if ends_sentence(&before.text) {
                    cost += 60.0;
                } else if before.text.ends_with([',', ';', ':']) {
                    cost += 14.0;
                }
                if words[i].start_us - before.end_us > 400_000 {
                    cost += 25.0;
                }
            }
            if to < n {
                let last = words[to - 1].text.to_lowercase();
                if LEANING.contains(&last.as_str()) {
                    cost += 7.0;
                }
                if glued[to] {
                    cost += 40.0;
                }
            }
            if cost < cheapest.0 {
                cheapest = (cost, from);
            }
        }
        best.push(cheapest);
    }
    let mut out = Vec::new();
    let mut to = n;
    while to > 0 {
        let from = best[to].1;
        let text = look::balance(&shown(&words[from..to]), look.size, look.weight, look.line).join("\n");
        // A word that is nothing but a mark leaves no text.
        if !text.is_empty() {
            out.push(Caption { start_us: words[from].start_us, end_us: until(to), text });
        }
        to = from;
    }
    out.reverse();
    out
}

/// glued[i]: words i-1 and i are inside one of `phrases`.
fn glued(words: &[Word], phrases: &[String]) -> Vec<bool> {
    let mut glued = vec![false; words.len() + 1];
    for (at, phrase) in found(words, phrases) {
        glued[at + 1..at + phrase.split_whitespace().count()].fill(true);
    }
    glued
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::Look;

    fn speech(text: &str, each_us: i64) -> Vec<Word> {
        text.split_whitespace()
            .enumerate()
            .map(|(i, w)| Word {
                text: w.into(),
                start_us: i as i64 * each_us,
                end_us: (i as i64 + 1) * each_us - 20_000,
                sure: 1.0,
            })
            .collect()
    }

    fn texts(captions: &[Caption]) -> Vec<String> {
        captions.iter().map(|c| c.text.replace('\n', " ")).collect()
    }

    #[test]
    fn captions_break_at_sentences_and_keep_names_whole() {
        let words =
            speech("Whoever told Anna the Garden Shop had closed was having a laugh. I walk past it daily.", 280_000);
        for look in [Look::Classic, Look::Quiet, Look::Box] {
            let found = split(&words, look::captions(look), &["Garden Shop".into()], 10_000_000);
            let texts = texts(&found);
            assert!(texts.iter().any(|t| t.contains("Garden Shop")), "{texts:?}");
            assert!(texts.iter().any(|t| t.ends_with("laugh")), "{texts:?}");
            assert!(!texts.iter().any(|t| t.contains("laugh. I")), "{texts:?}");
        }
    }

    #[test]
    fn no_caption_flashes_by_in_fast_speech() {
        let words = speech(
            "So we ran for it. By ten it had got a bit dark and the way up was wet so we sat on a log to eat a pie",
            120_000,
        );
        for look in [Look::Classic, Look::Quiet, Look::Box] {
            let found = split(&words, look::captions(look), &[], 10_000_000);
            for c in &found {
                assert!(c.end_us - c.start_us >= SHORTEST_US, "{c:?}");
            }
            let all = texts(&found).join(" ").replace(['.', ','], "");
            let said = words.iter().map(|w| w.text.replace('.', "")).collect::<Vec<_>>().join(" ");
            assert_eq!(all, said);
            assert!(found.windows(2).all(|p| p[0].end_us <= p[1].start_us));
        }
    }

    #[test]
    fn listed_names_get_their_spelling() {
        let mut words = speech("Creators on TikTok shop. (Tiktok SHOP), gmv! creators", 200_000);
        spell(&mut words, &["TikTok Shop".into(), "GMV".into(), "creators".into(), "TikTok Shop US".into()]);
        let text: Vec<_> = words.iter().map(|w| w.text.as_str()).collect();
        assert_eq!(text.join(" "), "Creators on TikTok Shop. (TikTok Shop), GMV! creators");
    }

    #[test]
    fn corrections_replace_and_hide_words() {
        let words = speech("a garage quick scheme", 200_000);
        let fixes = BTreeMap::from([(1, " get  rich ".to_owned()), (3, String::new())]);
        assert_eq!([place(0, 2, &fixes), place(2, 3, &fixes)], [Some((0, 2)), Some((2, 2))]);
        assert_eq!(place(3, 3, &fixes), None);
        let shown: Vec<_> = corrected(&words, &fixes).into_iter().map(|w| w.text).collect();
        assert_eq!(shown, ["a", "get rich", "quick"]);
        assert!(split(&[], look::captions(Look::Classic), &[], 0).is_empty());
    }

    #[test]
    fn captions_end_with_the_video_and_long_words_still_show() {
        let words = speech("supercalifragilisticexpialidociousness2000andmore ends", 400_000);
        let found = split(&words, look::captions(Look::Classic), &[], 790_000);
        assert_eq!(found.len(), 2);
        assert_eq!(found[1].end_us, 790_000);
    }
}
