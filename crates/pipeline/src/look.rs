//! How titles and captions look and where they sit. Sizes are for a picture 1080 pixels on its short side.
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::settings::Look;

/// The picture's size and the scale of everything drawn on it: 1 on 1080p, 2 on 4K.
#[derive(Clone, Copy, Debug)]
pub struct Canvas {
    pub width: i64,
    pub height: i64,
}

impl Canvas {
    pub fn unit(self) -> f64 {
        self.width.min(self.height) as f64 / 1080.0
    }

    /// Phone-shaped, so TikTok and Instagram put their buttons and text over it.
    fn tall(self) -> bool {
        self.height as f64 >= self.width as f64 * 1.6
    }

    /// Height in units of a 1080-wide picture.
    fn units_high(self) -> f64 {
        self.height as f64 / self.unit()
    }
}

// Advance widths of the printable ASCII characters in thousandths of the font size, from TikTok Sans 4.000.
#[rustfmt::skip]
const MEDIUM: [u16; 95] = [217,312,429,678,565,846,729,231,342,342,490,622,274,383,274,357,608,424,586,598,641,565,587,514,611,587,274,303,622,622,622,539,943,659,619,719,683,531,507,732,687,245,511,655,516,851,699,788,610,788,648,593,568,671,647,965,685,625,627,323,357,323,539,437,285,520,585,527,585,539,371,576,541,214,233,533,214,830,541,576,585,585,330,457,361,531,525,756,535,521,484,373,230,373,622];
#[rustfmt::skip]
const SEMIBOLD: [u16; 95] = [215,322,441,677,570,855,737,235,354,354,497,631,279,385,279,371,618,431,588,606,643,572,597,516,619,597,279,308,631,631,631,551,944,672,628,727,688,536,514,737,693,256,524,669,520,870,710,795,620,795,658,600,571,677,658,973,700,642,634,330,371,330,554,437,298,530,595,538,595,549,375,586,554,226,243,549,226,846,554,587,595,595,342,465,365,544,541,772,555,536,494,380,238,380,631];
#[rustfmt::skip]
const BOLD: [u16; 95] = [214,335,457,676,578,869,747,242,371,370,505,643,285,386,285,391,632,440,592,617,647,581,611,520,630,611,285,315,643,643,643,567,946,690,641,738,696,544,522,745,701,272,541,690,525,896,725,805,635,805,672,608,574,685,674,983,721,666,644,339,391,339,575,437,315,545,609,553,609,565,380,601,571,242,259,572,242,869,571,603,609,609,358,478,370,562,563,794,583,558,509,391,250,391,643];

/// How wide `text` is at `size` and `weight`, in the same units as `size`.
pub fn width(text: &str, size: f64, weight: u16) -> f64 {
    let table = match weight {
        ..=500 => &MEDIUM,
        501..=600 => &SEMIBOLD,
        _ => &BOLD,
    };
    let thousandths: f64 = text
        .chars()
        .map(|c| match c as usize {
            32..=126 => f64::from(table[c as usize - 32]),
            // Accented letters and curly quotes are about as wide as a letter; emoji and other scripts are wider.
            0..0x2190 => 620.0,
            _ => 1250.0,
        })
        .sum();
    thousandths * size / 1000.0
}

/// The size and room of the captions of one look.
#[derive(Clone, Copy, Debug)]
pub struct CaptionLook {
    pub size: f64,
    pub weight: u16,
    /// The longest line. Centred text of 720 stays clear of the buttons on the right, 180 from the edge.
    pub line: f64,
    pub lines: usize,
    /// Words and width a caption aims for; only a caption that would flash by gets more, up to `line` on each line.
    pub words: usize,
    pub aim: f64,
}

pub fn captions(look: Look) -> CaptionLook {
    match look {
        Look::Classic => CaptionLook { size: 66.0, weight: 600, line: 720.0, lines: 1, words: 4, aim: 560.0 },
        Look::Quiet => CaptionLook { size: 50.0, weight: 500, line: 700.0, lines: 2, words: 9, aim: 980.0 },
        Look::Box => CaptionLook { size: 58.0, weight: 600, line: 670.0, lines: 1, words: 4, aim: 520.0 },
    }
}

