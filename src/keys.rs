//! The keyboard, for what the phone does not give an app: typing in the search box. A key PengTube
//! takes goes nowhere else, neither to the title nor to the phone. PengVIn tells what a key types
//! on the player's layout, and types it again while it is held.

use std::sync::atomic::Ordering;
use std::sync::{Mutex, MutexGuard};

use pengvin_kit::prelude::*;

use crate::app;
use crate::phone::{self, News};

/// The keys down that PengTube took.
struct Keys(Vec<u8>);

static KEYS: Mutex<Keys> = Mutex::new(Keys(Vec::new()));

fn lock() -> MutexGuard<'static, Keys> {
    KEYS.lock().unwrap_or_else(|e| e.into_inner())
}

impl Keys {
    /// `vk` goes down, again after `repeats` times, or up, `typing` while PengTube's search box
    /// takes typing. Whether PengTube has the key, and whether it is to act on it. Whose a key is
    /// stays as it was when it went down, until it is let go.
    fn change(&mut self, vk: u8, down: bool, repeats: u16, typing: bool) -> (bool, bool) {
        if !down {
            let before = self.0.len();
            self.0.retain(|&k| k != vk);
            return (self.0.len() < before, false);
        }
        if repeats > 0 {
            let ours = self.0.contains(&vk);
            return (ours, ours && typing && vk == VK_BACK);
        }
        if typing {
            self.0.push(vk);
        }
        (typing, typing)
    }
}

fn typing() -> bool {
    app::TYPING.load(Ordering::Acquire)
}

/// A key goes down or up: whether PengTube takes it.
pub fn change(vk: u8, down: bool, repeats: u16, modifiers: u8) -> bool {
    let typing = typing();
    let (ours, act) = lock().change(vk, down, repeats, typing);
    if down && typing {
        // What was typed up to this key comes before what the key does.
        tell_typed();
    }
    if act {
        let ctrl = modifiers & MOD_CTRL != 0;
        phone::tell(News::Key { vk, ctrl });
    }
    ours
}

/// A frame: what is typed goes to the search box.
pub fn tick() {
    if typing() {
        tell_typed();
    }
}

fn tell_typed() {
    let Some(session) = crate::session() else {
        return;
    };
    let mut typed = String::new();
    session.input_ext().drain_typed(&mut typed);
    // Enter and Backspace are characters too, and PengTube has them as keys.
    typed.retain(|c| !c.is_control());
    if !typed.is_empty() {
        phone::tell(News::Text(typed));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_is_whose_it_was_when_it_went_down() {
        let mut keys = Keys(Vec::new());
        // (name, key, down, repeats, typing, (PengTube's, acts))
        let steps = [
            ("w moves", b'W', true, 0, false, (false, false)),
            ("w let go", b'W', false, 0, false, (false, false)),
            (
                "enter starts typing",
                VK_RETURN,
                true,
                0,
                false,
                (false, false),
            ),
            ("still held", VK_RETURN, true, 1, true, (false, false)),
            ("let go", VK_RETURN, false, 0, true, (false, false)),
            ("w is typed", b'W', true, 0, true, (true, true)),
            ("w held", b'W', true, 1, true, (true, false)),
            ("w let go", b'W', false, 0, true, (true, false)),
            ("backspace", VK_BACK, true, 0, true, (true, true)),
            ("held, it goes on", VK_BACK, true, 1, true, (true, true)),
            ("let go", VK_BACK, false, 0, true, (true, false)),
            ("r is typed", b'R', true, 0, true, (true, true)),
            ("r let go", b'R', false, 0, true, (true, false)),
            ("enter ends typing", VK_RETURN, true, 0, true, (true, true)),
            ("held after", VK_RETURN, true, 1, false, (true, false)),
            ("let go", VK_RETURN, false, 0, false, (true, false)),
            ("r turns the phone", b'R', true, 0, false, (false, false)),
        ];
        for (name, vk, down, repeats, typing, want) in steps {
            assert_eq!(keys.change(vk, down, repeats, typing), want, "{name}");
        }
    }
}
