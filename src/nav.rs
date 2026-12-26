//! The presses PengTube acts on, as the phone gives them: the arrows, WASD, D-pad or stick, and
//! the rest.

use pengvin_kit::pengvin_mod::phone;

pub const UP: u8 = phone::PRESS_UP as u8;
pub const DOWN: u8 = phone::PRESS_DOWN as u8;
pub const LEFT: u8 = phone::PRESS_LEFT as u8;
pub const RIGHT: u8 = phone::PRESS_RIGHT as u8;
pub const ACCEPT: u8 = phone::PRESS_ACCEPT as u8;
pub const BACK: u8 = phone::PRESS_BACK as u8;
/// The player's own: pause, and on its side have the video fill the screen or go back to its place.
pub const PAUSE: u8 = phone::PRESS_FIRST as u8;
pub const FILL: u8 = phone::PRESS_SECOND as u8;