/// How far the outline of letters of this size reaches.
pub fn outline(look: Look, size: f64) -> f64 {
    match look {
        Look::Classic => size * 4.0 / 66.0,
        Look::Quiet => size * 2.2 / 50.0,
        Look::Box => 0.0,
    }
}

fn style(look: Look, size: f64, weight: u16, line: f64, unit: f64) -> Value {
    let mut style = json!({"fontFamily": "TikTok Sans", "bold": false, "fontWeight": weight, "color": "#ffffff",
        "strokeColor": "#000000", "fontSize": size * unit, "maxWidth": line * unit});
    let shadow = |opacity: f64, blur: f64| json!({"color": "#000000", "opacity": opacity, "blur": blur, "distance": 3, "angle": -90});
    style["strokeWidth"] = json!(outline(look, size) * unit);
    match look {
        Look::Classic => {
            style["shadow"] = shadow(0.45, 18.0);
        }
        // The reference has plain white letters, which vanish on a white shirt; a thin outline and a deep, soft
        // shadow keep them readable without looking outlined.
        Look::Quiet => {
            style["shadow"] = shadow(0.8, 22.0);
        }
        Look::Box => {
            style["background"] = json!("#000000cc");
            style["boxRadius"] = json!(0.3);
        }
    }
    style
}

pub fn caption_style(look: Look, canvas: Canvas) -> Value {
    let own = captions(look);
    // The engine's own wrapping is only a safety net: lines are broken here, a little narrower.
    style(look, own.size, own.weight, own.line * 1.06, canvas.unit())
}

/// Breaks `text` into as few lines of at most `line` as it takes, as even as they can be. Line breaks the person
/// typed stay.
pub fn balance(text: &str, size: f64, weight: u16, line: f64) -> Vec<String> {
    text.lines().filter(|l| !l.trim().is_empty()).flat_map(|l| balance_one(l, size, weight, line)).collect()
}

fn balance_one(text: &str, size: f64, weight: u16, line: f64) -> Vec<String> {
    let words: Vec<&str> = text.split_whitespace().collect();
    let wrap = |line: f64| {
        let mut lines: Vec<String> = Vec::new();
        for word in &words {
            match lines.last_mut() {
                Some(last) if width(&format!("{last} {word}"), size, weight) <= line => {
                    last.push(' ');
                    last.push_str(word);
                }
                _ => lines.push((*word).to_owned()),
            }
        }
        lines
    };
    let fewest = wrap(line);
    // The narrowest width that needs no more lines gives the most even ones.
    let mut narrow = line;
    while narrow > line * 0.3 && wrap(narrow - 10.0).len() <= fewest.len() {
        narrow -= 10.0;
    }
    wrap(narrow)
}

#[derive(Clone, Debug)]
pub struct Title {
    pub text: String,
    pub size: f64,
    pub style: Value,
    /// The middle of the title as a share of the picture's height.
    pub y: f64,
    /// Its height as a share of the picture's height.
    pub height: f64,
}

/// Lays the title out near the top, clear of the app's own tabs above it and of the face below it. A long title gets
/// smaller letters rather than being cut off.
pub fn title(text: &str, look: Look, canvas: Canvas, face_top: Option<f64>) -> Option<Title> {
    if text.trim().is_empty() {
        return None;
    }
    let high = canvas.units_high();
    let (rest, top): (f64, f64) = if canvas.tall() { (0.18, 0.115) } else { (0.13, 0.05) };
    let sizes = [(72.0, 2), (64.0, 3), (56.0, 3), (48.0, 4), (42.0, 5), (36.0, 7), (30.0, 12)];
    let mut found = None;
    for (size, most) in sizes {
        let lines = balance(text, size, 700, 840.0);
        let widest = lines.iter().map(|l| width(l, size, 700)).fold(0.0, f64::max);
        let height = (lines.len() as f64 * size * 1.2 + 24.0) / high;
        let y = rest.max(top + height / 2.0);
        // Two steps smaller at most for the face's sake: a title nobody can read helps nobody.
        let covers = size > 56.0 && face_top.is_some_and(|face| y + height / 2.0 > face);
        // The title may move up to its highest place before it has to shrink.
        let raised = face_top.map_or(y, |face| y.min(face - height / 2.0).max(top + height / 2.0));
        let still = covers && face_top.is_some_and(|face| raised + height / 2.0 > face + 0.005);
        found = Some(Title {
            text: lines.join("\n"),
            size,
            style: style(look, size, 700, 900.0, canvas.unit()),
            y: raised,
            height,
        });
        if lines.len() <= most && widest <= 860.0 && !still {
            break;
        }
    }
    found
}

