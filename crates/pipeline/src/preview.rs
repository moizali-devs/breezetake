//! What the window draws over a video before it is made. The text, its size and its place come from the same functions
//! that lay out the finished video, so the two look alike.
use std::collections::BTreeMap;

use serde::Serialize;

use crate::look::{self, Canvas, Face, Spot};
use crate::music::Music;
use crate::settings::{Look, Settings};
use crate::stages::Prepared;
use crate::{captions, photos};

/// Sizes are for a picture 1080 pixels on its short side; heights are shares of the picture's height.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Text {
    pub text: String,
    pub size: f64,
    pub weight: u16,
    /// How far the outline reaches out of the letters.
    pub outline: f64,
    pub y: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Line {
    pub start_us: i64,
    pub end_us: i64,
    pub text: String,
}

/// A photo's id, when it shows and where: its middle and its size as shares of the picture.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Photo {
    pub id: u64,
    pub start_us: i64,
    pub end_us: i64,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    /// The person dragged it there.
    pub own: bool,
    /// How narrow and how wide it can be dragged.
    pub least: f64,
    pub most: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Preview {
    pub look: Look,
    pub title: Option<Text>,
    /// When the title leaves, for one that does not stay.
    pub title_until_us: Option<i64>,
    /// How captions look. Its text is an example until the words are known.
    pub caption: Text,
    /// The real captions, in the time of the cut video, once the words are known.
    pub lines: Vec<Line>,
    pub photos: Vec<Photo>,
    /// The song under it, when it has one.
    pub music: Option<Music>,
}

/// A photo with its word: its id, that word, how long it stays, its size in pixels and where it was dragged.
pub type Wanted = (u64, usize, u32, (i64, i64), Option<Spot>);

pub fn preview(
    canvas: Canvas,
    title: &str,
    settings: &Settings,
    faces: &[Face],
    words: Option<(&Prepared, &BTreeMap<usize, String>)>,
    wanted: &[Wanted],
) -> Preview {
    let look = settings.look;
    let own = look::captions(look);
    let laid = look::title(title, look, canvas, look::face_top(faces));
    let caption_y = look::caption_y(faces, look, canvas);
    let duration_us = words.map(|(prepared, _)| prepared.duration_us);
    let lines = words.map_or_else(Vec::new, |(prepared, fixes)| {
        let words = captions::corrected(&prepared.words, fixes);
        captions::split(&words, own, &settings.words, prepared.duration_us)
            .into_iter()
            .map(|c| Line { start_us: c.start_us, end_us: c.end_us, text: c.text })
            .collect()
    });
    let photos = words.map_or_else(Vec::new, |(prepared, _)| {
        let mut wanted: Vec<&Wanted> = wanted.iter().filter(|w| w.1 < prepared.words.len()).collect();
        wanted.sort_by_key(|w| w.1);
        let times: Vec<(i64, i64)> =
            wanted.iter().map(|w| (prepared.words[w.1].start_us, i64::from(w.2) * 1_000_000)).collect();
        let shown = photos::schedule(&times, prepared.duration_us);
        wanted
            .iter()
            .zip(shown)
            .map(|(&&(id, _, _, size, spot), shown)| {
                let place = look::photo_or(spot, size, laid.as_ref(), caption_y, look, canvas);
                let (w, h) = (size.0.max(1) as f64, size.1.max(1) as f64);
                let fit = (canvas.width as f64 / w).min(canvas.height as f64 / h) * place.scale;
                let (least, most) = look::widths(size, canvas);
                Photo {
                    id,
                    start_us: shown.start_us,
                    end_us: shown.end_us,
                    x: place.x,
                    y: place.y,
                    width: w * fit / canvas.width as f64,
                    height: h * fit / canvas.height as f64,
                    own: spot.is_some(),
                    least,
                    most,
                }
            })
            .collect()
    });
    let example = match look {
        Look::Classic | Look::Box => "your words show here",
        Look::Quiet => "your words show here,\na whole phrase at a time",
    };
    let fades = settings.title_fades && duration_us.is_none_or(|long| long > 5_000_000);
    Preview {
        look,
        title: laid.map(|title| Text {
            size: title.size,
            weight: 700,
            outline: look::outline(look, title.size),
            text: title.text,
            y: title.y,
        }),
        title_until_us: fades.then_some(5_000_000),
        caption: Text {
            text: example.into(),
            size: own.size,
            weight: own.weight,
            outline: look::outline(look, own.size),
            y: caption_y,
        },
        lines,
        photos,
        music: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Word;
    use crate::stages::Clip;

    const PHONE: Canvas = Canvas { width: 1080, height: 1920 };

    #[test]
    fn a_preview_is_laid_out_like_the_finished_video() {
        let words: Vec<Word> = (0..12)
            .map(|i| Word { text: format!("word{i}"), start_us: i * 500_000, end_us: i * 500_000 + 450_000, sure: 1.0 })
            .collect();
        let prepared = Prepared {
            clip: Clip::default(),
            words,
            duration_us: 6_000_000,
            kept: vec![(0, 6_000_000)],
            faces: Vec::new(),
        };
        let settings = Settings { title_fades: true, ..Default::default() };
        let fixes = BTreeMap::from([(0, "Hello".to_owned())]);
        let face = Face { top: 0.4, bottom: 0.6 };
        let wanted = [(7, 4, 3, (3000, 4000), None), (8, 2, 3, (4000, 3000), None)];
        let shown = preview(PHONE, "Three things", &settings, &[face; 20], Some((&prepared, &fixes)), &wanted);
        let title = look::title("Three things", Look::Classic, PHONE, look::face_top(&[face; 20])).unwrap();
        assert_eq!(shown.title.unwrap().y, title.y);
        assert_eq!(shown.caption.y, look::caption_y(&[face; 20], Look::Classic, PHONE));
        assert!(shown.lines[0].text.starts_with("Hello"));
        assert_eq!(shown.title_until_us, Some(5_000_000));
        assert_eq!(
            shown.photos.iter().map(|p| (p.id, p.start_us)).collect::<Vec<_>>(),
            [(8, 1_000_000), (7, 2_200_000)]
        );
        let tall = &shown.photos[1];
        assert!((tall.width * 1080.0 / (tall.height * 1920.0) - 0.75).abs() < 0.001, "{tall:?}");
        assert!((tall.x, tall.own) == (0.5, false) && tall.least < tall.width && tall.width < tall.most, "{tall:?}");
        // One that was dragged is where it was left, at the same time; the other does not move.
        let spot = Spot { x: 0.3, y: 0.7, width: 0.4 };
        let dragged = [(7, 4, 3, (3000, 4000), Some(spot)), wanted[1]];
        let now = preview(PHONE, "Three things", &settings, &[face; 20], Some((&prepared, &fixes)), &dragged);
        assert_eq!(now.photos[0], shown.photos[0]);
        let moved = &now.photos[1];
        assert_eq!((moved.x, moved.y, moved.own, moved.start_us), (0.3, 0.7, true, tall.start_us));
        assert!((moved.width - 0.4).abs() < 1e-9 && (moved.height - 0.3).abs() < 1e-9, "{moved:?}");
    }

    #[test]
    fn before_the_words_are_known_there_is_an_example() {
        let shown = preview(PHONE, "", &Settings::default(), &[], None, &[(1, 0, 3, (10, 10), None)]);
        assert!(shown.title.is_none() && shown.lines.is_empty() && shown.photos.is_empty());
        assert!(!shown.caption.text.is_empty());
    }
}
