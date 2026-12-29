//! B-roll: which pictures and cards come in over the talk, on which words, and what they say. Everything is read from
//! the transcript with plain rules, so it works offline and never says a thing the speaker did not say.
use serde::{Deserialize, Serialize};

use crate::Word;

/// What a visual is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    /// "2. Captions", as it is announced.
    Step,
    /// Every step so far, numbered.
    Steps,
    /// The things the speaker lists, each as it is said.
    List,
    /// What is said, large, with its key words marked.
    Words,
    /// The whole sentence on paper, with this part of it marked.
    Quote,
    /// A number that counts up, and what it counts.
    Number,
    /// What not to do, struck out.
    Not,
    /// A question.
    Question,
    /// A small drawing that draws itself, and its word.
    Drawing,
    /// The person's own picture or clip.
    Own,
}

/// What a visual looks like: its kind, and whether it fills the screen or leaves the speaker visible below it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Design {
    pub kind: Kind,
    pub full: bool,
}

const fn full(kind: Kind) -> Design {
    Design { kind, full: true }
}

const fn over(kind: Kind) -> Design {
    Design { kind, full: false }
}

/// A visual on its words: it comes in on the first and leaves with the last.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Visual {
    pub from: usize,
    pub to: usize,
    pub design: Design,
}

/// A piece of text and the word it comes in on. None is there from the start.
#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub text: String,
    pub at: Option<usize>,
}

/// What a card shows.
#[derive(Clone, Debug, PartialEq)]
pub enum Content {
    Step {
        text: String,
    },
    /// Numbered from 1.
    List {
        items: Vec<Item>,
    },
    /// The words `from..=to`, those in `keys` marked.
    Words {
        from: usize,
        to: usize,
        keys: Vec<usize>,
    },
    Quote {
        from: usize,
        to: usize,
        keys: Vec<usize>,
    },
    Question {
        from: usize,
        to: usize,
        keys: Vec<usize>,
    },
    Number {
        value: Amount,
        label: String,
        at: usize,
    },
    Not {
        tag: String,
        text: String,
        done: usize,
    },
    Drawing {
        drawing: &'static Drawing,
        text: String,
    },
}

/// A number as it is written: "$5.1 billion".
#[derive(Clone, Debug, PartialEq)]
pub struct Amount {
    pub prefix: String,
    pub value: f64,
    pub decimals: usize,
    pub suffix: String,
}

/// A drawing in lines, in a box of 100 by 100.
#[derive(Debug, PartialEq)]
pub struct Drawing {
    pub path: &'static str,
    words: &'static [&'static str],
}

/// A visual on screen for less than this is a flash.
pub const SHORTEST_US: i64 = 1_200_000;
/// What a proposed one gets at least.
const LEAST_US: i64 = 1_600_000;
/// The first moments belong to the speaker and the title.
const FIRST_US: i64 = 1_900_000;
/// So does the goodbye.
const LAST_US: i64 = 1_200_000;
/// A silence this long ends a phrase also without a comma.
const PAUSE_US: i64 = 600_000;
/// The most words on one card: most sentences, whole.
const PHRASE: usize = 12;
/// The most of the video that its cards may hide the speaker for.
const HIDDEN: f64 = 0.5;

#[rustfmt::skip]
static DRAWINGS: [Drawing; 18] = [
    Drawing { path: "M50 6 A44 44 0 1 1 49.9 6 Z M64 36 C61 27 38 26 37 39 C36 52 65 48 64 62 C63 75 38 74 35 64 M50 20 V80",
        words: &["money", "cash", "dollar", "dollars", "broke", "profit", "profits", "profitable", "commission", "commissions", "retainer", "retainers", "paid", "revenue", "income", "salary", "price", "budget", "expensive", "cheap", "gmv", "sales"] },
    Drawing { path: "M10 8 V90 H94 M22 72 L42 50 L58 62 L88 24 M68 22 H89 V43",
        words: &["grow", "grows", "growing", "growth", "increase", "results", "success", "views", "scale", "level", "levels", "higher", "trajectory", "progress", "winners"] },
    Drawing { path: "M50 6 A44 44 0 1 1 49.9 6 Z M50 24 V52 L68 64",
        words: &["hour", "hours", "minute", "minutes", "seconds", "late", "clock", "quick", "quickly", "fast"] },
    Drawing { path: "M12 18 H88 V90 H12 Z M12 40 H88 M32 8 V28 M68 8 V28 M36 64 L47 75 L66 54",
        words: &["week", "weeks", "month", "months", "monday", "tuesday", "wednesday", "thursday", "friday", "saturday", "sunday", "schedule", "daily", "calendar"] },
    Drawing { path: "M50 88 C8 58 4 36 16 22 C28 10 45 16 50 32 C55 16 72 10 84 22 C96 36 92 58 50 88 Z",
        words: &["love", "heart", "relationship", "girlfriend", "boyfriend", "feelings", "emotions"] },
    Drawing { path: "M32 5 H68 A8 8 0 0 1 76 13 V87 A8 8 0 0 1 68 95 H32 A8 8 0 0 1 24 87 V13 A8 8 0 0 1 32 5 Z M43 83 H57",
        words: &["phone", "app", "apps", "scroll", "scrolling", "text", "call", "social"] },
    Drawing { path: "M8 26 H30 L38 14 H62 L70 26 H92 V84 H8 Z M50 36 A18 18 0 1 1 49.9 36 Z",
        words: &["camera", "photo", "photos", "film", "filming", "content", "setup", "light"] },
    Drawing { path: "M50 10 A19 19 0 1 1 49.9 10 Z M12 92 C12 58 88 58 88 92",
        words: &["yourself", "themselves", "myself", "alone", "speaker", "boss"] },
    Drawing { path: "M34 16 A15 15 0 1 1 33.9 16 Z M6 86 C6 54 62 54 62 86 M64 18 A14 14 0 0 1 66 45 M72 56 C88 58 94 70 94 86",
        words: &["people", "creators", "creator", "friends", "team", "everyone", "customers", "audience", "followers", "community", "nobody", "family"] },
    Drawing { path: "M36 72 C36 58 22 54 22 36 A28 28 0 0 1 78 36 C78 54 64 58 64 72 Z M38 82 H62 M43 92 H57",
        words: &["idea", "ideas", "learn", "learned", "lesson", "tip", "secret", "psychology", "feedback", "course"] },
    Drawing { path: "M8 48 L50 12 L92 48 M20 40 V88 H80 V40 M42 88 V62 H58 V88",
        words: &["home", "house", "apartment", "rent"] },
    Drawing { path: "M4 12 H18 L32 64 H80 L92 26 H22 M38 76 A7 7 0 1 1 37.9 76 Z M73 76 A7 7 0 1 1 72.9 76 Z",
        words: &["shop", "buy", "buying", "store", "cart", "order", "orders", "checkout"] },
    Drawing { path: "M10 34 H90 V52 H10 Z M16 52 V92 H84 V52 M50 34 V92 M50 34 C20 34 22 6 36 10 C46 13 50 34 50 34 C50 34 54 13 64 10 C78 6 80 34 50 34",
        words: &["gift", "gifts", "giveaway", "giveaways", "incentive", "incentives", "free", "bonus"] },
    Drawing { path: "M12 12 H88 V88 H12 Z M40 32 L70 50 L40 68 Z",
        words: &["video", "videos", "youtube", "watch", "watching", "clip", "clips", "channel"] },
    Drawing { path: "M50 6 L63 36 L95 39 L71 60 L78 92 L50 75 L22 92 L29 60 L5 39 L37 36 Z",
        words: &["best", "star", "favorite", "favourite", "famous", "number-one", "winner", "achievement", "incredible"] },
    Drawing { path: "M50 8 L90 28 V72 L50 92 L10 72 V28 Z M10 28 L50 48 L90 28 M50 48 V92",
        words: &["product", "products", "box", "package", "shipping", "sample", "samples", "brand", "brands"] },
    Drawing { path: "M50 6 A44 44 0 1 1 49.9 6 Z M50 27 A23 23 0 1 1 49.9 27 Z M50 46 A4 4 0 1 1 49.9 46 Z",
        words: &["goal", "goals", "focus", "target", "niche", "purpose", "moment", "moments"] },
    Drawing { path: "M14 14 H70 A12 12 0 0 1 82 26 V90 H26 A12 12 0 0 1 14 78 Z M30 36 H64 M30 52 H64 M30 68 H50",
        words: &["book", "write", "wrote", "read", "journal", "journaling", "notes", "script", "story"] },
];