/// A face as the engine reports it, eyebrows to lower lip, as shares of the picture's height: its top and bottom.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Face {
    pub top: f64,
    pub bottom: f64,
}

impl Face {
    /// Where the chin or a beard ends. From the eyes to the mouth is 1/1.7 of the reported box, and a bearded chin
    /// ends nine tenths of that below the mouth, which is 0.3 above the box's bottom.
    pub fn chin(self) -> f64 {
        self.bottom + (self.bottom - self.top) * 0.6 / 1.7
    }

    /// The middle of the forehead: hair and caps may touch a title, a face may not.
    pub fn forehead(self) -> f64 {
        self.top - (self.bottom - self.top) * 0.2 / 1.7
    }
}

/// The value `share` of the way through the sorted values, such as 0.95 for one that most stay under.
fn at_share(mut values: Vec<f64>, share: f64) -> Option<f64> {
    values.sort_by(f64::total_cmp);
    let last = values.len().checked_sub(1)?;
    Some(values[(last as f64 * share).round() as usize])
}

pub fn face_top(faces: &[Face]) -> Option<f64> {
    at_share(faces.iter().map(|f| f.forehead()).collect(), 0.05)
}

/// Below every chin but the odd one, as [`caption_y`] sees them.
pub fn face_bottom(faces: &[Face]) -> Option<f64> {
    at_share(faces.iter().map(|f| f.chin()).collect(), 0.97)
}

/// The middle of the captions as a share of the picture's height: one place for the whole video, under the chin
/// also when the speaker leans in, and above the text TikTok and Instagram put at the bottom.
pub fn caption_y(faces: &[Face], look: Look, canvas: Canvas) -> f64 {
    let half = caption_half(look, canvas);
    if !canvas.tall() {
        return 0.93 - half;
    }
    let lowest = 0.80 - half;
    face_bottom(faces).map_or(0.74, |chin| chin + 0.006 + half).clamp(0.725_f64.min(lowest), lowest)
}

/// Half the height of the tallest caption, with a little air, as a share of the picture's height.
fn caption_half(look: Look, canvas: Canvas) -> f64 {
    let own = captions(look);
    (own.lines as f64 * own.size * 1.2 / 2.0 + 14.0) / canvas.units_high()
}

/// Where a photo goes: its middle as shares of the picture's width and height, and its scale, where 1 fits it in the
/// picture.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PhotoPlace {
    pub x: f64,
    pub y: f64,
    pub scale: f64,
}

/// The heights a photo or a card may use, as shares of the picture's: under the title and above the captions.
pub fn between(title: Option<&Title>, caption_y: f64, look: Look, canvas: Canvas) -> (f64, f64) {
    let air = 26.0 / canvas.units_high();
    let highest = if canvas.tall() { 0.115 } else { 0.05 };
    let bottom = caption_y - caption_half(look, canvas) - air;
    (title.map_or(highest, |title| title.y + title.height / 2.0 + air).min(bottom - 0.25), bottom)
}

/// Lays a photo of `size` pixels out in the middle, whole and in its own shape, as large as fits between the title and
/// the captions. On a phone-shaped picture it stays 150 of 1080 away from both sides, clear of the buttons on the
/// right. A tall photo gets smaller until it fits. Only a title so long that less than a quarter of the picture is
/// left gets covered, from below; captions and buttons never. A small picture is at most doubled, so it stays sharp.
/// Like a cutaway, a photo may cover the speaker.
pub fn photo(size: (i64, i64), title: Option<&Title>, caption_y: f64, look: Look, canvas: Canvas) -> PhotoPlace {
    photo_between(size, between(title, caption_y, look, canvas), canvas)
}

