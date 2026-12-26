//! PengTube: a YouTube app for the title's in-game phone, as a PengVIn mod.
//!
//! It adds PengTube to PengVIn's phone, which shows its icon among the title's own and opens it.

mod app;
mod art;
mod draw;
mod feed;
mod glyph;
mod keys;
mod launch;
mod link;
mod loading;
mod marquee;
mod nav;
mod phone;
mod player;
mod screen;
mod tick;
mod ui;

use std::path::Path;
use std::sync::{OnceLock, RwLock};

use pengvin_kit::prelude::*;

/// PengVIn's host table, kept for PengTube's own threads.
static SESSION: OnceLock<Host> = OnceLock::new();

/// The host table, for threads of PengTube's own.
fn session() -> Option<&'static Host> {
    SESSION.get()
}

/// Whether PengTube has stopped. The host works no longer than that.
static STOPPED: RwLock<bool> = RwLock::new(false);

/// Does `work` with the host, unless PengTube has stopped: for threads that nobody waits for then.
/// It stops only once `work` is done.
fn with_host<R>(work: impl FnOnce(&Host) -> R) -> Option<R> {
    let stopped = STOPPED.read().unwrap_or_else(|e| e.into_inner());
    session().filter(|_| !*stopped).map(work)
}

fn set_stopped(to: bool) {
    *STOPPED.write().unwrap_or_else(|e| e.into_inner()) = to;
}

/// Logs `text`, from whichever thread, unless PengTube has stopped.
fn log(level: LogLevel, text: &str) {
    with_host(|host| host.log(level, &format!("PengTube: {text}")));
}

struct PengTube;

impl NativeMod for PengTube {
    const HAS_KEY_LISTENER: bool = true;

    fn init(host: Host) -> Result<Self, String> {
        let session = SESSION.get_or_init(|| host);
        set_stopped(false);
        app::start(Path::new(session.data_dir()), &art::pill(), &art::icon());
        phone::start(session)?;
        Ok(Self)
    }

    fn tick(&self, _frame: u32, _dt: f64, _player_ready: bool) {
        keys::tick();
    }

    fn on_key(&self, vk: u8, down: bool, repeats: u16, modifiers: u8) -> bool {
        keys::change(vk, down, repeats, modifiers)
    }

    fn shutdown(&self) {
        phone::tell(phone::News::Stop);
        app::stop();
        set_stopped(true);
    }
}

declare_mod!(PengTube);

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use pengvin_kit::pengvin_mod::phone;
    use pengvin_test::Title;

    use super::*;

    /// PengTube's own threads draw and type: what they do shows a moment later.
    #[track_caller]
    fn soon(what: &str, done: impl Fn() -> bool) {
        let began = Instant::now();
        while !done() {
            assert!(began.elapsed() < Duration::from_secs(10), "never: {what}");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    #[test]
    fn opens_types_in_the_player_s_own_layout_and_goes_by_the_switches() {
        let title = Title::builder()
            .host(|table| {
                // SAFETY: the pretend title keeps it for as long as it runs.
                let data = unsafe { table.data_dir.text(65_536) }.expect("a path");
                let file = Path::new(data).join("state.txt");
                std::fs::write(file, "background = on\nautoplay = off\nvolume = 40\n").unwrap();
            })
            .start::<PengTube>();
        assert_eq!(title.phone().apps(), ["PengTube"]);
        assert_eq!(
            app::look(|app| (app.background, app.autoplay, app.volume)),
            (true, false, 8),
            "the switches chosen before"
        );

        title.phone().open("pengtube");
        let page = [15, 15, 15, 255];
        soon("the page shows", || {
            title
                .phone()
                .screen()
                .is_some_and(|screen| screen[..4] == page)
        });

        title.phone().press(phone::PRESS_ACCEPT);
        soon("the search box takes typing", || {
            app::look(|app| app.typing.is_some())
        });
        title.press_with(VK_BACK, MOD_CTRL);
        soon("the search box is cleared", || {
            app::look(|app| app.typing.as_deref() == Some(""))
        });
        let empty = title.phone().screen();
        title.type_text("ž@ü");
        soon("what the layout gives is typed", || {
            app::look(|app| app.typing.as_deref() == Some("ž@ü"))
        });
        soon("and shows", || title.phone().screen() != empty);
        title.phone().save_png("target/pengtube.png");

        title.phone().turn();
        assert!(title.phone().is_landscape());
        let page_again = || {
            title
                .phone()
                .screen()
                .is_some_and(|screen| screen[..4] == page && screen[screen.len() - 4..] == page)
        };
        soon("the page is laid out for the side", || {
            app::look(|app| app.hold) == draw::Hold::Side && page_again()
        });
        assert_eq!(
            app::look(|app| app.typing.clone()).as_deref(),
            Some("ž@ü"),
            "turning leaves what is typed"
        );
        std::thread::sleep(Duration::from_millis(100));
        title.phone().save_png("target/pengtube-side.png");
        title.phone().turn();
        soon("and upright again", || {
            app::look(|app| app.hold) == draw::Hold::Upright && page_again()
        });

        title.type_text("penguins");
        // The press, and again after 400 and 460 ms.
        assert!(title.hold(VK_BACK, 500), "the title does not get it");
        soon("a held Backspace goes on", || {
            app::look(|app| app.typing.as_deref() == Some("ž@üpengu"))
        });

        title.phone().put_away();
        soon("the search box is left", || {
            app::look(|app| app.typing.is_none())
        });

        let video = app::stand_in();
        let saved = || std::fs::read_to_string(title.data_dir().join("state.txt")).unwrap();
        title.phone().open("pengtube");
        title.phone().press(phone::PRESS_UP);
        title.phone().press(phone::PRESS_ACCEPT);
        soon("a switch is saved", || {
            saved() == "background = on\nautoplay = on\nvolume = 40\n"
        });
        title.phone().put_away();
        std::thread::sleep(Duration::from_millis(100));
        assert!(!video().1, "with Play in BG the video plays on");

        title.phone().open("pengtube");
        title.phone().press(phone::PRESS_LEFT);
        title.phone().press(phone::PRESS_ACCEPT);
        soon("so is the other", || {
            saved() == "background = off\nautoplay = on\nvolume = 40\n"
        });
        title.phone().put_away();
        soon("without it the video stops", || video().1);
        title.phone().open("pengtube");
        soon("until PengTube opens again", || !video().1);
    }

    #[test]
    fn mod_toml_carries_the_crate_s_version() {
        let line = format!("version = \"{}\"", env!("CARGO_PKG_VERSION"));
        assert!(
            include_str!("../mod.toml").lines().any(|l| l == line),
            "mod.toml must say {line}"
        );
    }
}