/// Words that carry no meaning of their own.
#[rustfmt::skip]
const SMALL: [&str; 149] = [
    "a", "an", "the", "and", "or", "but", "so", "if", "then", "than", "that", "this", "these", "those", "there", "here",
    "i", "i'm", "i've", "i'd", "i'll", "you", "you're", "you've", "your", "yours", "we", "we're", "our", "us", "he", "she", "it", "it's",
    "its", "they", "they're", "them", "their", "my", "me", "his", "her", "is", "are", "was", "were", "be", "been", "being", "am",
    "do", "does", "did", "don't", "doesn't", "didn't", "have", "has", "had", "having", "will", "would", "can", "can't", "could", "should",
    "to", "of", "in", "on", "at", "for", "from", "with", "without", "by", "as", "into", "about", "over", "out", "up", "down", "off",
    "not", "no", "just", "very", "really", "even", "also", "only", "more", "most", "much", "many", "some", "any", "all", "every",
    "what", "when", "where", "who", "why", "how", "which", "because", "while", "now", "well", "like", "that's", "what's", "get", "got",
    "go", "going", "gonna", "want", "wanna", "make", "it'll", "actually", "kind", "thing",
    "called", "quite", "there's", "maybe", "probably", "hopefully", "potentially", "literally", "lot", "thought", "think", "something", "anything", "actual", "too", "again", "might", "may", "before", "ever", "always", "still",
];

/// Words a card can break before.
const JOINS: [&str; 14] =
    ["and", "but", "because", "so", "that", "when", "if", "who", "or", "where", "while", "which", "until", "than"];

/// "Monday, August 12th, 2024" is a date and no list.
const DAYS: [&str; 7] = ["monday", "tuesday", "wednesday", "thursday", "friday", "saturday", "sunday"];

/// Captions repeat what is said; a card does not have to shout it.
const RUDE: [&str; 9] = ["fuck", "fucking", "fucked", "shit", "shitty", "bitch", "ass", "asshole", "bullshit"];

const COUNT: [&str; 10] = ["one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten"];

/// The word without capitals and the marks around it.
fn plain(text: &str) -> String {
    text.replace('\u{2019}', "'").trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase()
}

fn is_small(word: &Word) -> bool {
    let word = plain(&word.text);
    word.is_empty() || SMALL.contains(&word.as_str())
}

/// The mark that ends the word, a space for none.
fn mark(word: &Word) -> char {
    let end = word.text.trim_end_matches(['"', '\'', ')', '\u{201d}', '\u{2019}']).chars().last().unwrap_or(' ');
    if matches!(end, '.' | '?' | '!' | ',' | ';' | ':' | '\u{2026}' | '\u{2014}' | '\u{2013}') { end } else { ' ' }
}

fn ends_sentence(word: &Word) -> bool {
    matches!(mark(word), '.' | '?' | '!' | '\u{2026}')
}

fn begins_sentence(words: &[Word], at: usize) -> bool {
    at == 0 || ends_sentence(&words[at - 1])
}

/// The words as a card shows them: no comma or full stop at the end, a capital at the start.
fn text(words: &[Word]) -> String {
    let all: Vec<&str> = words.iter().map(|w| w.text.as_str()).collect();
    capital(all.join(" ").trim_end_matches(['.', ',', ';', ':', '\u{2026}']))
}

fn capital(text: &str) -> String {
    let mut letters = text.chars();
    letters.next().map(|first| first.to_uppercase().chain(letters).collect()).unwrap_or_default()
}

/// The first and last word of the sentence `at` is in.
fn sentence(words: &[Word], at: usize) -> (usize, usize) {
    let from = (0..at).rev().find(|&i| ends_sentence(&words[i])).map_or(0, |i| i + 1);
    let to = (at..words.len()).find(|&i| ends_sentence(&words[i])).unwrap_or(words.len() - 1);
    (from, to)
}

/// A number the speaker counts with at the start of a step: "Number two, …", "Step 3: …", "Second, …", "Four, …"
/// after three. Returns the number and the first word after it.
fn ordinal(words: &[Word], at: usize, last: usize) -> Option<(usize, usize)> {
    if at > 0 && mark(&words[at - 1]) == ' ' && words[at].start_us - words[at - 1].end_us < PAUSE_US {
        return None;
    }
    let count = |i: usize| -> Option<usize> {
        let word = plain(&words.get(i)?.text);
        let named = COUNT.iter().position(|n| *n == word).map(|n| n + 1);
        named.or_else(|| word.parse().ok()).filter(|n| (1..=20).contains(n) && mark(&words[i]) != ' ')
    };
    let first = plain(&words[at].text);
    if ["number", "step", "tip", "part", "reason", "rule", "point"].contains(&first.as_str())
        && let Some(n) = count(at + 1)
    {
        return Some((n, at + 2));
    }
    let named = [["first", "firstly"], ["second", "secondly"], ["third", "thirdly"], ["fourth", "fourthly"]];
    if mark(&words[at]) == ','
        && let Some(n) = named.iter().position(|names| names.contains(&first.as_str()))
    {
        return Some((n + 1, at + 1));
    }
    let counts_on = last > 0 && (at == 0 || ends_sentence(&words[at - 1]));
    count(at).filter(|n| counts_on && *n == last + 1).map(|n| (n, at + 1))
}

/// A step: its number, its first word, the words that name it.
#[derive(Clone, Debug, PartialEq)]
struct StepAt {
    number: usize,
    at: usize,
    from: usize,
    to: usize,
}

/// The steps of the video, in order: 1, 2, 3 and so on. A number said out of order is no step.
fn steps(words: &[Word]) -> Vec<StepAt> {
    let mut found: Vec<StepAt> = Vec::new();
    for at in 0..words.len() {
        let last = found.last().map_or(0, |step| step.number);
        let Some((number, next)) = ordinal(words, at, last) else { continue };
        if number != last + 1 {
            continue;
        }
        if let Some((from, to)) = name(words, next) {
            found.push(StepAt { number, at, from, to });
        }
    }
    if found.len() > 1 { found } else { Vec::new() }
}

/// The words that name what starts at `at`: "they believe in their garden" is "believe in their garden".
fn name(words: &[Word], at: usize) -> Option<(usize, usize)> {
    let mut to = (at..words.len()).find(|&i| mark(&words[i]) != ' ').or_else(|| words.len().checked_sub(1))?;
    let mut from = at;
    let lead = |i: usize| {
        let word = plain(&words[i].text);
        [
            "they", "you", "we", "i", "it's", "is", "want", "need", "have", "has", "to", "the", "a", "an", "and",
            "then", "you're", "your", "just",
        ]
        .contains(&word.as_str())
    };
    while from < to && lead(from) {
        from += 1;
    }
    if to + 1 - from > 5 {
        let join = (from + 2..=to).find(|&i| JOINS.contains(&plain(&words[i].text).as_str()));
        to = join.map_or(to, |i| i - 1);
        if to + 1 - from > 6 {
            to = from + 4;
        }
        while to > from && is_small(&words[to]) {
            to -= 1;
        }
    }
    (from < words.len() && !(from == to && is_small(&words[from]))).then_some((from, to))
}