/// Lays a photo out as [`photo`] does, between two heights.
pub fn photo_between(size: (i64, i64), (top, bottom): (f64, f64), canvas: Canvas) -> PhotoPlace {
    let high = canvas.units_high();
    let wide = canvas.width as f64 / canvas.unit();
    let widest = if canvas.tall() { wide - 300.0 } else { wide * 0.7 };
    let (w, h) = (size.0.max(1) as f64, size.1.max(1) as f64);
    let doubled = 2.0_f64.max(360.0 / w.max(h));
    let units = (widest / w).min((bottom - top) * high / h).min(doubled);
    PhotoPlace { x: 0.5, y: (top + bottom) / 2.0, scale: units / (wide / w).min(high / h) }
}

/// Where the person dragged a photo: its middle and its width as shares of the picture. Its height follows from its
/// shape.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Spot {
    pub x: f64,
    pub y: f64,
    pub width: f64,
}

/// The least and the most width a photo of `size` pixels can be dragged to, as shares of the picture's width. The most
/// is all of it in the picture. At the least its long side is a fifth of the picture's short side, and its thin side
/// is still there to be seen.
pub fn widths(size: (i64, i64), canvas: Canvas) -> (f64, f64) {
    let (w, h) = (size.0.max(1) as f64, size.1.max(1) as f64);
    let (wide, high) = (canvas.width as f64, canvas.height as f64);
    let most = (wide / w).min(high / h);
    let short = wide.min(high);
    let least = (short * 0.2 / w.max(h)).max(short * 0.025 / w.min(h)).min(most);
    (least * w / wide, most * w / wide)
}

impl Spot {
    /// The nearest spot that has all of the photo in the picture and is not too small, or none for numbers that make
    /// no sense. What it may cover is up to the person.
    pub fn inside(self, size: (i64, i64), canvas: Canvas) -> Option<Self> {
        if ![self.x, self.y, self.width].iter().all(|n| n.is_finite()) {
            return None;
        }
        // Steps fine enough for any picture, so that a move and the same move back end where they began.
        let near = |share: f64, least: f64, most: f64| {
            let (least, most) = ((least * 1e5).ceil(), (most * 1e5).floor());
            if least < most { (share * 1e5).round().clamp(least, most) / 1e5 } else { (least + most) / 2e5 }
        };
        let (least, most) = widths(size, canvas);
        let width = near(self.width, least, most);
        let half = height(width, size, canvas) / 2.0;
        let middle = |at: f64, half: f64| near(at, half, 1.0 - half);
        Some(Self { x: middle(self.x, width / 2.0), y: middle(self.y, half), width })
    }

    fn place(self, size: (i64, i64), canvas: Canvas) -> PhotoPlace {
        PhotoPlace { x: self.x, y: self.y, scale: self.width / widths(size, canvas).1 }
    }
}

/// How high a photo of that width is, both as shares of the picture.
fn height(width: f64, size: (i64, i64), canvas: Canvas) -> f64 {
    width * canvas.width as f64 / canvas.height as f64 * size.1.max(1) as f64 / size.0.max(1) as f64
}

/// Where a photo goes: where the person put it, or else where [`photo`] does.
pub fn photo_or(
    spot: Option<Spot>,
    size: (i64, i64),
    title: Option<&Title>,
    caption_y: f64,
    look: Look,
    canvas: Canvas,
) -> PhotoPlace {
    let own = spot.and_then(|spot| spot.inside(size, canvas));
    own.map_or_else(|| photo(size, title, caption_y, look, canvas), |spot| spot.place(size, canvas))
}

#[cfg(test)]
mod tests {
    use super::*;

    const PHONE: Canvas = Canvas { width: 1080, height: 1920 };

