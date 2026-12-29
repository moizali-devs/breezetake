//! What the B-roll cards look like. A card is a scene for the engine's motion graphics; its sizes here are for a
//! picture 1080 pixels on its short side, as in `look.rs`. Cards cut in and out; what moves is inside them.
use serde_json::{Value, json};

use crate::Word;
use crate::broll::{Content, Item};
use crate::look::Canvas;

/// Behind a card that fills the screen.
pub const DARK: &str = "#111216";
/// The least height a card over the speaker's head needs, in pixels of a picture 1080 on its short side.
pub const SMALLEST: f64 = 118.0;
const PAPER: &str = "#F8F7F0";
const INK: &str = "#111216";
const YELLOW: &str = "#FFD60A";
const RED: &str = "#E5383B";
const GREY: &str = "#8E8F96";
const WHITE: &str = "#FFFFFF";

// Advance widths of the printable ASCII characters in thousandths of the font size, from Montserrat.
#[rustfmt::skip]
const SEMIBOLD: [u16; 95] = [276,278,413,711,629,860,706,220,347,348,416,590,244,385,244,371,673,381,582,582,679,584,627,608,652,627,244,244,590,590,590,581,1034,749,761,718,826,670,637,772,810,319,527,729,599,955,810,842,726,842,731,629,602,789,729,1144,693,661,663,350,371,350,591,500,600,607,686,581,687,622,369,694,685,289,295,635,289,1053,685,645,686,686,420,515,424,681,578,919,573,578,532,370,303,370,590];
#[rustfmt::skip]
const BOLD: [u16; 95] = [283,289,437,720,638,877,728,230,357,358,434,599,262,386,262,392,679,392,590,592,689,595,637,620,660,637,262,262,599,599,599,589,1035,766,765,724,826,671,639,771,808,328,541,740,604,955,808,844,732,844,735,638,618,788,746,1163,714,676,671,368,392,368,600,500,600,617,690,591,692,631,387,700,691,301,307,655,301,1049,691,655,690,690,431,531,435,687,598,937,595,598,543,391,309,391,599];

fn width(text: &str, size: f64, weight: u16) -> f64 {
    let table = if weight <= 600 { &SEMIBOLD } else { &BOLD };
    let wide = |c: char| match c as usize {
        32..=126 => f64::from(table[c as usize - 32]),
        0..0x2190 => 650.0,
        _ => 1250.0,
    };
    text.chars().map(wide).sum::<f64>() * size / 1000.0
}

/// Lines of at most `line`, as even as they can be: for each line the pieces of `words` in it.
fn wrap(words: &[&str], size: f64, weight: u16, line: f64) -> Vec<std::ops::Range<usize>> {
    let break_at = |line: f64| {
        let mut lines: Vec<std::ops::Range<usize>> = Vec::new();
        let mut long = 0.0;
        for (i, word) in words.iter().enumerate() {
            let more = width(word, size, weight);
            match lines.last_mut() {
                Some(last) if long + width(" ", size, weight) + more <= line => {
                    last.end = i + 1;
                    long += width(" ", size, weight) + more;
                }
                _ => {
                    lines.push(i..i + 1);
                    long = more;
                }
            }
        }
        lines
    };
    let fewest = break_at(line).len();
    let mut narrow = line;
    while narrow > line * 0.4 && break_at(narrow - 10.0).len() <= fewest {
        narrow -= 10.0;
    }
    break_at(narrow)
}

/// The largest of `sizes` at which `words` take no more lines than it allows and none is too long, with its lines.
fn fit(words: &[&str], sizes: &[(f64, usize)], weight: u16, line: f64) -> (f64, Vec<std::ops::Range<usize>>) {
    let mut found = (sizes[0].0, Vec::new());
    for (size, most) in sizes {
        let lines = wrap(words, *size, weight, line);
        let widest = words.iter().map(|word| width(word, *size, weight)).fold(0.0, f64::max);
        let fits = lines.len() <= *most && widest <= line;
        found = (*size, lines);
        if fits {
            break;
        }
    }
    found
}