/// The things of a list within `from..=to`: at least three short ones between commas.
fn listed(words: &[Word], from: usize, to: usize) -> Vec<(usize, usize)> {
    let mut pieces = Vec::new();
    let mut start = from;
    for (i, word) in words.iter().enumerate().take(to + 1).skip(from) {
        if mark(word) != ' ' || i == to {
            pieces.push((start, i));
            start = i + 1;
        }
    }
    let mut best: Vec<(usize, usize)> = Vec::new();
    let mut run: Vec<(usize, usize)> = Vec::new();
    for (n, (from, to)) in pieces.iter().copied().enumerate() {
        let mut start = from;
        while start < to && ["and", "or", "then", "but"].contains(&plain(&words[start].text).as_str()) {
            start += 1;
        }
        // "We have a small pond, …": the list begins after the verb.
        if run.is_empty() {
            let verb = (start..to.min(start + 3)).find(|&i| {
                ["have", "need", "want", "with", "sell", "like", "are", "got", "is"]
                    .contains(&plain(&words[i].text).as_str())
            });
            start = verb.map_or(start, |verb| verb + 1);
        }
        let short = to + 1 - start <= 5
            && !DAYS.contains(&plain(&words[start].text).as_str())
            && (start..=to).any(|i| !is_small(&words[i]));
        let known = run.iter().any(|(a, b)| text(&words[*a..=*b]) == text(&words[start..=to]));
        if short && !known {
            run.push((start, to));
        }
        if !short || known || n + 1 == pieces.len() {
            if run.len() > best.len() {
                best = std::mem::take(&mut run);
            }
            run.clear();
            if short && known {
                run.push((start, to));
            }
        }
    }
    if (3..=6).contains(&best.len()) { best } else { Vec::new() }
}

/// The first number worth a card within `from..=to`, and the words that say it.
fn amount(words: &[Word], from: usize, to: usize) -> Option<(Amount, usize, usize)> {
    (from..=to).find_map(|at| {
        let before = at.checked_sub(1).map(|i| plain(&words[i].text)).unwrap_or_default();
        const NAMES: [&str; 20] = [
            "number",
            "step",
            "day",
            "part",
            "tip",
            "top",
            "in",
            "january",
            "february",
            "march",
            "april",
            "may",
            "june",
            "july",
            "august",
            "september",
            "october",
            "november",
            "december",
            "since",
        ];
        let mut amount = parse(&words[at].text)?;
        let mut last = at;
        if let Some(next) = words.get(at + 1).filter(|_| at < to && mark(&words[at]) == ' ') {
            let more = match plain(&next.text).as_str() {
                "percent" => "%",
                "thousand" => "K",
                "million" => "M",
                "billion" => "B",
                "grand" => "K",
                _ => "",
            };
            if !more.is_empty() && amount.suffix.is_empty() {
                amount.suffix = more.into();
                last += 1;
            }
        }
        let bare = amount.prefix.is_empty() && amount.suffix.is_empty();
        let year = bare && !words[at].text.contains(',') && (1900.0..2100.0).contains(&amount.value);
        let fits = !year && !(bare && (amount.value < 10.0 || NAMES.contains(&before.as_str())));
        fits.then_some((amount, at, last))
    })
}

fn parse(word: &str) -> Option<Amount> {
    let word = word.trim_end_matches(['.', ',', '?', '!', ';', ':']).trim_start_matches(['(', '"']);
    let prefix: String = word.chars().take_while(|c| "$\u{a3}\u{20ac}".contains(*c)).collect();
    let rest = &word[prefix.len()..];
    let digits: String = rest.chars().take_while(|c| c.is_ascii_digit() || ".,".contains(*c)).collect();
    let suffix = &rest[digits.len()..];
    let known = ["", "%", "+", "x", "X", "k", "K", "m", "M", "b", "B"];
    if !digits.starts_with(|c: char| c.is_ascii_digit()) || !known.contains(&suffix) {
        return None;
    }
    let number = digits.replace(',', "");
    let decimals = number.split_once('.').map_or(0, |(_, after)| after.len());
    let value: f64 = number.parse().ok()?;
    (value < 1e12 && decimals <= 3).then(|| Amount {
        prefix,
        value,
        decimals,
        suffix: suffix.to_uppercase().replace('X', "x"),
    })
}

/// What a number counts: the few words after it.
fn counted(words: &[Word], at: usize, to: usize) -> String {
    let mut last = at;
    while last < to && last < at + 4 && mark(&words[last]) == ' ' {
        let next = plain(&words[last + 1].text);
        if last > at && (JOINS.contains(&next.as_str()) || ["you", "i", "they", "we", "for"].contains(&next.as_str())) {
            break;
        }
        last += 1;
    }
    while last > at && is_small(&words[last]) {
        last -= 1;
    }
    if last == at { String::new() } else { text(&words[at + 1..=last]) }
}

/// What not to do within `from..=to`: the word that says no, and what it says no to.
fn negated(words: &[Word], from: usize, to: usize) -> Option<(&'static str, usize, usize)> {
    (from..to).find_map(|at| {
        let tag = match plain(&words[at].text).as_str() {
            "don't" | "dont" | "never" if at == from || mark(&words[at - 1]) != ' ' || is_small(&words[at - 1]) => {
                let own =
                    at == from || ["so", "and", "but", "please", "just"].contains(&plain(&words[at - 1].text).as_str());
                if !own {
                    return None;
                }
                if plain(&words[at].text) == "never" { "Never" } else { "Don't" }
            }
            "not" | "isn't" | "aren't" => "Not",
            "stop" if at == from => "Stop",
            _ => return None,
        };
        let next = plain(&words[at + 1].text);
        let mut end = (at + 1..=to).find(|&i| mark(&words[i]) != ' ').unwrap_or(to);
        if let Some(join) =
            (at + 3..=end).find(|&i| ["and", "but", "because", "so"].contains(&plain(&words[i].text).as_str()))
        {
            end = join - 1;
        }
        let more = ["only", "just", "even", "really", "sure", "to", "that", "forget", "worry", "actually"];
        // "It is never so simple as …" says nothing by itself.
        while end > at && mark(&words[end]) == ' ' && is_small(&words[end]) {
            end -= 1;
        }
        let enough = end >= at + 3 && end <= at + 9 && !more.contains(&next.as_str());
        (enough && (at + 1..=end).any(|i| !is_small(&words[i]))).then_some((tag, at + 1, end))
    })
}

/// The words that matter most within `from..=to`, one to three next to each other.
fn keys(words: &[Word], from: usize, to: usize) -> Vec<usize> {
    let weight = |i: usize| -> f64 {
        let word = &words[i];
        if is_small(word) {
            return 0.0;
        }
        let plain = plain(&word.text);
        let first = i == 0 || ends_sentence(&words[i - 1]);
        let named = !first && word.text.starts_with(char::is_uppercase);
        let mut weight = 1.0 + plain.chars().count().min(11) as f64 / 11.0;
        if plain.contains(|c: char| c.is_ascii_digit()) || named {
            weight += 1.2;
        }
        if DRAWINGS.iter().any(|d| d.words.contains(&plain.as_str())) {
            weight += 0.7;
        }
        // What a sentence ends on is usually what it is about.
        if i == to || mark(word) != ' ' { weight + 0.4 } else { weight }
    };
    let Some(top) = (from..=to).max_by(|a, b| weight(*a).total_cmp(&weight(*b))).filter(|i| weight(*i) > 0.0) else {
        return Vec::new();
    };
    let (mut first, mut last) = (top, top);
    while first > from && last - first < 2 && weight(first - 1) >= 1.3 && mark(&words[first - 1]) == ' ' {
        first -= 1;
    }
    if last < to && last - first < 2 && weight(last + 1) >= 1.3 && mark(&words[last]) == ' ' {
        last += 1;
    }
    (first..=last).collect()
}

/// The first word within `from..=to` there is a drawing for.
fn drawn(words: &[Word], from: usize, to: usize) -> Option<(&'static Drawing, usize)> {
    (from..=to).find_map(|i| {
        let word = plain(&words[i].text);
        DRAWINGS.iter().find(|drawing| drawing.words.contains(&word.as_str())).map(|drawing| (drawing, i))
    })
}

/// Whether a "don't" or "never" earlier in this part of the sentence turns around what is said from `at` on: "They
/// never cut back roses and feed them in winter". Alone it would say the opposite.
fn turned(words: &[Word], at: usize) -> bool {
    let before = words[..at].iter().rev().take_while(|word| mark(word) == ' ');
    before
        .map(|word| plain(&word.text))
        .any(|word| ["not", "never", "no", "nobody"].contains(&word.as_str()) || word.ends_with("n't"))
}

