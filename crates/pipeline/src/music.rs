//! How a song lies under a video: it repeats until the end, fades out there and stays well under the voice. The
//! finished video and the preview both go by these numbers.
use serde::Serialize;

/// The engine brings every song to this loudness (LUFS) before its volume counts. The app's copy of an own song has it
/// already, and so do the songs on the list.
const SONG: f64 = -16.0;
/// How far under the voice the song is while somebody talks, and how much it comes up when nobody does.
const UNDER: f64 = 14.0;
const UP: f64 = 5.0;
/// What a voice is taken for until it was measured.
const USUAL_VOICE: f64 = -20.0;
/// The engine takes sound over -40 dBFS for speech. A voice near that would not keep the song down.
const HEARD: f64 = -30.0;
const FADE_US: i64 = 2_500_000;
/// The last round of a song is at least this long, so it does not start again only to fade out.
const LAST_US: i64 = 6_000_000;
/// A rest shorter than this is not worth another round.
const REST_US: i64 = 100_000;

/// The song's volume when nobody talks, and by how many dB it goes down for speech.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mix {
    pub volume: f64,
    pub duck_db: f64,
}

/// `voice` is the loudness of the original video in LUFS, when it is known.
pub fn mix(voice: Option<f64>) -> Mix {
    let voice = voice.filter(|voice| voice.is_finite()).unwrap_or(USUAL_VOICE).clamp(-50.0, -8.0);
    let duck_db = if voice > HEARD { UP } else { 0.0 };
    Mix { volume: gain(voice - UNDER + duck_db - SONG), duck_db }
}

fn gain(db: f64) -> f64 {
    10f64.powf(db / 20.0)
}

/// When the song plays: where each round starts and how long it is, up to the end of the video.
pub fn rounds(song_us: i64, video_us: i64) -> Vec<(i64, i64)> {
    if song_us <= 0 {
        return Vec::new();
    }
    let mut rounds = Vec::new();
    let mut at = 0;
    while video_us - at > REST_US || (at == 0 && video_us > 0) {
        let long = song_us.min(video_us - at);
        rounds.push((at, long));
        at += long;
    }
    if let [.., before, last] = rounds.as_mut_slice()
        && last.1 < LAST_US
        && song_us >= 2 * LAST_US
    {
        let more = LAST_US - last.1;
        before.1 -= more;
        *last = (last.0 - more, LAST_US);
    }
    rounds
}

/// How long the fade at the end is, for a last round of this length.
pub fn fade(last_us: i64) -> i64 {
    FADE_US.min(last_us / 2)
}

/// What the preview plays under the video.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Music {
    /// As under speech, for a file as loud as [`SONG`]. After the cut there is hardly a moment without speech.
    pub volume: f64,
    pub rounds: Vec<(i64, i64)>,
    pub fade_us: i64,
}

impl Music {
    pub fn new(song_us: i64, video_us: i64, voice: Option<f64>) -> Self {
        let Mix { volume, duck_db } = mix(voice);
        let rounds = rounds(song_us, video_us);
        let fade_us = rounds.last().map_or(0, |last| fade(last.1));
        Self { volume: volume * gain(-duck_db), rounds, fade_us }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const S: i64 = 1_000_000;

    #[test]
    fn a_song_fills_the_video_and_never_more() {
        for (song, video, are) in [
            (30, 20, vec![(0, 20)]),
            (20, 20, vec![(0, 20)]),
            (20, 50, vec![(0, 20), (20, 20), (40, 10)]),
            // The last round would be a second long: the one before gives it some of its time.
            (20, 41, vec![(0, 20), (20, 15), (35, 6)]),
            // A short sound just repeats.
            (5, 11, vec![(0, 5), (5, 5), (10, 1)]),
        ] {
            let are: Vec<_> = are.iter().map(|(at, long)| (at * S, long * S)).collect();
            assert_eq!(rounds(song * S, video * S), are, "{song} under {video}");
        }
        assert_eq!(rounds(20 * S, 40 * S + 40_000).len(), 2);
        assert!(rounds(0, 5 * S).is_empty() && rounds(5 * S, 0).is_empty());
        assert_eq!((fade(20 * S), fade(3 * S)), (2_500_000, 1_500_000));
    }

    #[test]
    fn the_song_is_as_far_under_a_loud_voice_as_under_a_quiet_one() {
        let under_speech = |voice| 20.0 * Music::new(S, S, Some(voice)).volume.log10() + SONG - voice;
        for voice in [-12.0, -20.0, -29.0, -31.0, -45.0] {
            assert!((under_speech(voice) + UNDER).abs() < 1e-6, "{voice}");
        }
        assert!(mix(Some(-20.0)).duck_db > 0.0 && mix(Some(-45.0)).duck_db == 0.0);
        assert_eq!(mix(None), mix(Some(USUAL_VOICE)));
        assert_eq!(mix(Some(f64::NAN)), mix(None));
    }
}