/// The part of the picture a card may use, as shares of its height.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Zone {
    pub top: f64,
    pub bottom: f64,
    /// A card over the talk is at the bottom of it, right above the captions, and not at the top.
    pub low: bool,
    /// Little room: smaller letters.
    pub tight: bool,
}

/// Phone-shaped as the engine sees it: it draws graphics a quarter larger there, and in the part apps leave free.
fn vertical(canvas: Canvas) -> bool {
    canvas.height as f64 >= canvas.width as f64 * 1.7
}

/// How high a node is, in units of the engine: a line of text is as high as its capitals.
fn tall(node: &Value) -> f64 {
    let number = |key: &str| node[key].as_f64();
    let below = |key: &str| node[key].as_array().into_iter().flatten().map(tall);
    let inside = match node["type"].as_str() {
        Some("text" | "number") => number("size").unwrap_or(0.0) * 0.7,
        Some("stack") => {
            let gaps = below("children").count().saturating_sub(1) as f64 * number("gap").unwrap_or(0.0);
            below("children").sum::<f64>() + gaps
        }
        // A line through a text is as high as the text.
        Some("path") if node["on"].is_string() => 0.0,
        _ => below("children").fold(0.0, f64::max),
    };
    number("h").unwrap_or(inside + 2.0 * node["padding"][0].as_f64().unwrap_or(0.0))
}

/// How high a card over the talk is, in pixels of a picture 1080 on its short side.
pub fn height(content: &Content, words: &[Word], canvas: Canvas, tight: bool) -> f64 {
    let card = Card { words, start_us: 0, seconds: 3.0, unit: 1.0, tight };
    let line = if vertical(canvas) { 720.0 } else { over_line(canvas) };
    tall(&card.node(content, false, line).0)
}

/// The width of a card over the talk of a picture that is no phone's.
fn over_line(canvas: Canvas) -> f64 {
    (canvas.width as f64 / canvas.unit() * 0.86).min(1000.0)
}

/// Builds the nodes of one card.
struct Card<'a> {
    words: &'a [Word],
    start_us: i64,
    seconds: f64,
    /// Pixels of a 1080-wide picture per unit of the engine.
    unit: f64,
    /// With small letters, for little room over the talk.
    tight: bool,
}