/// The last word of `from..=to` before the start of a next sentence or the scrap after a comma.
fn end_of(words: &[Word], from: usize, to: usize) -> usize {
    let last = |ends: fn(&Word) -> bool| (from + 2..to).rev().find(|&i| ends(&words[i]));
    // "… a fresh coat. Tuesday," is "… a fresh coat."
    if let Some(done) = last(ends_sentence).filter(|i| to - i <= 2 && !ends_sentence(&words[to])) {
        return done;
    }
    if mark(&words[to]) != ' ' {
        return to;
    }
    last(ends_sentence).or_else(|| last(|word| mark(word) != ' ').filter(|i| to - i <= 2)).unwrap_or(to)
}

/// Words that hang on the one before them: "a book | that gives you advice", "the ones | who water early".
const HANGS: [&str; 6] = ["that", "which", "who", "whose", "where", "than"];

/// Words that go on with a part of a sentence, so nothing starts with them unless there is a comma before.
#[rustfmt::skip]
const GOES_ON: [&str; 27] = ["when", "if", "while", "until", "is", "are", "was", "were", "be", "am", "to", "of", "for", "with", "in",
    "on", "at", "from", "by", "as", "into", "about", "has", "will", "would", "can", "or"];

/// Whether a card can begin with this word: a sentence or a part of one does. After any other cut, or with a word that
/// hangs on the one before, it reads like a scrap.
fn begins(words: &[Word], at: usize) -> bool {
    let word = plain(&words[at].text);
    let word = word.as_str();
    let small = words[at].text.starts_with(char::is_lowercase);
    // Speech recognition sometimes puts a full stop before an "is": "The shop on the corner. is …".
    if at == 0 || ends_sentence(&words[at - 1]) && !(small && ["is", "are", "was", "were"].contains(&word)) {
        return true;
    }
    let parted = mark(&words[at - 1]) != ' ';
    let joined = ["and", "but", "because", "so", "or"].contains(&word);
    let paused = words[at].start_us - words[at - 1].end_us > PAUSE_US;
    if ["is", "are", "was", "were", "am", "of"].contains(&word) {
        return false;
    }
    !HANGS.contains(&word) && (parted || joined || paused && !GOES_ON.contains(&word))
}

/// Whether a card reads as something from this word on: not "or that keeps the wind out".
fn opens(words: &[Word], at: usize) -> bool {
    let hangs = words.get(at + 1).is_some_and(|word| HANGS.contains(&plain(&word.text).as_str()));
    let joined = ["and", "but", "because", "so", "or"].contains(&plain(&words[at].text).as_str());
    begins(words, at) && (begins_sentence(words, at) || !(joined && hangs))
}

/// Whether a card can end with this word: not when the next one hangs on it, nor when it leads to the next.
fn ends(words: &[Word], at: usize) -> bool {
    if mark(&words[at]) != ' ' || at + 1 == words.len() {
        return true;
    }
    let (word, next) = (plain(&words[at].text), plain(&words[at + 1].text));
    let paused = words[at + 1].start_us - words[at].end_us > PAUSE_US;
    let joined = JOINS.contains(&next.as_str());
    let leads = JOINS.contains(&word.as_str()) || HOLDS.contains(&word.as_str());
    (paused || joined) && !leads && !HANGS.contains(&next.as_str())
}

/// The last word a card shows of `from..=to`: where a part of the sentence ends, or else without small words that
/// nothing ends with, as in "… gardeners stick to".
fn whole(words: &[Word], from: usize, to: usize) -> usize {
    let end = end_of(words, from, to);
    if let Some(end) = (from + 2..=end).rev().find(|&i| ends(words, i)) {
        return end;
    }
    (from + 2..=end).rev().find(|&i| !is_small(&words[i])).unwrap_or(end)
}

/// Words that hold others together: "spend time on their roses", "time to make tea".
#[rustfmt::skip]
const HOLDS: [&str; 26] = ["a", "an", "the", "of", "in", "on", "to", "for", "from", "with", "your", "their", "my", "our", "his",
    "her", "its", "into", "about", "at", "by", "make", "get", "every", "more", "no"];

/// What a drawing is called: the clause its word is in, when that is short, or else the words that lead up to it.
/// "They care for their garden" is "care for their garden".
fn named(words: &[Word], at: usize, from: usize, to: usize) -> (usize, usize) {
    let joins = |i: usize| {
        JOINS.contains(&plain(&words[i].text).as_str()) && !["who", "where"].contains(&plain(&words[i].text).as_str())
    };
    let (mut first, mut last) = (at, at);
    while first > from && mark(&words[first - 1]) == ' ' && !joins(first - 1) {
        first -= 1;
    }
    while last < to && mark(&words[last]) == ' ' && !joins(last + 1) {
        last += 1;
    }
    while first < at && is_small(&words[first]) && plain(&words[first].text) != "no" {
        first += 1;
    }
    // "How high the prices are", but not "how you build a shed".
    if first > from && plain(&words[first - 1].text) == "how" {
        first -= 1;
    }
    // "He told me how tall the trees get" is about how tall they get.
    if let Some(how) = (first + 1..at).find(|&i| plain(&words[i].text) == "how") {
        first = how;
    }
    let object = ["you", "me", "us", "them", "it", "him", "her"].contains(&plain(&words[last].text).as_str());
    let kept = ends(words, last) && (object || mark(&words[last]) != ' ');
    while last > at && !kept && is_small(&words[last]) {
        last -= 1;
    }
    // "The rule we follow is" only begins to say something.
    let asks = |i: usize| ["who", "what", "how", "where", "why"].contains(&plain(&words[i].text).as_str());
    let starts =
        |i: usize| ["i", "you", "we", "they", "he", "she", "i've", "you're"].contains(&plain(&words[i].text).as_str());
    let scrap = (first + 1..last).any(|i| starts(i) && !(first..i).any(asks));
    if last - first < 8 && !scrap {
        return (first, last);
    }
    let start = first;
    let (near, last) = around(words, at, from, to);
    let mut first = near;
    // Small words only count when they lead to another that says something.
    for i in (start.max(at.saturating_sub(5))..near).rev() {
        if !is_small(&words[i]) {
            first = i;
        } else if !HOLDS.contains(&plain(&words[i].text).as_str()) {
            break;
        }
    }
    (first, last)
}

/// The word with those around it that belong to it: "taller trees".
fn around(words: &[Word], at: usize, from: usize, to: usize) -> (usize, usize) {
    let (mut first, mut last) = (at, at);
    while first > from && at - first < 2 && !is_small(&words[first - 1]) && mark(&words[first - 1]) == ' ' {
        first -= 1;
    }
    while last < to && last - first < 2 && !is_small(&words[last + 1]) && mark(&words[last]) == ' ' {
        last += 1;
    }
    (first, last)
}