    #[test]
    fn a_title_is_even_and_stays_inside() {
        let t = title("Your life can change in the blink of an eye", Look::Classic, PHONE, None).unwrap();
        assert_eq!(t.text, "Your life can change\nin the blink of an eye");
        assert_eq!(t.y, 0.18);
        let long = "word ".repeat(60);
        let t = title(&long, Look::Classic, PHONE, None).unwrap();
        assert_eq!(t.text.split_whitespace().count(), 60);
        assert!(t.y - t.height / 2.0 > 0.11 && t.y + t.height / 2.0 < 0.4, "{t:?}");
        assert!(t.text.lines().all(|l| width(l, 72.0, 700) < 72.0 / 30.0 * 860.0));
        assert!(title(" \n ", Look::Classic, PHONE, None).is_none());
        let kept = title("One\nTwo", Look::Box, PHONE, None).unwrap();
        assert_eq!(kept.text, "One\nTwo");
    }

    #[test]
    fn a_title_moves_up_from_a_high_face() {
        let t = title("Start your brand here", Look::Classic, PHONE, Some(0.19)).unwrap();
        assert!(t.y + t.height / 2.0 <= 0.196, "{t:?}");
        assert!(t.y - t.height / 2.0 >= 0.11, "{t:?}");
    }

    #[test]
    fn photos_stay_clear_of_title_captions_and_buttons() {
        let wide = Canvas { width: 3840, height: 2160 };
        let big = Canvas { width: 2160, height: 3840 };
        for canvas in [PHONE, big, wide, Canvas { width: 1080, height: 1080 }] {
            for look in [Look::Classic, Look::Quiet, Look::Box] {
                for text in ["", "Short", "How to start your brand on TikTok Shop", &"long words ".repeat(12)] {
                    let title = title(text, look, canvas, None);
                    let caption = caption_y(&[], look, canvas);
                    for (w, h) in [(4032, 3024), (3024, 4032), (1000, 1000), (12000, 9000), (1170, 2532), (9000, 500)] {
                        let place = photo((w, h), title.as_ref(), caption, look, canvas);
                        let fit = (canvas.width as f64 / w as f64).min(canvas.height as f64 / h as f64);
                        let shown = (w as f64 * fit * place.scale, h as f64 * fit * place.scale / canvas.height as f64);
                        let said = format!("{w}x{h} on {canvas:?}, {text:?}: {shown:?} {place:?}");
                        assert!(place.y + shown.1 / 2.0 < caption - caption_half(look, canvas), "{said}");
                        let over = title.as_ref().map_or(0.05, |t| t.y + t.height / 2.0);
                        assert!(place.y - shown.1 / 2.0 > over, "{said}");
                        let most = if canvas.tall() { 780.0 / 1080.0 } else { 0.7 };
                        assert!(shown.0 <= canvas.width as f64 * most + 0.5, "{said}");
                    }
                }
            }
        }
        // An icon is not blown up.
        let icon = photo((200, 200), None, 0.74, Look::Classic, PHONE);
        assert!((icon.scale * 1080.0 - 400.0).abs() < 0.1, "{icon:?}");
    }

    const SHAPES: [(i64, i64); 7] =
        [(4032, 3024), (3024, 4032), (1000, 1000), (1170, 2532), (9000, 500), (500, 9000), (40, 40)];
    const CANVASES: [Canvas; 4] = [
        PHONE,
        Canvas { width: 2160, height: 3840 },
        Canvas { width: 3840, height: 2160 },
        Canvas { width: 1080, height: 1080 },
    ];

