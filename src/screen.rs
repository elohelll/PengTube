//! What PengTube shows on the phone, laid together from its page, the video over it, and the
//! title of the video playing. A thread of its own does that, once for all that changed meanwhile.

use std::sync::{Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use pengvin_kit::prelude::*;

use crate::draw::Hold;
use crate::marquee::Marquee;
use crate::phone;
use crate::ui::{View, layout};

/// The phone shows no more pictures than this apart: about 60 a second.
const EVERY: Duration = Duration::from_millis(16);

type Rect = (u32, u32, u32, u32);

/// The parts, RGBA each, and what each was drawn for; one that is empty does not show.
struct Parts {
    /// The page, the screen's size, and what the screen is to show of the video over it.
    page: Vec<u8>,
    view: View,
    /// The video, at its place on the page or over all of it.
    video: Vec<u8>,
    video_for: View,
    /// The title, laid over the page by its alpha, and what scrolls it.
    title: Vec<u8>,
    title_for: Hold,
    marquee: Option<Marquee>,
    changed: bool,
    stop: bool,
}

static PARTS: Mutex<Parts> = Mutex::new(Parts::new());
static CHANGED: Condvar = Condvar::new();

fn lock() -> MutexGuard<'static, Parts> {
    PARTS.lock().unwrap_or_else(|e| e.into_inner())
}

fn change(change: impl FnOnce(&mut Parts)) {
    let mut parts = lock();
    change(&mut parts);
    parts.changed = true;
    CHANGED.notify_one();
}

/// Shows the page, drawn while the video was to show as `view`.
pub fn page(rgba: Vec<u8>, view: View) {
    change(|parts| (parts.page, parts.view) = (rgba, view));
}

/// Shows a frame of the video, as large as it is in `view`.
pub fn video(frame: &[u8], view: View) {
    change(|parts| {
        parts.video_for = view;
        parts.video.clear();
        parts.video.extend_from_slice(frame);
    });
}

pub fn no_video() {
    change(|parts| parts.video.clear());
}

/// Scrolls `title` under the search box from now on, on the page for the phone held as `hold`, or
/// takes it away. It scrolls on when the phone is turned.
pub fn scroll(title: Option<&str>, hold: Hold) {
    let since = {
        let parts = lock();
        match (&parts.marquee, title) {
            (None, None) => return,
            (Some(now), Some(title)) if now.is_of(title) => {
                if now.hold == hold {
                    return;
                }
                Some(now.since)
            }
            _ => None,
        }
    };
    // Drawn before the parts are held: nothing waits for it.
    let marquee = title.map(|title| {
        let mut marquee = Marquee::new(title, hold);
        marquee.since = since.unwrap_or(marquee.since);
        marquee
    });
    change(|parts| {
        parts.title_for = hold;
        parts.title.clear();
        parts.marquee = marquee;
    });
}

/// PengTube opened: what there is shows from now on.
pub fn again() {
    change(|_| {});
}

pub fn stop() {
    change(|parts| parts.stop = true);
}

/// Shows on the phone what changed, until PengTube stops. The phone refuses it while PengTube is
/// closed.
pub fn show(session: &Host) {
    let mut picture = Vec::new();
    loop {
        {
            let mut parts = lock();
            while !parts.changed {
                let now = Instant::now();
                if parts.scrolled(now) {
                    break;
                }
                // Nobody waits while nothing scrolls.
                let rests = parts.marquee.as_ref().map(|title| title.rests(now));
                parts = match rests {
                    Some(rests) => match CHANGED.wait_timeout(parts, rests) {
                        Ok((parts, _)) => parts,
                        Err(e) => e.into_inner().0,
                    },
                    None => CHANGED.wait(parts).unwrap_or_else(|e| e.into_inner()),
                };
            }
            if parts.stop {
                return;
            }
            parts.scrolled(Instant::now());
            parts.changed = false;
            parts.lay(phone::hold(), &mut picture);
        }
        if !picture.is_empty() {
            session.phone().paint(phone::id(), &picture);
        }
        std::thread::sleep(EVERY);
    }
}

impl Parts {
    const fn new() -> Parts {
        Parts {
            page: Vec::new(),
            view: View::Page(Hold::Upright),
            video: Vec::new(),
            video_for: View::Page(Hold::Upright),
            title: Vec::new(),
            title_for: Hold::Upright,
            marquee: None,
            changed: false,
            stop: false,
        }
    }

    /// Moves the title to where it is at `now`. Whether it moved.
    fn scrolled(&mut self, now: Instant) -> bool {
        let title = self.marquee.as_mut();
        title.is_some_and(|title| title.paint(now, &mut self.title))
    }