/// What a card of this kind shows for these words, or none if they are nothing for it.
pub fn content(kind: Kind, words: &[Word], from: usize, to: usize) -> Option<Content> {
    if from > to || to >= words.len() {
        return None;
    }
    match kind {
        Kind::Step => {
            let step = steps(words).into_iter().find(|step| (from..=to).contains(&step.at))?;
            Some(Content::Step { text: format!("{}. {}", step.number, text(&words[step.from..=step.to])) })
        }
        Kind::Steps => {
            let steps = steps(words);
            let now = steps.iter().position(|step| (from..=to).contains(&step.at)).filter(|now| *now > 0)?;
            let items = steps[now.saturating_sub(5)..=now].iter();
            // Only a list from the start can be numbered from 1.
            (now < 6).then(|| Content::List {
                items: items
                    .map(|s| Item { text: text(&words[s.from..=s.to]), at: (s.at >= from).then_some(s.from) })
                    .collect(),
            })
        }
        Kind::List => {
            let items = listed(words, from, to);
            let item = |(a, b): &(usize, usize)| Item { text: text(&words[*a..=*b]), at: Some(*a) };
            (!items.is_empty()).then(|| Content::List { items: items.iter().map(item).collect() })
        }
        Kind::Words => {
            // "Or a tool that helps" is "a tool that helps".
            let joined = !begins_sentence(words, from) && ["and", "or"].contains(&plain(&words[from].text).as_str());
            let from = if joined && to > from + 2 { from + 1 } else { from };
            let to = whole(words, from, to);
            let keys = keys(words, from, to);
            (!turned(words, from) && to - from < 14 && !keys.is_empty()).then_some(Content::Words { from, to, keys })
        }
        Kind::Quote => {
            let to = end_of(words, from, to);
            let (mut first, mut last) = sentence(words, from);
            last = last.max(to);
            // A long sentence is shown from this part on, or from a little earlier when this is no place to begin.
            if last - first > 20 {
                first = (first..=from).rev().find(|&i| opens(words, i) && to - i.min(to) <= 18).unwrap_or(from);
                let most = last.min(first + 18);
                last = (first + 6..=most)
                    .rev()
                    .find(|&i| mark(&words[i]) != ' ')
                    .unwrap_or_else(|| whole(words, first, most))
                    .max(to);
            }
            if first > sentence(words, from).0 && ["and", "or"].contains(&plain(&words[first].text).as_str()) {
                first += 1;
            }
            let marked = whole(words, from, to).min(from + PHRASE - 1);
            // All of it marked is nothing marked.
            // Nor is the half of "they don't do this and that" that sounds like they do.
            // A mark on a scrap says no more than its key words do.
            let scrap = !begins(words, from) || !ends(words, marked);
            let most = scrap || turned(words, from) || (marked + 1 - from) * 5 >= (last + 1 - first) * 4;
            let keys = if most { keys(words, from, marked) } else { (from..=marked).collect() };
            let rude = words[first..=last].iter().any(|word| RUDE.contains(&plain(&word.text).as_str()));
            (last - first >= 7 && last - first <= 40 && !rude).then_some(Content::Quote { from: first, to: last, keys })
        }
        Kind::Question => {
            let asked = (from..=to).find(|&i| mark(&words[i]) == '?')?;
            let first = sentence(words, asked).0.max(asked.saturating_sub(11));
            (asked - first >= 2).then(|| Content::Question { from: first, to: asked, keys: keys(words, first, asked) })
        }
        Kind::Number => {
            let (value, at, last) = amount(words, from, to)?;
            // "They never grow 20 roses": the number alone would say the opposite.
            if words[from..at]
                .iter()
                .any(|w| ["not", "never", "no"].contains(&plain(&w.text).as_str()) || plain(&w.text).ends_with("n't"))
            {
                return None;
            }
            let label = counted(words, last, to);
            let bare = value.prefix.is_empty() && value.suffix.is_empty();
            let small = label.split(' ').next().is_none_or(|w| w.is_empty() || SMALL.contains(&plain(w).as_str()));
            (!(bare && small)).then_some(Content::Number { value, label, at })
        }
        Kind::Not => {
            let (tag, first, last) = negated(words, from, to)?;
            Some(Content::Not { tag: tag.into(), text: text(&words[first..=last]), done: last })
        }
        Kind::Drawing => {
            let (drawing, at) = drawn(words, from, to)?;
            let (first, last) = named(words, at, from, to);
            // "Haven't written" is no name for anything.
            if turned(words, first) || plain(&words[first].text).ends_with("n't") {
                return None;
            }
            Some(Content::Drawing { drawing, text: text(&words[first..=last]) })
        }
        Kind::Own => None,
    }
}

/// Every design these words can have, the best first.
pub fn designs(words: &[Word], from: usize, to: usize) -> Vec<Design> {
    const ALL: [Design; 18] = [
        over(Kind::Step),
        full(Kind::Steps),
        full(Kind::Step),
        full(Kind::List),
        over(Kind::List),
        full(Kind::Number),
        over(Kind::Number),
        full(Kind::Not),
        over(Kind::Not),
        full(Kind::Question),
        over(Kind::Question),
        over(Kind::Drawing),
        full(Kind::Drawing),
        full(Kind::Words),
        over(Kind::Words),
        full(Kind::Quote),
        over(Kind::Quote),
        over(Kind::Steps),
    ];
    ALL.into_iter().filter(|design| content(design.kind, words, from, to).is_some()).collect()
}

/// Cuts the talk into phrases a card can hold: at sentences, commas and pauses, and before words like "because".
fn phrases(words: &[Word]) -> Vec<(usize, usize)> {
    let mut found: Vec<(usize, usize)> = Vec::new();
    let mut start = 0;
    while start < words.len() {
        let end = sentence(words, start).1;
        // The places this sentence can be cut after.
        let breaks: Vec<usize> = (start..end)
            .filter(|&i| {
                mark(&words[i]) != ' '
                    || words[i + 1].start_us - words[i].end_us > PAUSE_US
                    || JOINS.contains(&plain(&words[i + 1].text).as_str())
            })
            .collect();
        let mut from = start;
        while end - from >= PHRASE {
            // The last break that leaves neither side a scrap, and that cuts no phrase in two when there is one.
            let near = || breaks.iter().copied().filter(|&i| i >= from + 2 && i < from + PHRASE && end - i >= 2);
            let cut = near().rfind(|&i| ends(words, i) && begins(words, i + 1)).or_else(|| near().next_back());
            // Without one, after a word that says something and before one that does not: "… stick | to one thing".
            let most = (from + PHRASE - 3).min(end - 2);
            let between = |i: &usize| !is_small(&words[*i]) && is_small(&words[i + 1]);
            let cut = cut.or_else(|| (from + 3..=most).rev().find(between)).unwrap_or(most);
            found.push((from, cut));
            from = cut + 1;
        }
        found.push((from, end));
        start = end + 1;
    }
    // "Now." and "That's it." go with what comes next.
    let mut joined: Vec<(usize, usize)> = Vec::new();
    for (from, to) in found {
        match joined.last_mut() {
            Some(last) if last.1 - last.0 < 2 && to - last.0 < PHRASE => last.1 = to,
            _ => joined.push((from, to)),
        }
    }
    joined
}

/// A visual proposed for the words, with how much it wants to be there: 0 is a filler.
struct Wish {
    from: usize,
    to: usize,
    designs: Vec<Design>,
    special: bool,
}

/// The first and last word a visual shows.
fn shown(words: &[Word], visual: &Visual) -> (usize, usize) {
    match content(visual.design.kind, words, visual.from, visual.to) {
        Some(Content::Quote { from, to, .. } | Content::Question { from, to, .. }) => (from, to),
        _ => (visual.from, visual.to),
    }
}

/// Whether two visuals show nearly the same words: a good part of the same sentence, or the same said again.
fn alike(words: &[Word], one: &Visual, other: &Visual) -> bool {
    let (a, b) = (shown(words, one), shown(words, other));
    let both = (a.1.min(b.1) + 1).saturating_sub(a.0.max(b.0));
    if both as f64 >= (a.1 - a.0).min(b.1 - b.0) as f64 * 0.4 && both > 0 {
        return true;
    }
    let telling = |(from, to): (usize, usize)| -> Vec<String> {
        words[from..=to].iter().filter(|word| !is_small(word)).map(|word| plain(&word.text)).collect()
    };
    let (one, other) = (telling(a), telling(b));
    let (few, many) = if one.len() <= other.len() { (one, other) } else { (other, one) };
    let same = few.iter().filter(|word| many.contains(word)).count();
    same > 0 && same as f64 >= few.len() as f64 * 0.6
}