    #[test]
    fn a_dragged_photo_stays_whole_in_the_picture_and_in_its_shape() {
        for canvas in CANVASES {
            for size in SHAPES {
                let (least, most) = widths(size, canvas);
                assert!(least > 0.0 && least <= most && most <= 1.0 + 1e-9, "{size:?} {canvas:?}: {least} {most}");
                for (x, y) in [(0.5, 0.5), (-3.0, 9.0), (0.0, 0.0), (1.0, 1.0), (0.3, 0.8)] {
                    for width in [-1.0, 0.0, 0.1, 0.4, 1.0, 50.0] {
                        let spot = Spot { x, y, width }.inside(size, canvas).unwrap();
                        let said = format!("{size:?} on {canvas:?}: {spot:?}");
                        let high = height(spot.width, size, canvas);
                        for (middle, long) in [(spot.x, spot.width), (spot.y, high)] {
                            assert!(middle - long / 2.0 > -1e-9 && middle + long / 2.0 < 1.0 + 1e-9, "{said}");
                        }
                        let (w, h) = (spot.width * canvas.width as f64, high * canvas.height as f64);
                        assert!((w / h / (size.0 as f64 / size.1 as f64) - 1.0).abs() < 1e-9, "{said}");
                        let short = canvas.width.min(canvas.height) as f64;
                        assert!(w.max(h) > short * 0.2 - 0.1 && w.min(h) > short * 0.025 - 0.1, "{said}");
                        // Asking again changes nothing.
                        assert_eq!(spot.inside(size, canvas), Some(spot));
                        // The engine's scale gives that width back.
                        let place = photo_or(Some(spot), size, None, 0.74, Look::Classic, canvas);
                        let fit = (canvas.width as f64 / size.0 as f64).min(canvas.height as f64 / size.1 as f64);
                        assert!((place.scale * fit * size.0 as f64 - w).abs() < 1e-6, "{said}");
                        assert_eq!((place.x, place.y), (spot.x, spot.y));
                    }
                }
            }
        }
    }

    #[test]
    fn a_photo_nobody_dragged_is_laid_out_as_ever() {
        for canvas in CANVASES {
            for size in SHAPES {
                for text in ["", "How to start your brand on TikTok Shop", &"long words ".repeat(12)] {
                    let title = title(text, Look::Classic, canvas, None);
                    let caption = caption_y(&[], Look::Classic, canvas);
                    let auto = photo(size, title.as_ref(), caption, Look::Classic, canvas);
                    assert_eq!(photo_or(None, size, title.as_ref(), caption, Look::Classic, canvas), auto);
                    assert_eq!(auto.x, 0.5);
                    // Taking hold of it there does not make it jump.
                    let width = auto.scale * widths(size, canvas).1;
                    let held = Spot { x: auto.x, y: auto.y, width }.inside(size, canvas).unwrap();
                    let moved = (held.x - auto.x).abs() + (held.y - auto.y).abs() + (held.width - width).abs();
                    assert!(moved < 3e-5, "{size:?} on {canvas:?}, {text:?}: {auto:?} {held:?}");
                    // Numbers that make no sense are no place.
                    let broken = Some(Spot { x: f64::NAN, y: 0.5, width: 0.5 });
                    assert_eq!(photo_or(broken, size, title.as_ref(), caption, Look::Classic, canvas), auto);
                }
            }
        }
    }

    #[test]
    fn a_step_and_a_step_back_end_where_they_began() {
        let size = (3000, 4000);
        let start = Spot { x: 0.4, y: 0.43217, width: 0.333 }.inside(size, PHONE).unwrap();
        let mut spot = start;
        for step in [0.01, 0.01, 0.05, -0.05, -0.01, -0.01] {
            spot = Spot { x: spot.x + step, y: spot.y - step, ..spot }.inside(size, PHONE).unwrap();
        }
        assert_eq!(spot, start);
    }

    #[test]
    fn captions_go_under_the_chin_but_never_into_the_apps_text() {
        let face = |top: f64, bottom: f64| Face { top, bottom };
        let far = caption_y(&[face(0.3, 0.45); 40], Look::Classic, PHONE);
        assert_eq!(far, 0.725);
        let near = caption_y(&[face(0.42, 0.64); 40], Look::Classic, PHONE);
        assert!(near > 0.725 && near < 0.78, "{near}");
        for look in [Look::Classic, Look::Quiet, Look::Box] {
            let lean = caption_y(&[face(0.44, 0.75); 40], look, PHONE);
            let own = captions(look);
            assert!(lean * 1920.0 + own.lines as f64 * own.size * 0.6 < 1536.0, "{lean}");
        }
        assert_eq!(caption_y(&[], Look::Classic, PHONE), 0.74);
    }
}
