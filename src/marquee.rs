//! The title of the video playing, under the search box: it rests at its start, then scrolls
//! across until its start comes round again, whatever its length.

use std::time::{Duration, Instant};

use crate::art::Art;
use crate::draw::Hold;
use crate::{draw, ui};

/// How fast it scrolls, in pixels a second, and how long it rests at its start.
const SPEED: f64 = 40.0;
const REST: Duration = Duration::from_secs(2);
/// The room between its end and its start coming round again.
const GAP: u32 = 64;
/// While it scrolls its edges fade over this many pixels.
const FADE: u32 = 18;

/// How tall its text is.
fn size(hold: Hold) -> f32 {
    match hold {
        Hold::Upright => 17.0,
        Hold::Side => 14.5,
    }
}

pub struct Marquee {
    title: String,
    pub hold: Hold,
    /// The title drawn once, white over nothing, then room up to the next time it comes round.
    strip: Art,
    pub since: Instant,
    /// How far it had scrolled when last painted.
    painted: Option<u32>,
}

impl Marquee {
    pub fn is_of(&self, title: &str) -> bool {
        self.title == title
    }

    /// Paints it into `out` where it has scrolled to at `now`. Whether that changed.
    pub fn paint(&mut self, now: Instant, out: &mut Vec<u8>) -> bool {
        let at = self.scrolled(now);
        if self.painted == Some(at) {
            return false;
        }
        self.painted = Some(at);
        window(&self.strip, self.hold, at, out);
        true
    }

    /// How long it stays as it is at `now`: while it rests, and then from pixel to pixel.
    pub fn rests(&self, now: Instant) -> Duration {
        let step = Duration::from_secs_f64(1.0 / SPEED);
        let round = REST + Duration::from_secs_f64(f64::from(self.strip.width) / SPEED);
        let shown = now.saturating_duration_since(self.since).as_secs_f64();
        let into = Duration::from_secs_f64(shown % round.as_secs_f64());
        REST.saturating_sub(into) + step
    }

    /// How far it has scrolled at `now`.
    fn scrolled(&self, now: Instant) -> u32 {
        offset(now.saturating_duration_since(self.since), self.strip.width)
    }

    pub fn new(title: &str, hold: Hold) -> Marquee {
        let (_, _, room, height) = ui::layout(hold).title;
        let (font, size) = (draw::regular(hold), size(hold));
        let wide = draw::width(font, size, title).ceil() as u32;
        // A short one comes round as it leaves, so only one shows at a time.
        let width = (wide + GAP).max(room);
        // White everywhere, so the text's edges stay white as they fade into what is under them.
        let mut strip = draw::canvas(width, height, [249, 249, 249, 0]);
        let clip = (0, i64::from(height));
        let at = (0.0, height as f32 - 6.0);
        let white = [249, 249, 249, 255];
        draw::text(&mut strip, font, size, title, at, white, clip);
        Marquee {
            title: title.to_string(),
            hold,
            strip,
            since: Instant::now(),
            painted: None,
        }
    }
}

/// How far the title has scrolled `shown` after it showed, along `length` pixels that come round.
fn offset(shown: Duration, length: u32) -> u32 {
    let travel = f64::from(length) / SPEED;
    let at = shown.as_secs_f64() % (REST.as_secs_f64() + travel) - REST.as_secs_f64();
    if at <= 0.0 {
        return 0;
    }
    ((at * SPEED) as u32).min(length.saturating_sub(1))
}

/// The part of `strip`, at least as wide as the window, that shows when it has scrolled `at`,
/// coming round past its end, into `out`: the edges faded, the left one only once it moved.
fn window(strip: &Art, hold: Hold, at: u32, out: &mut Vec<u8>) {
    let (_, _, room, height) = ui::layout(hold).title;
    let (room, length) = (room as usize, strip.width as usize);
    let at = at as usize % length;
    out.clear();
    for row in 0..height as usize {
        let line = &strip.rgba[row * length * 4..(row + 1) * length * 4];
        let first = room.min(length - at);
        out.extend_from_slice(&line[at * 4..(at + first) * 4]);
        out.extend_from_slice(&line[..(room - first) * 4]);
        let start = out.len() - room * 4;
        for i in 0..(FADE as usize).min(room / 2) {
            let keep = (i as f32 + 0.5) / FADE as f32;
            let mut fade = |column: usize| {
                let alpha = &mut out[start + column * 4 + 3];
                *alpha = (f32::from(*alpha) * keep).round() as u8;
            };
            if at > 0 {
                fade(i);
            }
            fade(room - 1 - i);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_title_rests_then_scrolls_round_to_its_start() {
        let length = 400;
        let rest = REST.as_secs_f64();
        let travel = f64::from(length) / SPEED;
        let cases = [
            ("at first", 0.0, 0),
            ("still resting", rest - 0.01, 0),
            ("a second on", rest + 1.0, SPEED as u32),
            ("nearly round", rest + travel - 0.01, length - 1),
            ("round again, resting", rest + travel + 0.5, 0),
            (
                "scrolling again",
                2.0 * rest + travel + 2.0,
                2 * SPEED as u32,
            ),
        ];
        for (name, seconds, want) in cases {
            let shown = Duration::from_secs_f64(seconds);
            assert_eq!(offset(shown, length), want, "{name}");
        }
    }

    #[test]
    fn short_and_long_titles_alike_come_round_in_one_window() {
        let (_, _, room, height) = ui::UPRIGHT.title;
        let cases = [
            ("a long title, from the start", room + 100, 0, [0, room - 1]),
            ("a long title, partway", room + 100, 30, [30, 30 + room - 1]),
            ("a long title, past its end", room + 100, 300, [300, 199]),
            ("a short title, from the start", room, 0, [0, room - 1]),
            ("a short title, past its end", room, 100, [100, 99]),
        ];
        let mut out = Vec::new();
        for (name, length, at, [left, right]) in cases {
            // Each column's red is its own index, to see which columns show.
            let mut strip = draw::canvas(length, height, [0, 0, 0, 255]);
            for row in 0..height {
                for column in 0..length {
                    strip.rgba[((row * length + column) * 4) as usize] = (column % 251) as u8;
                }
            }
            window(&strip, Hold::Upright, at, &mut out);
            assert_eq!(
                out.len(),
                (room * height * 4) as usize,
                "{name}: one window"
            );
            let last = ((height - 1) * room) as usize * 4;
            let red = |column: u32| out[last + column as usize * 4];
            assert_eq!(red(0), (left % 251) as u8, "{name}: left edge");
            assert_eq!(red(room - 1), (right % 251) as u8, "{name}: right edge");
            let alpha = |column: u32| out[last + column as usize * 4 + 3];
            assert!(alpha(room - 1) < 255, "{name}: the right edge fades");
            assert_eq!(
                alpha(0) < 255,
                at > 0,
                "{name}: the left edge fades once moved"
            );
            assert_eq!(alpha(room / 2), 255, "{name}: the middle does not fade");
        }
        let short = Marquee::new("Hi", Hold::Upright);
        assert_eq!(short.strip.width, room, "a short title fills the window");
        let later = short.since + REST + Duration::from_secs(1);
        assert_eq!(
            short.scrolled(later),
            SPEED as u32,
            "and scrolls as a long one does"
        );
        let step = Duration::from_millis(25);
        assert_eq!(
            short.rests(short.since),
            REST + step,
            "nothing to do at rest"
        );
        assert_eq!(short.rests(later), step, "then a pixel at a time");
    }
}