/// The visuals for a video: what the speaker counts, lists, numbers, warns of and asks gets its card, and between
/// those a card or a drawing keeps something new coming every few seconds, with the speaker in between. `room` says
/// whether a design of the words from one to another can be shown as it is meant.
pub fn propose(words: &[Word], duration_us: i64, room: impl Fn(usize, usize, Design) -> bool) -> Vec<Visual> {
    let mut wishes: Vec<Wish> = Vec::new();
    let steps = steps(words);
    let mut taken = vec![false; words.len()];
    for step in &steps {
        let last = step.number == steps.len() && steps.len() > 2;
        let kinds = if last { [full(Kind::Steps), over(Kind::Step)] } else { [over(Kind::Step), full(Kind::Steps)] };
        let mut designs: Vec<Design> = kinds.into();
        designs.push(full(Kind::Step));
        wishes.push(Wish { from: step.at, to: step.to, designs, special: true });
        taken[step.at..=step.to].fill(true);
    }
    let mut start = 0;
    while start < words.len() {
        let end = sentence(words, start).1;
        let items = listed(words, start, end);
        if let (Some(first), Some(last)) = (items.first(), items.last())
            && !taken[first.0..=last.1].contains(&true)
        {
            wishes.push(Wish {
                from: first.0,
                to: last.1,
                designs: vec![full(Kind::List), over(Kind::List)],
                special: true,
            });
            taken[first.0..=last.1].fill(true);
        }
        start = end + 1;
    }
    for (from, to) in phrases(words) {
        // What a step or a list left of the phrase.
        let from = (from..=to).rev().find(|&i| taken[i]).map_or(from, |i| i + 1);
        if from > to || to - from < 2 {
            continue;
        }
        let designs = designs(words, from, to);
        let special = [Kind::Number, Kind::Not, Kind::Question];
        let special = designs.first().is_some_and(|design| special.contains(&design.kind));
        if !designs.is_empty() {
            wishes.push(Wish { from, to, designs, special });
        }
    }
    // A short video has a short opening and goodbye.
    let opening = FIRST_US.min(duration_us / 10);
    let goodbye = LAST_US.min(duration_us / 20);
    // A sentence that began too early can still have a card on its next part.
    for wish in wishes.iter_mut().filter(|wish| words[wish.from].start_us < opening && !wish.special) {
        let later = |i: &usize| words[*i].start_us >= opening && begins(words, *i);
        if let Some(from) = (wish.from..(wish.to + 1).saturating_sub(3)).find(later) {
            wish.from = from;
            wish.designs = designs(words, from, wish.to);
        }
    }
    wishes.retain(|wish| {
        !words[wish.from..=wish.to].iter().any(|word| RUDE.contains(&plain(&word.text).as_str()))
            && words[wish.from].start_us >= opening
    });

    wishes.sort_by_key(|wish| wish.from);

    let mut chosen: Vec<Visual> = Vec::new();
    // Since when something was on screen without a break, and how long the speaker was hidden in all.
    let mut busy_since = 0;
    let mut hidden = 0;
    for (n, wish) in wishes.iter().enumerate() {
        let start = words[wish.from].start_us;
        let end = chosen.last().map_or(0, |last| leaves(words, last.to, duration_us));
        if start < end {
            continue;
        }
        if start - end > 700_000 {
            busy_since = start;
        }
        // The speaker is alone again at the latest after some seconds, unless there is something to count or list.
        if !wish.special && start - busy_since > 4_000_000 {
            continue;
        }
        let mut to = wish.to;
        let next = wishes[n + 1..].iter().find(|next| next.special).map_or(words.len(), |next| next.from);
        while leaves(words, to, duration_us) - start < LEAST_US && to + 1 < next.min(words.len()) {
            to += 1;
        }
        // What would run into the goodbye leaves with an earlier word.
        while !wish.special && to > wish.from + 3 && leaves(words, to, duration_us) > duration_us - goodbye {
            to -= 1;
        }
        let stays = leaves(words, to, duration_us) - start;
        if stays < SHORTEST_US || start + stays > duration_us - goodbye && !wish.special {
            continue;
        }
        let share = (hidden + stays) as f64 / (start + stays) as f64;
        let too_hidden = share > HIDDEN;
        let fits = |design: &&Design| {
            let visual = Visual { from: wish.from, to, design: **design };
            let Some(content) = content(design.kind, words, wish.from, to) else { return false };
            let good = match content {
                // One word under a drawing says too little.
                Content::Drawing { text, .. } => text.contains(' ') && opens(words, wish.from),
                // Neither do "That might be" and "and not just seeds".
                Content::Words { from, to, .. } => {
                    let joined = usize::from(JOINS.contains(&plain(&words[from].text).as_str()));
                    opens(words, wish.from) && ends(words, to) && to + 1 - from >= 4 + joined
                }
                Content::Quote { from, to, .. } => {
                    // Without its "or" it still begins where it can.
                    let cut = from > 0 && ["and", "or"].contains(&plain(&words[from - 1].text).as_str());
                    opens(words, if cut { from - 1 } else { from }) && ends(words, to)
                }
                _ => true,
            };
            let counts = matches!(design.kind, Kind::Step | Kind::Steps);
            let listed = counts || design.kind == Kind::List;
            (listed || wish.special && !(design.full && share > HIDDEN + 0.1) || good && !(design.full && too_hidden))
                && (counts || !chosen.iter().rev().take(4).any(|before| alike(words, before, &visual)))
                && room(wish.from, to, **design)
        };
        let fitting: Vec<&Design> = wish.designs.iter().filter(fits).collect();
        let recent = |design: &Design, back: usize| {
            chosen.iter().rev().take(back).any(|visual| visual.design.kind == design.kind)
        };
        // After a card that hid the speaker one that does not, and the other way round.
        let was_full = chosen.last().is_some_and(|last| last.design.full);
        let turn = |design: &&&Design| design.full != was_full && !(design.full && too_hidden);
        let design = match wish.special {
            // Steps look alike, and the last one shows them all.
            true if fitting.first().is_some_and(|design| matches!(design.kind, Kind::Step | Kind::Steps)) => {
                fitting.first()
            }
            true => fitting.iter().find(turn).or(fitting.first()),
            // Something else than the last two, or at least than the last one.
            false => (0..=2).rev().find_map(|back| {
                let mut others = fitting.iter().filter(|design| !recent(design, back));
                others.clone().find(turn).or_else(|| others.next())
            }),
        };
        if let Some(design) = design {
            if design.full {
                hidden += stays;
            }
            chosen.push(Visual { from: wish.from, to, design: **design });
        }
    }
    chosen
}

/// When a visual that ends with this word leaves: with the next word, or a moment after the last one before a pause.
pub fn leaves(words: &[Word], to: usize, duration_us: i64) -> i64 {
    let end = words[to].end_us;
    words.get(to + 1).map_or(duration_us, |next| next.start_us).clamp(end, end + 450_000).min(duration_us)
}

/// When each visual is on screen, in order. One at a time: it leaves when the next one comes. `busy` are the times
/// that belong to photos: a visual gives way, and one of which less than [`SHORTEST_US`] would be left is not shown.
pub fn schedule(
    visuals: &[(usize, usize)],
    words: &[Word],
    duration_us: i64,
    busy: &[(i64, i64)],
) -> Vec<Option<(i64, i64)>> {
    // Two frames early, as an editor would cut.
    let start = |from: usize| (words[from].start_us - 60_000).max(0);
    let mut order: Vec<usize> = (0..visuals.len()).filter(|&i| visuals[i].0 < words.len()).collect();
    order.sort_by_key(|&i| visuals[i].0);
    let mut shown = vec![None; visuals.len()];
    for (n, &i) in order.iter().enumerate() {
        let (from, to) = visuals[i];
        let mut at = (start(from), leaves(words, to.clamp(from, words.len() - 1), duration_us) - 60_000);
        if at.1 - at.0 < SHORTEST_US {
            at.1 = (at.0 + SHORTEST_US).min(duration_us);
        }
        if let Some(next) = order.get(n + 1) {
            at.1 = at.1.min(start(visuals[*next].0));
        }
        let mut pieces = vec![at];
        for (from, to) in busy {
            pieces = pieces
                .iter()
                .flat_map(|(a, b)| [(*a, (*b).min(*from)), ((*a).max(*to), *b)])
                .filter(|(a, b)| a < b)
                .collect();
            pieces.dedup();
        }
        let whole = pieces.contains(&at);
        let longest = pieces.into_iter().max_by_key(|(a, b)| b - a);
        shown[i] = longest.filter(|(a, b)| b - a >= if whole { 400_000 } else { SHORTEST_US });
    }
    shown
}