    /// Lays the parts together into `out` for the phone held as `hold`. It is left empty while what
    /// there is was drawn for the other way of holding it: the phone goes on showing the picture
    /// before, turned with it.
    fn lay(&self, hold: Hold, out: &mut Vec<u8>) {
        out.clear();
        if self.view.hold() != hold || self.page.is_empty() {
            return;
        }
        let video = !self.video.is_empty();
        if self.view == View::Full && video {
            // Until the first frame that large comes, what shows stays.
            if self.video_for == View::Full {
                out.extend_from_slice(&self.video);
            }
            return;
        }
        // Back on the page, the last frame over the screen stays until there is one for its place.
        if video && self.video_for == View::Full && hold == Hold::Side {
            out.extend_from_slice(&self.video);
            return;
        }
        out.extend_from_slice(&self.page);
        let layout = layout(hold);
        let wide = layout.screen.0;
        if self.video_for == self.view {
            let ((x, y), (width, height)) = (layout.video_at, layout.video);
            let place = (x, y, width, height);
            rows(out, wide, place, &self.video, <[u8]>::copy_from_slice);
        }
        if self.title_for != hold {
            return;
        }
        rows(out, wide, layout.title, &self.title, |under, over| {
            let pixels = under.as_chunks_mut::<4>().0.iter_mut();
            for (under, over) in pixels.zip(over.as_chunks::<4>().0) {
                let alpha = u32::from(over[3]);
                for (under, over) in under.iter_mut().zip(over).take(3) {
                    let mixed = u32::from(*over) * alpha + u32::from(*under) * (255 - alpha);
                    *under = ((mixed + 127) / 255) as u8;
                }
            }
        });
    }
}

/// Gives `lay` each row of the screen `out`, `screen` pixels wide, in `place` with that of `part`,
/// unless that is empty.
fn rows(
    out: &mut [u8],
    screen: u32,
    (x, y, width, _): Rect,
    part: &[u8],
    lay: impl Fn(&mut [u8], &[u8]),
) {
    let wide = width as usize * 4;
    for (row, part) in part.chunks_exact(wide).enumerate() {
        let start = ((y as usize + row) * screen as usize + x as usize) * 4;
        if let Some(under) = out.get_mut(start..start + wide) {
            lay(under, part);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PAGE: [u8; 4] = [15, 15, 15, 255];
    const VIDEO: [u8; 4] = [200, 0, 0, 255];

    fn filled(color: [u8; 4], (width, height): (u32, u32)) -> Vec<u8> {
        color.repeat((width * height) as usize)
    }

    /// The parts as drawn for `view`, all there.
    fn parts(view: View) -> Parts {
        let layout = layout(view.hold());
        let title = (layout.title.2, layout.title.3);
        Parts {
            page: filled(PAGE, layout.screen),
            view,
            video: filled(VIDEO, view.video()),
            video_for: view,
            title: filled([255, 255, 255, 51], title),
            title_for: view.hold(),
            ..Parts::new()
        }
    }

    #[test]
    fn the_video_and_its_title_lie_in_their_places_on_the_page() {
        let mut out = vec![1];
        Parts::new().lay(Hold::Upright, &mut out);
        assert!(out.is_empty(), "nothing before there is a page");
        for hold in [Hold::Upright, Hold::Side] {
            let layout = layout(hold);
            let mut parts = parts(View::Page(hold));
            parts.lay(hold, &mut out);
            let at = |x: u32, y: u32| -> [u8; 4] {
                let i = ((y * layout.screen.0 + x) * 4) as usize;
                out[i..i + 4].try_into().unwrap()
            };
            let ((left, top), title) = (layout.video_at, layout.title);
            let (right, bottom) = (left + layout.video.0 - 1, top + layout.video.1 - 1);
            let cases = [
                ("the page's corner", (0, 0), PAGE),
                ("beside the title", (title.0 - 1, title.1), PAGE),
                ("on the title", (title.0, title.1), [63, 63, 63, 255]),
                ("the video's corner", (left, top), VIDEO),
                ("its last", (right, bottom), VIDEO),
                ("under it", (left, bottom + 1), PAGE),
            ];
            for (name, (x, y), want) in cases {
                assert_eq!(at(x, y), want, "{hold:?}: {name}");
            }
            parts.video.clear();
            parts.title.clear();
            parts.lay(hold, &mut out);
            assert!(out == parts.page, "{hold:?}: the page alone");
        }
    }

    #[test]
    fn nothing_drawn_for_the_other_way_of_holding_the_phone_goes_to_it() {
        let (upright, side) = (View::Page(Hold::Upright), View::Page(Hold::Side));
        // (name, the page for, the video for, held, what shows: the page, the video over all, or
        // none)
        let cases = [
            ("just turned", upright, upright, Hold::Side, None),
            (
                "turned, no frame yet",
                View::Full,
                upright,
                Hold::Side,
                None,
            ),
            (
                "over all",
                View::Full,
                View::Full,
                Hold::Side,
                Some(View::Full),
            ),
            (
                "back to the page, no frame yet",
                side,
                View::Full,
                Hold::Side,
                Some(View::Full),
            ),
            ("on the page", side, side, Hold::Side, Some(side)),
            ("just upright", View::Full, View::Full, Hold::Upright, None),
            (
                "upright, no frame yet",
                upright,
                View::Full,
                Hold::Upright,
                Some(upright),
            ),
        ];
        let mut out = Vec::new();
        for (name, page, video, hold, want) in cases {
            let mut parts = parts(page);
            parts.video_for = video;
            parts.video = filled(VIDEO, video.video());
            parts.lay(hold, &mut out);
            let shows = match want {
                None => out.is_empty(),
                Some(View::Full) => out == parts.video,
                Some(View::Page(_)) => out[..4] == PAGE && out.len() == parts.page.len(),
            };
            assert!(shows, "{name}");
        }
        let mut waiting = parts(View::Full);
        waiting.video.clear();
        waiting.title.clear();
        waiting.lay(Hold::Side, &mut out);
        assert!(
            out == waiting.page,
            "the page until anything of a video is there"
        );
    }
}