impl Card<'_> {
    fn u(&self, pixels: f64) -> f64 {
        (pixels / self.unit * 100.0).round() / 100.0
    }

    /// Seconds from the card's start to a word, and always early enough to be seen.
    fn when(&self, word: usize) -> f64 {
        let at = self.words.get(word).map_or(self.start_us, |word| word.start_us) - self.start_us;
        let at = (at as f64 / 1e6 - 0.06).clamp(0.0, (self.seconds - 0.5).max(0.0));
        (at * 1000.0).round() / 1000.0
    }

    /// One line. Lines are broken here, so the engine never does.
    fn line(&self, text: &str, size: f64, weight: u16, color: &str) -> Value {
        json!({"type": "text", "role": "body", "text": text, "size": self.u(size), "weight": weight, "color": color,
            "maxLines": 1, "shadow": false})
    }

    /// Comes in on its moment; what is there from the start is simply there.
    fn enter(&self, mut node: Value, at: f64) -> Value {
        if at > 0.05 {
            node["enter"] = json!({"preset": "rise", "at": at, "dur": 0.22, "distance": self.u(14.0), "ease": "out"});
        }
        node
    }

    fn stack(&self, gap: f64, align: &str, children: Vec<Value>) -> Value {
        json!({"type": "stack", "gap": self.u(gap), "align": align, "children": children})
    }

    /// The words `from..=to` in lines; `keys` are marked when they are said, with a yellow block or on paper a marker.
    #[allow(clippy::too_many_arguments)]
    fn lines(
        &self,
        range: (usize, usize),
        keys: &[usize],
        sizes: &[(f64, usize)],
        weight: u16,
        line: f64,
        (paper, quote): (bool, bool),
    ) -> Value {
        let (from, to) = range;
        let mut texts: Vec<String> = self.words[from..=to].iter().map(|w| w.text.clone()).collect();
        // A quote that stops before the sentence does says so.
        if let Some(last) = texts.last_mut().filter(|last| quote && !last.ends_with(['.', '?', '!', '"', '\u{2026}'])) {
            *last = format!("{}\u{2026}", last.trim_end_matches([',', ';', ':']));
        }
        if let Some(last) = texts.last_mut().filter(|_| !paper) {
            *last = last.trim_end_matches(['.', ',', ';', ':', '\u{2026}']).to_owned();
        }
        if let Some(last) = texts.last_mut().filter(|_| !quote) {
            *last = last.trim_end_matches([',', ';', ':']).to_owned();
        }
        // What begins in the middle of a sentence stays as it was said.
        let begins = from == 0 || self.words[from - 1].text.trim_end_matches(['"', '\'']).ends_with(['.', '?', '!']);
        if let Some(first) = texts.first_mut().filter(|_| begins) {
            let mut letters = first.chars();
            *first = letters.next().map(|c| c.to_uppercase().chain(letters).collect()).unwrap_or_default();
        }
        let texts: Vec<&str> = texts.iter().map(String::as_str).collect();
        let (size, lines) = fit(&texts, sizes, weight, line);
        let color = if paper { INK } else { WHITE };
        let space = width(" ", size, weight);
        let rows = lines.iter().map(|range| {
            // Neighbours that are all marked, or all not, are one piece.
            let mut pieces: Vec<(bool, std::ops::Range<usize>)> = Vec::new();
            for i in range.clone() {
                let key = keys.contains(&(from + i));
                match pieces.last_mut() {
                    Some((same, piece)) if *same == key => piece.end = i + 1,
                    _ => pieces.push((key, i..i + 1)),
                }
            }
            let nodes: Vec<Value> = pieces
                .into_iter()
                .map(|(key, piece)| {
                    let at = self.when(from + piece.start);
                    let text = texts[piece].join(" ");
                    if !key {
                        return self.line(&text, size, weight, color);
                    }
                    // The mark reaches a little past its words, which stay where they would be without it. So every line
                    // begins at the same place, also before its words are said.
                    let pad = size * 0.15;
                    let wide = width(&text, size, weight) + size * 0.03;
                    json!({"type": "group", "w": self.u(wide), "children": [
                        {"type": "stack", "place": "left", "children": [self.line(&text, size, weight, color)]},
                        {"type": "stack", "place": "center", "w": self.u(wide + 2.0 * pad), "fill": YELLOW, "radius": self.u(4.0),
                            "padding": [self.u(size * 0.26), self.u(pad)], "children": [self.line(&text, size, weight, INK)],
                            "enter": {"preset": "wipe", "at": at, "dur": 0.2}},
                    ]})
                })
                .collect();
            let row = json!({"type": "row", "gap": self.u(space), "align": "center", "h": self.u(size * 1.24), "children": nodes});
            if paper { row } else { self.enter(row, self.when(from + range.start)) }
        });
        self.stack(size * if paper { 0.08 } else { 0.2 }, "start", rows.collect())
    }

    /// Black on a white block with square corners, as every heading.
    fn label(&self, text: &str, line: f64) -> Value {
        let words: Vec<&str> = text.split(' ').collect();
        let (size, lines) = fit(&words, &[(60.0, 1), (54.0, 1), (48.0, 1), (54.0, 2), (46.0, 3)], 600, line - 64.0);
        let rows = lines.into_iter().map(|range| self.line(&words[range].join(" "), size, 600, INK)).collect();
        let mut label = self.stack(size * 0.45, "center", rows);
        label["fill"] = json!(WHITE);
        label["padding"] = json!([self.u(32.0), self.u(32.0)]);
        label
    }

    fn drawing(&self, path: &str, side: f64, color: &str, stroke: f64, at: f64) -> Value {
        json!({"type": "path", "d": path, "w": self.u(side), "h": self.u(side), "stroke": color, "cap": "round",
            "strokeWidth": self.u(stroke), "enter": {"preset": "draw", "at": at, "dur": 0.7}})
    }

    fn list(&self, items: &[Item], full: bool, line: f64) -> Value {
        // Every row as large as the longest allows.
        let sizes = if full {
            [(68.0, 1), (62.0, 1), (56.0, 1), (62.0, 2), (54.0, 2), (46.0, 3)]
        } else {
            [(56.0, 1), (50.0, 1), (46.0, 1), (40.0, 1), (42.0, 2), (38.0, 3)]
        };
        let indent = if full { 84.0 } else { 62.0 };
        let ink = if full { WHITE } else { INK };
        // The number of what is said now stands out: yellow on dark, black on white.
        let now = if full { YELLOW } else { INK };
        let beside = line - indent;
        let fits = |(size, most): &(f64, usize)| {
            items.iter().all(|item| {
                let words: Vec<&str> = item.text.split(' ').collect();
                wrap(&words, *size, 600, beside).len() <= *most && words.iter().all(|w| width(w, *size, 600) <= beside)
            })
        };
        let (size, _) = sizes.into_iter().find(fits).unwrap_or(sizes[5]);
        let last = items.len() - 1;
        let rows = items.iter().enumerate().map(|(i, item)| {
            let words: Vec<&str> = item.text.split(' ').collect();
            let lines = wrap(&words, size, 600, beside);
            let texts = lines.into_iter().map(|range| self.line(&words[range].join(" "), size, 600, ink)).collect();
            let number = json!({"type": "group", "w": self.u(indent), "children": [self.line(&format!("{}", i + 1), size, 600, if i == last { now } else { GREY })]});
            let row = json!({"type": "row", "gap": 0, "align": "start", "children": [number, self.stack(size * 0.5, "start", texts)]});
            self.enter(row, item.at.map_or(0.0, |at| self.when(at)))
        });
        let gap = match (full, items.len() > 4) {
            (true, true) => 72.0,
            (true, false) => 88.0,
            (false, _) => 36.0,
        };
        self.stack(gap, "start", rows.collect())
    }

    /// The node of a card and whether it is centred, or begins at the left.
    fn node(&self, content: &Content, full: bool, line: f64) -> (Value, bool) {
        let large: &[(f64, usize)] = &[(92.0, 3), (80.0, 4), (70.0, 5), (60.0, 6), (52.0, 8)];
        match content {
            Content::Step { text } if !full => (self.label(text, line), true),
            Content::Step { text } => {
                let (number, name) = text.split_once(". ").unwrap_or(("", text));
                let words: Vec<&str> = name.split(' ').collect();
                let (size, lines) = fit(&words, large, 700, line);
                let mut rows = vec![self.line(number, 220.0, 700, YELLOW)];
                rows.extend(lines.into_iter().map(|range| self.line(&words[range].join(" "), size, 700, WHITE)));
                (self.stack(44.0, "start", rows), false)
            }
            Content::List { items } if !full => {
                let mut list = self.white(self.list(items, false, line - 80.0));
                list["w"] = json!(self.u(line));
                (list, true)
            }
            Content::List { items } => (self.list(items, true, line), false),
            // Over the talk all of it is there at once, and its key words are marked as they are said.
            Content::Words { from, to, keys } | Content::Question { from, to, keys } if !full => {
                let sizes: &[(f64, usize)] = match self.tight {
                    false => &[(64.0, 2), (58.0, 3), (52.0, 4), (46.0, 5)],
                    true => &[(54.0, 2), (48.0, 2), (44.0, 3), (40.0, 4)],
                };
                (self.white(self.lines((*from, *to), keys, sizes, 600, line - 72.0, (true, false))), true)
            }
            Content::Words { from, to, keys } => {
                (self.lines((*from, *to), keys, large, 700, line, (false, false)), false)
            }
            Content::Question { from, to, keys } => {
                let asked = self.lines((*from, *to), keys, large, 700, line, (false, false));
                let sign = "M26 30 C26 4 76 4 76 32 C76 52 50 50 50 72 M50 94 V95";
                (self.stack(60.0, "start", vec![self.drawing(sign, 170.0, YELLOW, 18.0, 0.0), asked]), false)
            }
            Content::Quote { from, to, keys } => {
                let large = [(58.0, 6), (52.0, 8), (46.0, 10), (40.0, 14), (34.0, 20)];
                let sizes: &[(f64, usize)] = match (full, self.tight) {
                    (true, _) => &large,
                    (false, false) => &[(56.0, 3), (50.0, 4), (46.0, 5), (42.0, 8)],
                    (false, true) => &[(46.0, 3), (42.0, 4), (38.0, 5), (36.0, 8)],
                };
                let mut paper = self.lines((*from, *to), keys, sizes, 600, line - 80.0, (true, true));
                paper["fill"] = json!(PAPER);
                paper["radius"] = json!(self.u(26.0));
                paper["padding"] = json!([self.u(44.0), self.u(40.0)]);
                paper["w"] = json!(self.u(line));
                if !full {
                    paper["radius"] = json!(self.u(22.0));
                    paper["padding"] = json!([self.u(32.0), self.u(40.0)]);
                }
                (paper, !full)
            }
            Content::Number { value, label, at } => {
                // Counts up to the number while it is being said.
                let said = self.when(*at) + 0.25;
                let dur = said.clamp(0.4, 1.0);
                let begin = ((said - dur).max(0.0) * 1000.0).round() / 1000.0;
                let long = format!("{}{:.*}{}", value.prefix, value.decimals, value.value, value.suffix).len() as f64;
                let room = if full { 230.0_f64 } else { 104.0 };
                let size = room.min((line - 40.0) / (0.68 * (long + 0.5)));
                let count = json!({"type": "number", "value": value.value, "prefix": value.prefix, "suffix": value.suffix,
                    "decimals": value.decimals, "size": self.u(size), "weight": 700, "shadow": false,
                    "color": if full { YELLOW } else { INK },
                    "enter": {"preset": "count", "at": begin, "dur": dur}});
                let words: Vec<&str> = label.split_whitespace().collect();
                let sizes: &[(f64, usize)] = if full { &[(72.0, 2), (60.0, 3)] } else { &[(46.0, 1), (38.0, 2)] };
                let (size, lines) = if words.is_empty() { (60.0, Vec::new()) } else { fit(&words, sizes, 600, line) };
                let color = if full { WHITE } else { INK };
                let mut rows = vec![count];
                rows.extend(lines.into_iter().map(|range| self.line(&words[range].join(" "), size, 600, color)));
                if full {
                    (self.stack(46.0, "start", rows), false)
                } else {
                    (self.white(self.stack(24.0, "center", rows)), true)
                }
            }
            Content::Not { tag, text, done } => {
                let words: Vec<&str> = text.split(' ').collect();
                let small: &[(f64, usize)] = match self.tight {
                    false => &[(64.0, 2), (58.0, 3), (50.0, 4)],
                    true => &[(52.0, 1), (46.0, 2), (42.0, 3), (38.0, 4)],
                };
                let (size, lines) = match full {
                    true => fit(&words, large, 700, line),
                    false => fit(&words, small, 700, line - 72.0),
                };
                let ink = if full { WHITE } else { INK };
                let (large, pad) = if full { (56.0, [26.0, 28.0]) } else { (36.0, [16.0, 18.0]) };
                let mut tag = self.stack(0.0, "center", vec![self.line(tag, large, 700, WHITE)]);
                tag["fill"] = json!(RED);
                tag["padding"] = json!([self.u(pad[0]), self.u(pad[1])]);
                // Struck out as it is said, the last line a moment before the card leaves.
                let end = self.when(*done).min(self.seconds - 0.9).max(0.3);
                let many = lines.len() as f64;
                let rows = lines.into_iter().enumerate().map(|(i, range)| {
                    let mut text = self.line(&words[range].join(" "), size, 700, ink);
                    let id = format!("line{i}");
                    text["id"] = json!(id);
                    let at = end * (i as f64 + 1.0) / many;
                    let strike = json!({"type": "path", "on": id, "d": "M-2 54 L102 46", "stroke": RED,
                        "strokeWidth": self.u(size * 0.13), "cap": "round",
                        "enter": {"preset": "draw", "at": (at * 1000.0).round() / 1000.0, "dur": 0.25}});
                    json!({"type": "group", "children": [text, strike]})
                });
                let rows = self.stack(size * 0.5, "start", rows.collect());
                if full {
                    (self.stack(56.0, "start", vec![tag, rows]), false)
                } else {
                    (self.white(self.stack(28.0, "start", vec![tag, rows])), true)
                }
            }
            Content::Drawing { drawing, text, .. } => {
                let words: Vec<&str> = text.split(' ').collect();
                if full {
                    let (size, lines) = fit(&words, &[(92.0, 2), (76.0, 3), (62.0, 3)], 700, line);
                    let mut rows = vec![
                        self.drawing(drawing.path, 360.0, YELLOW, 16.0, 0.0),
                        json!({"type": "box", "w": 1, "h": self.u(8.0), "fill": "transparent"}),
                    ];
                    rows.extend(lines.into_iter().map(|range| self.line(&words[range].join(" "), size, 700, WHITE)));
                    return (self.stack(44.0, "start", rows), false);
                }
                let sizes: &[(f64, usize)] = match self.tight {
                    false => &[(64.0, 1), (58.0, 2), (52.0, 3), (46.0, 4)],
                    true => &[(60.0, 1), (52.0, 1), (46.0, 2), (40.0, 3)],
                };
                let side = if self.tight { 92.0 } else { 116.0 };
                let (size, lines) = fit(&words, sizes, 600, line - 128.0 - side);
                let rows = lines.into_iter().map(|range| self.line(&words[range].join(" "), size, 600, INK)).collect();
                let drawing = self.drawing(drawing.path, side, INK, side * 0.087, 0.0);
                let row = json!({"type": "row", "gap": self.u(28.0), "align": "center", "children": [drawing, self.stack(size * 0.45, "start", rows)]});
                (self.white(row), true)
            }
        }
    }

    /// On a white card with round corners, over the talk.
    fn white(&self, mut node: Value) -> Value {
        node["fill"] = json!(WHITE);
        node["radius"] = json!(self.u(22.0));
        node["padding"] = json!([self.u(28.0), self.u(36.0)]);
        node
    }
}