/// Like [`schedule`], but what the person placed comes first: what the app suggested gives way to it.
pub fn schedule_chosen(
    visuals: &[(usize, usize)],
    chosen: &[bool],
    words: &[Word],
    duration_us: i64,
    busy: &[(i64, i64)],
) -> Vec<Option<(i64, i64)>> {
    let mut shown = vec![None; visuals.len()];
    let mut busy = busy.to_vec();
    for turn in [true, false] {
        let these: Vec<usize> = (0..visuals.len()).filter(|&i| chosen[i] == turn).collect();
        let on: Vec<(usize, usize)> = these.iter().map(|&i| visuals[i]).collect();
        let times = schedule(&on, words, duration_us, &busy);
        busy.extend(times.iter().flatten());
        for (i, time) in these.into_iter().zip(times) {
            shown[i] = time;
        }
    }
    shown
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// The words of `text`, three a second, with a breath after each sentence.
    pub(crate) fn said(text: &str) -> Vec<Word> {
        let mut at = 0;
        text.split_whitespace()
            .map(|word| {
                let start_us = at;
                at += 330_000;
                let end_us = at;
                if word.ends_with(['.', '?', '!']) {
                    at += 160_000;
                }
                Word { text: word.into(), start_us, end_us, sure: 1.0 }
            })
            .collect()
    }

    fn end(words: &[Word]) -> i64 {
        words.last().unwrap().end_us
    }

    fn show(words: &[Word], visuals: &[Visual]) -> Vec<(Kind, bool, String)> {
        visuals.iter().map(|v| (v.design.kind, v.design.full, text(&words[v.from..=v.to]))).collect()
    }

    const TIPS: &str = "Most people get their garden wrong in the first year. Those with full beds in June have three habits \
        in common. Number one, they feed the soil. Good soil holds water for 48 hours and feeds the \
        roots. Number two, they plan the whole season. They write down what grew, what failed, and what surprised \
        them. Number three, you need to water early. Don't water in the hot afternoon sun. You lose 40% of it before \
        it reaches a single root. So what will you plant first? You only need a pot, a window, and some patience. \
        That is really all there is to it, so go out and start today.";

    #[test]
    fn steps_are_named_in_a_few_words() {
        let words = said(TIPS);
        let named: Vec<String> = steps(&words).iter().map(|s| text(&words[s.from..=s.to])).collect();
        assert_eq!(named, ["Feed the soil", "Plan the whole season", "Water early"]);
        let words =
            said("Step one, raking the dry leaves. It is easy. Number two, captions. Fine. Four, no. Three, music.");
        let named: Vec<(usize, String)> =
            steps(&words).iter().map(|s| (s.number, text(&words[s.from..=s.to]))).collect();
        assert_eq!(named, [(1, "Raking the dry leaves".into()), (2, "Captions".into()), (3, "Music".into())]);
        // One number is no count, and "the number one seat" is no step.
        assert!(steps(&said("Number one, listen to me now.")).is_empty());
        assert!(steps(&said("She said the number one seat is taken. The number two spot, too.")).is_empty());
    }

    #[test]
    fn numbers_are_read_as_they_are_written() {
        let number = |text: &str| {
            let words = said(text);
            match content(Kind::Number, &words, 0, words.len() - 1) {
                Some(Content::Number { value, label, .. }) => {
                    Some(format!("{}{:.*}{} {label}", value.prefix, value.decimals, value.value, value.suffix))
                }
                _ => None,
            }
        };
        assert_eq!(number("We planted over 5,000 gardens and more").unwrap(), "5000 Gardens");
        assert_eq!(number("It is a $3.2 billion market.").unwrap(), "$3.2B Market");
        assert_eq!(number("sending 600K letters a day for shops").unwrap(), "600K Letters a day");
        assert_eq!(number("You lose 40 percent of it").unwrap().trim(), "40%");
        for nothing in
            ["It is 2026 now", "near the top 10 up there", "grow from B1 to B2", "Step 12, go", "all of 5 things"]
        {
            assert_eq!(number(nothing), None, "{nothing}");
        }
    }

    #[test]
    fn lists_come_item_by_item() {
        let items = |text: &str| {
            let words = said(text);
            match content(Kind::List, &words, 0, words.len() - 1) {
                Some(Content::List { items }) => items.into_iter().map(|item| item.text).collect(),
                _ => Vec::new(),
            }
        };
        assert_eq!(
            items("Rake the dry leaves, trim the hedge, feed the hens, and lock the gate."),
            ["Rake the dry leaves", "Trim the hedge", "Feed the hens", "Lock the gate"]
        );
        assert_eq!(
            items("I have my own shed, my own pond, my own hens."),
            ["My own shed", "My own pond", "My own hens"]
        );
        assert!(items("So, now, here we go, I guess.").is_empty());
        assert!(items("Yes, no, and that is that for today my friends.").is_empty());
    }

    #[test]
    fn a_warning_is_struck_out_but_not_a_not_only() {
        let not = |text: &str| {
            let words = said(text);
            match content(Kind::Not, &words, 0, words.len() - 1) {
                Some(Content::Not { tag, text, .. }) => Some((tag, text)),
                _ => None,
            }
        };
        let said = |tag: &str, text: &str| Some((tag.to_owned(), text.to_owned()));
        assert_eq!(not("Don't dig in the frozen ground."), said("Don't", "Dig in the frozen ground"));
        assert_eq!(not("A hedge is not a proper fence."), said("Not", "A proper fence"));
        assert_eq!(not("Mind the roots and not just the leaves."), None);
        assert_eq!(not("I don't know him."), None);
    }

    #[test]
    fn something_new_comes_every_few_seconds() {
        let words = said(TIPS);
        let visuals = propose(&words, end(&words), |_, _, _| true);
        let shown = show(&words, &visuals);
        let kinds: Vec<Kind> = visuals.iter().map(|v| v.design.kind).collect();
        for kind in [Kind::Step, Kind::Steps, Kind::Number, Kind::Not, Kind::Question, Kind::List] {
            assert!(kinds.contains(&kind), "{kind:?} is missing: {shown:#?}");
        }
        assert!(words[visuals[0].from].start_us >= FIRST_US, "{shown:#?}");
        let times: Vec<(usize, usize)> = visuals.iter().map(|v| (v.from, v.to)).collect();
        let times: Vec<(i64, i64)> = schedule(&times, &words, end(&words), &[]).into_iter().flatten().collect();
        assert_eq!(times.len(), visuals.len());
        for pair in times.windows(2) {
            assert!(pair[0].1 <= pair[1].0, "{times:?}");
            assert!(pair[1].0 - pair[0].1 < 6_000_000, "nothing for long: {times:?} {shown:#?}");
        }
        assert!(times.iter().all(|(a, b)| b - a >= SHORTEST_US && b - a < 8_000_000), "{times:?}");
        let covered: i64 = times.iter().map(|(a, b)| b - a).sum();
        let share = covered as f64 / end(&words) as f64;
        assert!((0.4..0.85).contains(&share), "{share}: {shown:#?}");
        for pair in visuals.windows(2) {
            assert!(pair[0].design != pair[1].design, "{shown:#?}");
        }
        // Without room above the head everything fills the screen.
        assert!(propose(&words, end(&words), |_, _, design| design.full).iter().all(|v| v.design.full));
    }

    #[test]
    fn a_drawing_is_called_what_is_said_of_it() {
        let called = |text: &str| {
            let words = said(text);
            match content(Kind::Drawing, &words, 0, words.len() - 1) {
                Some(Content::Drawing { text, .. }) => text,
                _ => String::new(),
            }
        };
        assert_eq!(called("They spend Sundays on their photos."), "Spend Sundays on their photos");
        assert_eq!(
            called("They ask how the old growers got such results and they try it."),
            "How the old growers got such results"
        );
        assert_eq!(called("Nobody asks where the seeds went."), "Nobody asks where the seeds went");
        assert_eq!(
            called("The gardener next door slowly builds up a good relationship with every single neighbour."),
            "Good relationship"
        );
        assert_eq!(
            called("He told me how high the prices climb in spring sales."),
            "How high the prices climb in spring sales"
        );
        assert_eq!(called("They never dig in winter and buy a new spade each spring."), "");
        assert_eq!(called("Then the lesson we should all take home is to wait."), "Lesson");
    }

    #[test]
    fn nothing_is_shown_twice() {
        let words = said(
            "This is only the start of it all. Borrow a wheelbarrow with a soft tyre, a rake that reaches under \
             hedges or a fork that turns heavy clay into fine crumbs. Then it rains for days on end over here. Heavy \
             clay turns into fine crumbs with a fork. And that is all there is to say about it, so go out now.",
        );
        for room in [true, false] {
            let visuals = propose(&words, end(&words), |_, _, design| design.full || room);
            assert!(visuals.len() > 2, "{:?}", show(&words, &visuals));
            for (n, one) in visuals.iter().enumerate() {
                for other in &visuals[n + 1..] {
                    assert!(!alike(&words, one, other), "{:?}", show(&words, &visuals));
                }
            }
        }
        let words = said("Borrow a big wheelbarrow with a soft tyre, a rake that reaches under old hedges.");
        let quote = Visual { from: 0, to: 6, design: full(Kind::Words) };
        let whole = Visual { from: 7, to: 13, design: full(Kind::Quote) };
        assert!(alike(&words, &quote, &whole), "the quote shows all of the sentence");
    }

    #[test]
    fn the_speaker_is_seen_for_half_of_the_video() {
        let words = said(&TIPS.repeat(2));
        let long = end(&words);
        let hidden = |room: bool| {
            let visuals = propose(&words, long, |_, _, design| design.full || room);
            let on: Vec<(usize, usize)> = visuals.iter().map(|v| (v.from, v.to)).collect();
            let times = schedule(&on, &words, long, &[]).into_iter().flatten();
            let full: i64 = times.zip(&visuals).filter(|(_, v)| v.design.full).map(|((a, b), _)| b - a).sum();
            full as f64 / long as f64
        };
        // Without any room for a card beside the speaker. What is counted and listed always shows.
        assert!(hidden(false) < 0.62, "{}", hidden(false));
        assert!(hidden(true) < 0.5, "{}", hidden(true));
    }

    #[test]
    fn a_short_clip_gets_more_than_one() {
        let words = said(
            "The forecast says the rain comes in from the west, or the wind picks up a lot, and you \
            then have to put every pot inside before the night.",
        );
        assert!(end(&words) < 11_000_000);
        let visuals = propose(&words, end(&words), |_, _, _| true);
        assert!(visuals.len() >= 2, "{:?}", show(&words, &visuals));
    }

    #[test]
    fn a_card_is_no_scrap_of_a_sentence() {
        let words = said(
            "They dig here often. That might be. Nearly every prize grower I met keeps to a single kind of rose. \
            Nobody there fills a small bed with ten sorts and expects a tidy show by August. That is it.",
        );
        for visual in propose(&words, end(&words), |_, _, design| design.full) {
            if let Some(Content::Words { from, to, .. }) = content(visual.design.kind, &words, visual.from, visual.to) {
                assert!(begins(&words, from) && ends(&words, to) && to - from >= 3, "{}", text(&words[from..=to]));
            }
        }
    }

    #[test]
    fn no_card_is_cut_out_of_a_phrase() {
        let words = said(
            "Rent a small greenhouse with glass walls, a guide that shows you mistakes or a hose that makes your watering a lot less work.",
        );
        let at = |word: &str, nth: usize| words.iter().enumerate().filter(|(_, w)| w.text == word).nth(nth).unwrap().0;
        // Not "that shows you mistakes or a hose".
        for nth in [0, 1] {
            assert!(!begins(&words, at("that", nth)) && !ends(&words, at("that", nth) - 1));
        }
        assert!(begins(&words, at("a", 1)) && ends(&words, at("mistakes", 0)) && begins(&words, at("or", 0)));
        let cut: Vec<String> = phrases(&words).iter().map(|(a, b)| text(&words[*a..=*b])).collect();
        assert_eq!(
            cut,
            [
                "Rent a small greenhouse with glass walls",
                "A guide that shows you mistakes",
                "Or a hose that makes your watering a lot less work"
            ]
        );
        let late = said("The gate got a fresh coat. Tuesday, is when the paint should dry.");
        assert_eq!(end_of(&late, 0, 6), 5);
        assert!(!begins(&late, 7), "is when");
        let both = said("We like walls that keep the wind out or that hold the warmth.");
        assert!(begins(&both, 8) && !opens(&both, 8), "or that hold the warmth");
        // The "or" stays with the speaker.
        let (from, to) = (at("or", 0), words.len() - 1);
        let Some(Content::Words { from: first, .. }) = content(Kind::Words, &words, from, to) else { panic!() };
        assert_eq!(first, from + 1);

        let talks = [
            TIPS,
            "Rent a small greenhouse with glass walls, a guide that shows you mistakes or a hose that makes your \
             watering a lot less work. The people who stop at our fence say that it looks like a park which nobody \
             has to weed. It is a place where the whole street comes to sit when the evenings get long and warm. We \
             built it for less than a used car would cost you and it took us three weekends in the rain.",
            "He wants to have a bench that stands in the sun for most of the day because the wall that we painted \
             last year keeps the wind out. Ask the ones who planted early what they would do again. They say the \
             beds that get the most light are the ones that need you the least once the roots are deep enough.",
        ];
        for talk in talks {
            let words = said(talk);
            for room in [true, false] {
                for visual in propose(&words, end(&words), |_, _, design| design.full || room) {
                    let card = content(visual.design.kind, &words, visual.from, visual.to);
                    let (from, to) = match card {
                        Some(Content::Words { to, .. }) => (visual.from, to),
                        Some(Content::Quote { from, to, .. }) => (from, to),
                        _ => continue,
                    };
                    let shown = text(&words[from..=to]);
                    assert!(
                        from == 0
                            || ends_sentence(&words[from - 1])
                            || !HANGS.contains(&plain(&words[from].text).as_str()),
                        "{shown}"
                    );
                    let next = words.get(to + 1).map(|word| plain(&word.text)).unwrap_or_default();
                    assert!(mark(&words[to]) != ' ' || !HANGS.contains(&next.as_str()), "{shown} | {next}");
                    assert!(mark(&words[to]) != ' ' || !HOLDS.contains(&plain(&words[to].text).as_str()), "{shown}");
                }
            }
        }
    }

    #[test]
    fn every_proposal_has_something_to_show() {
        for text in [
            TIPS,
            "Hi.",
            "So yes. What the fuck is this? I love my new shit camera a lot, my friends.",
            "a b c d e f g h i j k l m n o p q r s t u v w x y z",
        ] {
            let words = said(text);
            for visual in propose(&words, end(&words), |_, _, _| true) {
                assert!(content(visual.design.kind, &words, visual.from, visual.to).is_some(), "{visual:?}");
                let rude = |w: &Word| RUDE.contains(&plain(&w.text).as_str());
                assert!(!words[visual.from..=visual.to].iter().any(rude));
            }
            for (from, to) in phrases(&words) {
                assert!(from <= to && to - from <= PHRASE);
            }
        }
        assert!(propose(&[], 0, |_, _, _| true).is_empty());
    }

    #[test]
    fn visuals_give_way_to_photos_and_to_the_next_one() {
        let words = said(&"word ".repeat(40));
        let long = end(&words);
        let all = schedule(&[(0, 8), (4, 12), (20, 29)], &words, long, &[]);
        assert_eq!(all[0].unwrap().1, all[1].unwrap().0);
        let photo = (words[24].start_us, long);
        let all = schedule(&[(0, 8), (20, 29)], &words, long, &[photo]);
        assert_eq!(all[1].unwrap().1, photo.0);
        assert_eq!(schedule(&[(20, 29)], &words, long, &[(words[21].start_us, long)]), [None]);
        assert_eq!(schedule(&[(70, 90)], &words, long, &[]), [None]);
    }

    #[test]
    fn what_the_person_placed_comes_before_what_the_app_suggested() {
        let words = said(&"word ".repeat(40));
        let long = end(&words);
        let alone = schedule(&[(4, 12)], &words, long, &[]);
        let all = schedule_chosen(&[(2, 7), (4, 12), (6, 9)], &[false, true, false], &words, long, &[]);
        assert_eq!(all[1], alone[0]);
        let (start, stop) = all[1].unwrap();
        assert!(all[0].is_none_or(|(_, b)| b <= start), "{all:?}");
        assert!(all[2].is_none_or(|(a, _)| a >= stop), "{all:?}");
        let none = [false; 3];
        let on = [(0, 8), (4, 12), (20, 29)];
        assert_eq!(schedule_chosen(&on, &none, &words, long, &[]), schedule(&on, &words, long, &[]));
    }
}
