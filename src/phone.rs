//! PengTube as an app of PengVIn's phone. The phone has its icon among the title's own, gives it
//! the player's presses and shows its picture; what the player does goes to a thread of
//! PengTube's own, so the title never waits for it.

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{Receiver, Sender};
use std::sync::{Arc, OnceLock};

use pengvin_kit::pengvin_mod::phone::{App, Listing, PhoneApp};
use pengvin_kit::prelude::*;

use crate::draw::Hold;
use crate::{app, art, nav};

/// PengTube's own among the phone's apps, once it is there; 0 before.
static ID: AtomicU32 = AtomicU32::new(0);
/// Whether the phone is on its side for PengTube: the way round its pictures are to be.
static SIDE: AtomicBool = AtomicBool::new(false);
static NEWS: OnceLock<Sender<News>> = OnceLock::new();

/// What happened to PengTube on the phone, in order.
pub enum News {
    Opened,
    Closed,
    /// One of `nav`'s presses.
    Press(u8),
    /// The player turned the phone, or holds it another way than when PengTube last had it.
    Rotated(Hold),
    /// A key PengTube took, with control held or not.
    Key {
        vk: u8,
        ctrl: bool,
    },
    /// Text for the search box.
    Text(String),
    Stop,
}

/// PengTube's id on the phone, or 0.
pub fn id() -> u32 {
    ID.load(Ordering::Acquire)
}

/// How the phone is held now.
pub fn hold() -> Hold {
    if SIDE.load(Ordering::Acquire) {
        Hold::Side
    } else {
        Hold::Upright
    }
}

/// Tells PengTube's thread.
pub fn tell(news: News) {
    if let Some(to) = NEWS.get() {
        let _ = to.send(news);
    }
}

struct PengTube;

impl App for PengTube {
    fn opened(&self) {
        tell(News::Opened);
    }

    /// Every press is PengTube's, back too: it closes itself when that has nothing left to do.
    fn press(&self, press: u32, again: bool) -> bool {
        let press = press as u8;
        if goes_on(press, again, app::SLIDING.load(Ordering::Acquire)) {
            tell(News::Press(press));
        }
        true
    }

    /// From here on the phone takes pictures the other way round: none drawn before goes to it.
    fn rotated(&self, landscape: bool) {
        SIDE.store(landscape, Ordering::Release);
        tell(News::Rotated(hold()));
    }

    fn closed(&self, _why: u32) {
        tell(News::Closed);
    }
}

/// Whether `press` counts, `again` when it is a held arrow's: left and right go on only on the
/// volume, up and down always.
fn goes_on(press: u8, again: bool, sliding: bool) -> bool {
    !again || sliding || press & (nav::LEFT | nav::RIGHT) == 0
}

/// Puts PengTube on the phone.
pub fn start(session: &'static Host) -> Result<(), String> {
    let (to, news) = std::sync::mpsc::channel();
    let _ = NEWS.set(to);
    app::spawn("pengtube", move || follow(session, news))?;
    ID.store(add(session)?, Ordering::Release);
    Ok(())
}

/// Adds PengTube to the phone's apps, and gives its id. PengVIn turns the phone, with the player's
/// own key for it.
fn add(session: &Host) -> Result<u32, String> {
    let icon = art::tile();
    let listing = Listing {
        key: "pengtube",
        name: "PengTube",
        icon: Some((icon.width, icon.height, &icon.rgba)),
        flags: PhoneApp::ROTATES,
        ..Listing::default()
    };
    session
        .raw_phone_app(&listing, Arc::new(PengTube))
        .ok_or_else(|| "the phone takes no apps".into())
}

/// Does what the player asked, in order, until PengTube stops.
fn follow(session: &'static Host, news: Receiver<News>) {
    for news in news {
        match news {
            News::Opened => {
                crate::log(LogLevel::Info, "opened");
                app::opened();
            }
            News::Closed => {
                crate::log(LogLevel::Info, "closed");
                app::closed(session);
            }
            News::Press(press) => {
                if app::pressed(session, press) {
                    session.phone().close(id());
                }
            }
            News::Rotated(hold) => app::rotated(hold),
            News::Key { vk, ctrl } => app::key(session, vk, ctrl),
            News::Text(text) => app::text(&text),
            News::Stop => return,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_held_arrow_goes_on_up_and_down_and_to_the_side_only_on_the_volume() {
        let cases = [
            ("down held", nav::DOWN, true, false, true),
            ("left pressed", nav::LEFT, false, false, true),
            ("left held", nav::LEFT, true, false, false),
            ("right held", nav::RIGHT, true, false, false),
            ("right held on the volume", nav::RIGHT, true, true, true),
            ("back", nav::BACK, false, false, true),
        ];
        for (name, press, again, sliding, want) in cases {
            assert_eq!(goes_on(press, again, sliding), want, "{name}");
        }
    }
}