/// The scene of a card on screen from `start_us` for `long_us`, and where the engine is to put it.
pub fn scene(
    content: &Content,
    full: bool,
    words: &[Word],
    (start_us, long_us): (i64, i64),
    zone: Zone,
    canvas: Canvas,
) -> (Value, Value) {
    let tall = vertical(canvas);
    let card =
        Card { words, start_us, seconds: long_us as f64 / 1e6, unit: if tall { 1.25 } else { 1.0 }, tight: zone.tight };
    let high = canvas.height as f64 / canvas.unit();
    let wide = canvas.width as f64 / canvas.unit();
    // On a phone from 78 on the left to the buttons on the right, centred ones as far from both sides.
    let line = |centred: bool| match (tall, centred) {
        (true, false) => 804.0,
        (true, true) => 720.0,
        (false, _) if !full => over_line(canvas),
        (false, _) => (wide * 0.86).min(1300.0),
    };
    let (_, centred) = card.node(content, full, line(false));
    let (node, _) = card.node(content, full, line(centred));
    let room = (zone.bottom - zone.top) * high;
    // The engine keeps a graphic within the part apps leave free and places it by the middle of that.
    let most = if tall { high * 0.609 } else { high * 0.9 };
    let (middle_x, middle_y) = if tall { (480.0 / 1080.0, 835.0 / 1920.0) } else { (0.5, 0.5) };
    let long = room.min(most);
    // Over the talk a card hangs from the top or stands on the captions. One that fills the screen sits a little above
    // the middle of its room.
    let top = match (full, zone.low) {
        (true, _) => zone.top + (room - long) / high * 0.4,
        (false, true) => zone.bottom - long / high,
        (false, false) => zone.top,
    };
    let (place, x) = match (full, centred) {
        (false, _) => (if zone.low { "bottom" } else { "top" }, 0.5),
        (true, true) => ("center", 0.5),
        (true, false) => (if tall { "topLeft" } else { "left" }, if tall { 480.0 / 1080.0 } else { 0.5 }),
    };
    let mut node = node;
    if tall && full && !centred {
        // On a phone every card begins at the same height, high up: the eye finds it at once.
        node = json!({"type": "stack", "padding": [card.u(long * 0.08), 0, 0, 0], "children": [node]});
    }
    node["place"] = json!(place);
    let scene = json!({"name": "B-roll", "theme": {"font": "Montserrat", "text": WHITE, "accent": YELLOW, "ink": INK},
        "artboard": {"anchor": "center", "w": card.u(line(centred)), "h": card.u(long)},
        "root": {"type": "group", "w": card.u(line(centred)), "h": card.u(long), "enter": "none", "exit": "none", "children": [node]}});
    let y = top + long / high / 2.0 - middle_y;
    (scene, json!({"x": x - middle_x, "y": y, "scale": 1, "rotation": 0, "opacity": 1}))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::broll::{self, Kind, tests::said};

    const PHONE: Canvas = Canvas { width: 1080, height: 1920 };

    fn texts(node: &Value, found: &mut Vec<(String, f64, u64)>) {
        if let Some(text) = node["text"].as_str() {
            found.push((text.into(), node["size"].as_f64().unwrap(), node["weight"].as_u64().unwrap()));
        }
        for child in node["children"].as_array().into_iter().flatten() {
            texts(child, found);
        }
    }

    #[test]
    fn no_line_is_wider_than_its_card() {
        let words = said(
            "Number one, unbelievably extraordinary responsibilities matter. Number two, never forget the \
             internationalization of everything people buy, sell, borrow, and occasionally misunderstand completely.",
        );
        for canvas in [PHONE, Canvas { width: 3840, height: 2160 }, Canvas { width: 1080, height: 1080 }] {
            for kind in [Kind::Step, Kind::Steps, Kind::List, Kind::Words, Kind::Quote, Kind::Drawing] {
                for (from, to) in [(0, 6), (7, 14), (7, words.len() - 1), (15, words.len() - 1)] {
                    let Some(content) = broll::content(kind, &words, from, to) else { continue };
                    for full in [true, false] {
                        let zone = Zone { top: 0.12, bottom: 0.7, low: false, tight: false };
                        let (scene, _) = scene(&content, full, &words, (0, 3_000_000), zone, canvas);
                        let mut found = Vec::new();
                        texts(&scene["root"], &mut found);
                        assert!(!found.is_empty());
                        let most = scene["artboard"]["w"].as_f64().unwrap();
                        for (text, size, weight) in found {
                            assert!(width(&text, size, weight as u16) <= most, "{kind:?} {text:?} at {size} of {most}");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn a_card_stays_in_its_zone() {
        let words = said("This is a plain sentence about gardens.");
        let content = broll::content(Kind::Words, &words, 0, 6).unwrap();
        for (top, bottom) in [(0.12, 0.7), (0.3, 0.65), (0.1, 0.78)] {
            let (scene, transform) =
                scene(&content, true, &words, (0, 2_000_000), Zone { top, bottom, low: false, tight: false }, PHONE);
            let half = scene["artboard"]["h"].as_f64().unwrap() * 1.25 / 1920.0 / 2.0;
            let middle = transform["y"].as_f64().unwrap() + 835.0 / 1920.0;
            assert!(middle - half > top - 0.001 && middle + half < bottom + 0.001, "{top} {bottom}: {middle} {half}");
        }
    }

    #[test]
    fn a_card_over_the_talk_is_as_high_as_it_says() {
        let words = said("Borrow a big heavy wheelbarrow with a soft tyre, a rake that reaches under old hedges.");
        let content = broll::content(Kind::Quote, &words, 0, 7).unwrap();
        let high = height(&content, &words, PHONE, true);
        // Three or four lines of 38 to 46 and the paper around them.
        assert!((180.0..330.0).contains(&high), "{high}");
        let label = broll::Content::Step { text: "1. Water early".into() };
        assert!(height(&content, &words, PHONE, false) > high);
        assert!(height(&label, &words, PHONE, true) <= SMALLEST);
        // A low one stands on the bottom of its zone.
        let zone = Zone { top: 0.5, bottom: 0.7, low: true, tight: true };
        let (scene, transform) = scene(&content, false, &words, (0, 3_000_000), zone, PHONE);
        let half = scene["artboard"]["h"].as_f64().unwrap() * 1.25 / 1920.0 / 2.0;
        assert!((transform["y"].as_f64().unwrap() + 835.0 / 1920.0 + half - 0.7).abs() < 0.001);
        assert_eq!(scene["root"]["children"][0]["place"], "bottom");
    }

    #[test]
    fn a_mark_moves_no_words() {
        let words = said("Every spring the birds come back to the oldest apple tree near our kitchen window.");
        let zone = Zone { top: 0.12, bottom: 0.7, low: false, tight: false };
        let mut marked = 0;
        for (from, to) in [(0, 5), (3, 9), (8, 14), (0, 14)] {
            let content = Content::Quote { from: 0, to: 14, keys: (from..=to).collect() };
            let (scene, _) = scene(&content, false, &words, (0, 5_000_000), zone, PHONE);
            let mut left = vec![&scene["root"]];
            while let Some(node) = left.pop() {
                left.extend(node["children"].as_array().into_iter().flatten());
                if node["type"] != "group" || node["children"][1]["enter"]["preset"] != "wipe" {
                    continue;
                }
                // As wide as its words, with the mark past them on both sides alike.
                let wide = |node: &Value| node["w"].as_f64().unwrap();
                let (piece, mark) = (node, &node["children"][1]);
                assert_eq!((&node["children"][0]["place"], &mark["place"]), (&json!("left"), &json!("center")));
                assert!((wide(mark) - wide(piece) - 2.0 * mark["padding"][1].as_f64().unwrap()).abs() < 0.03);
                let line = &mark["children"][0];
                let words = width(line["text"].as_str().unwrap(), line["size"].as_f64().unwrap(), 600);
                assert!((0.0..3.0).contains(&(wide(piece) - words)), "{words} in {}", wide(piece));
                // The engine takes no padding below zero.
                assert!(node.get("padding").is_none());
                marked += 1;
            }
        }
        assert!(marked >= 4, "{marked}");
    }

    #[test]
    fn things_come_in_when_they_are_said() {
        let words = said("Cut the space, add captions, add music.");
        let content = broll::content(Kind::List, &words, 0, 6).unwrap();
        let zone = Zone { top: 0.12, bottom: 0.7, low: false, tight: false };
        let (scene, _) = scene(&content, true, &words, (0, 3_000_000), zone, PHONE);
        let rows = scene["root"]["children"][0]["children"][0]["children"].as_array().unwrap();
        let at: Vec<f64> = rows.iter().map(|row| row["enter"]["at"].as_f64().unwrap_or(0.0)).collect();
        assert_eq!(at, [0.0, 0.93, 1.59]);
    }
}
