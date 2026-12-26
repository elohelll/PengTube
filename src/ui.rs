//! PengTube's screen while it is open: its name pill at the top, switches for playing on once
//! PengTube is closed and for playing the next video, a search box, the title of the video
//! playing, the video, and a feed of what the search found.
//! The arrows move the highlight, accept chooses, and the keyboard types into the search box.
//! With the phone on its side the feed is beside the rest, and what plays fills the screen.

use crate::art::{self, Art};
use crate::draw::{self, Hold, Rect};
use crate::feed;
use crate::glyph::{self, Glyph};
use crate::nav;

/// Where everything is on the screen, for the phone held one way.
pub struct Layout {
    pub hold: Hold,
    /// The screen's size in pixels.
    pub screen: (u32, u32),
    /// How tall text, corners and the like are next to those upright.
    tall: f32,
    /// The name pill's room at the top.
    pub header: Rect,
    /// The switches and the volume, side by side under the name pill: play on once closed, play
    /// the next, and how loud.
    background: Rect,
    autoplay: Rect,
    volume: Rect,
    search: Rect,
    /// The penguin button, at the search box's left: PengTube's icon, round on the phone.
    pub button: Rect,
    /// Where the title of the video playing shows, under the search box, as `(x, y, width,
    /// height)`. It cannot be selected.
    pub title: (u32, u32, u32, u32),
    /// The video, under the title, 16:9 as the phone shows it.
    pub video: (u32, u32),
    pub video_at: (u32, u32),
    /// The video's controls, in a row under it: play or pause, back, forward, and the next video.
    controls: Rect,
    /// The feed's left and width, and its top with nothing playing and with a video.
    feed: (f32, f32),
    feed_top: (f32, f32),
    /// A row of the feed: a thumbnail with a little room above and below.
    row: f32,
    /// A thumbnail's size: 16:9 as the phone shows it.
    pub thumb: (u32, u32),
    /// How tall the feed's text is next to that upright.
    feed_tall: f32,
}

/// The size of the video as it is decoded, which is how it shows on the upright page.
pub const VIDEO: (u32, u32) = (512, 326);

/// While a video plays, four rows of the feed show under it and the top of a fifth, so the feed
/// looks like it scrolls.
pub static UPRIGHT: Layout = Layout {
    hold: Hold::Upright,
    screen: (512, 1024),
    tall: 1.0,
    header: rect(10.0, 6.0, 492.0, 40.0),
    background: rect(16.0, 50.0, 152.0, 30.0),
    autoplay: rect(180.0, 50.0, 152.0, 30.0),
    volume: rect(344.0, 50.0, 152.0, 30.0),
    search: rect(16.0, 84.0, 480.0, 46.0),
    button: rect(24.0, 86.0, 42.0 * Hold::Upright.squeeze(), 42.0),
    title: (16, 132, 480, 22),
    video: VIDEO,
    video_at: (0, 156),
    controls: rect(16.0, 486.0, 480.0, 24.0),
    feed: (0.0, 512.0),
    feed_top: (156.0, 516.0),
    row: 120.0,
    thumb: (176, 112),
    feed_tall: 1.0,
};

/// The feed is at the right, all the way down, and the rest at the left.
pub static SIDE: Layout = Layout {
    hold: Hold::Side,
    screen: (1024, 512),
    tall: 0.77,
    header: rect(20.0, 12.0, 480.0, 36.0),
    background: rect(20.0, 56.0, 152.0, 28.0),
    autoplay: rect(184.0, 56.0, 152.0, 28.0),
    volume: rect(348.0, 56.0, 152.0, 28.0),
    search: rect(20.0, 94.0, 480.0, 40.0),
    button: rect(28.0, 96.0, 36.0 * Hold::Side.squeeze(), 36.0),
    title: (20, 140, 480, 20),
    video: (480, 238),
    video_at: (20, 166),
    controls: rect(20.0, 416.0, 480.0, 26.0),
    feed: (512.0, 512.0),
    feed_top: (6.0, 6.0),
    row: 98.0,
    thumb: (176, 88),
    feed_tall: 0.84,
};

const fn rect(x: f32, y: f32, width: f32, height: f32) -> Rect {
    Rect {
        x,
        y,
        width,
        height,
    }
}

/// The layout for the phone held as `hold`.
pub fn layout(hold: Hold) -> &'static Layout {
    match hold {
        Hold::Upright => &UPRIGHT,
        Hold::Side => &SIDE,
    }
}

/// What the screen shows of the video.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum View {
    /// The page, with the video in its place on it.
    Page(Hold),
    /// The video over the whole screen, with the phone on its side.
    Full,
}

impl View {
    pub fn hold(self) -> Hold {
        match self {
            View::Page(hold) => hold,
            View::Full => Hold::Side,
        }
    }

    /// How large the video is in it.
    pub fn video(self) -> (u32, u32) {
        match self {
            View::Page(hold) => layout(hold).video,
            View::Full => SIDE.screen,
        }
    }
}

/// The volume's steps, from silent to full, 5% each.
pub const LOUDEST: u8 = 20;
/// The volume until another is chosen: 75%.
pub const FIRST_VOLUME: u8 = 15;
const CONTROL_GAP: f32 = 12.0;
/// How far back and forward a skip goes, in seconds.
pub const SKIP: i32 = 10;
/// The room above a row's thumbnail.
const ROW_PAD: f32 = 4.0;
/// The feed asks for more once the highlight or the video playing is this many rows from its end.
const NEAR: usize = 5;
/// The longest search, in characters: room for any YouTube link, with its tracking fields.
pub const LONGEST: usize = 500;

const WHITE: [u8; 4] = [249, 249, 249, 255];
const GRAY: [u8; 4] = [170, 170, 170, 255];
pub const RED: [u8; 4] = [230, 33, 23, 255];
const FIELD: [u8; 4] = [40, 40, 40, 255];

/// A video the search found.
pub struct Entry {
    pub id: String,
    pub title: String,
    pub channel: String,
    pub length: String,
    /// How long it is, if YouTube says.
    pub seconds: Option<f64>,
    /// Its thumbnail, upright and on its side.
    pub thumb: Option<[Art; 2]>,
}

/// A thumbnail as fetched, the upright one's size, for both ways of holding the phone.
pub fn thumbs(upright: Art) -> [Art; 2] {
    let (width, height) = SIDE.thumb;
    let side = art::resize(&upright, width, height);
    [upright, side]
}

/// What the screen asks of PengTube after a press.
#[derive(Debug, PartialEq, Eq)]
pub enum Action {
    None,
    /// Something on the screen changed.
    Redraw,
    Search(String),
    /// Play the feed's entry at this index.
    Play(usize),
    Close,
    Pause,
    /// Search for penguins, a search picked at random.
    Penguins,
    /// The video fills the screen, or is back in its place.
    Fill,
    /// Whether to play on once PengTube is closed, switched.
    Background(bool),
    /// Whether the next video plays when one ends, switched.
    Autoplay(bool),
    /// The volume, turned to this step.
    Volume(u8),
    /// Skip this many seconds on, or back if below 0.
    Skip(i32),
    /// Play the feed's entry at this index, the one after the video playing.
    Next(usize),
    /// Paste what the clipboard holds into the search box.
    Paste,
}

/// The video's controls, in the order they sit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Control {
    PlayPause,
    Back,
    Forward,
    Next,
}

pub const CONTROL_ORDER: [Control; 4] = [
    Control::PlayPause,
    Control::Back,
    Control::Forward,
    Control::Next,
];

/// Where the highlight can be: the two switches and the volume side by side, the penguin button
/// and the search box side by side, or a row of the feed.
const BACKGROUND_SPOT: usize = 0;
const AUTOPLAY_SPOT: usize = 1;
const VOLUME_SPOT: usize = 2;
const PENGUIN_SPOT: usize = 3;
const SEARCH_SPOT: usize = 4;
/// The video's controls, while one plays.
const CONTROLS_SPOT: usize = 5;
const FIRST_ROW: usize = 6;

pub struct App {
    pub query: String,
    /// The search being typed, while it is.
    pub typing: Option<String>,
    pub spot: usize,
    /// The first row of the feed shown.
    top: usize,
    pub entries: Vec<Entry>,
    /// Shown in the feed's place: that a search is under way, or found nothing.
    pub note: Option<String>,
    /// What the feed's videos were searched for.
    pub searched: String,
    /// How many videos the feed's search has asked for.
    asked: usize,
    /// More videos are being fetched; a row under the feed says so.
    pub loading: bool,
    /// The search has no more to show.
    ended: bool,
    /// The id and title of the video playing, or paused.
    pub playing: Option<String>,
    pub title: Option<String>,
    pub paused: bool,
    /// The video could not be played; its place says so.
    pub failed: bool,
    /// How the player holds the phone.
    pub hold: Hold,
    /// On its side, whether what plays fills the screen or is in its place on the page.
    pub full: bool,
    pub background: bool,
    pub autoplay: bool,
    /// How loud, from 0, silent, to [`LOUDEST`].
    pub volume: u8,
    /// Accept on the volume took it: left and right turn it until accept or back lets it go.
    pub slide: bool,
    /// Which of the video's controls is highlighted, in [`CONTROL_ORDER`].
    pub control: usize,
}

impl App {
    pub fn new(query: String, background: bool, autoplay: bool, volume: u8) -> App {
        App {
            query,
            typing: None,
            spot: SEARCH_SPOT,
            top: 0,
            entries: Vec::new(),
            note: None,
            searched: String::new(),
            asked: 0,
            loading: false,
            ended: true,
            playing: None,
            title: None,
            paused: false,
            failed: false,
            hold: Hold::Upright,
            full: true,
            background,
            autoplay,
            volume: volume.min(LOUDEST),
            slide: false,
            control: 0,
        }
    }

    fn layout(&self) -> &'static Layout {
        layout(self.hold)
    }

    /// What the screen shows of the video.
    pub fn view(&self) -> View {
        let side = self.hold == Hold::Side;
        if side && self.full && self.playing.is_some() && !self.failed {
            View::Full
        } else {
            View::Page(self.hold)
        }
    }

    /// The player turned the phone: on its side, what plays fills the screen.
    pub fn rotate(&mut self, hold: Hold) {
        self.hold = hold;
        self.full = true;
        self.follow();
    }

    /// Rows of the feed that fit on the screen.
    fn rows_shown(&self) -> usize {
        let layout = self.layout();
        let room = layout.screen.1 as f32 - self.feed_top();
        (room / layout.row).floor().max(1.0) as usize
    }

    fn feed_top(&self) -> f32 {
        let (still, playing) = self.layout().feed_top;
        if self.playing.is_some() {
            playing
        } else {
            still
        }
    }

    /// Moves the feed so the highlighted row shows. Beside the rest, it stays where it is once the
    /// highlight leaves it.
    fn follow(&mut self) {
        if self.spot < FIRST_ROW {
            if self.hold == Hold::Upright {
                self.top = 0;
            }
            return;
        }
        let row = self.spot - FIRST_ROW;
        let shown = self.rows_shown();
        if row < self.top {
            self.top = row;
        } else if row >= self.top + shown {
            self.top = row + 1 - shown;
        }
    }

    /// A new search's results: the highlight goes to the first.
    pub fn found(&mut self, entries: Vec<Entry>) {
        self.note = entries.is_empty().then(|| "Nothing found".to_string());
        self.asked = feed::PAGE;
        self.loading = false;
        self.ended = entries.len() < feed::PAGE;
        self.entries = entries;
        self.top = 0;
        // The penguin button keeps the highlight, so it can be pressed again for another search,
        // and so do the video's controls.
        self.spot = if self.spot == PENGUIN_SPOT || self.spot == CONTROLS_SPOT {
            self.spot
        } else if self.entries.is_empty() {
            SEARCH_SPOT
        } else {
            FIRST_ROW
        };
    }

    /// How many videos to ask the search for, when the highlight or the video playing is near the
    /// feed's end and it has more: the feed then says it is loading until [`App::more`].
    pub fn ask_more(&mut self) -> Option<usize> {
        let near = |row: usize| row + NEAR >= self.entries.len();
        let highlighted = self.spot.checked_sub(FIRST_ROW);
        let playing = self
            .playing
            .as_ref()
            .and_then(|id| self.entries.iter().position(|e| &e.id == id));
        let wanted = highlighted.is_some_and(near) || playing.is_some_and(near);
        if !wanted || self.loading || self.ended || self.note.is_some() {
            return None;
        }
        self.loading = true;
        self.asked += feed::PAGE;
        Some(self.asked)
    }

    /// The videos a search found when asked for more: those not in the feed yet go under it, and
    /// the highlight and what shows stay. The feed's indexes of the new ones.
    pub fn more(&mut self, found: Vec<Entry>) -> std::ops::Range<usize> {
        let start = self.entries.len();
        let had: std::collections::HashSet<String> =
            self.entries.iter().map(|e| e.id.clone()).collect();
        self.entries
            .extend(found.into_iter().filter(|e| !had.contains(&e.id)));
        self.loading = false;
        self.ended = self.entries.len() == start || self.asked >= feed::most(&self.searched);
        start..self.entries.len()
    }

    /// Asking for more failed: the feed stays as it is, and stops asking.
    pub fn no_more(&mut self) {
        self.loading = false;
        self.ended = true;
    }

    /// The video at the feed's `index` plays.
    pub fn play(&mut self, index: usize) {
        let entry = self.entries.get(index);
        self.playing = entry.map(|e| e.id.clone());
        self.title = entry.map(|e| e.title.clone());
        self.paused = false;
        self.failed = false;
        self.full = true;
        self.follow();
    }

    /// The video `id` could not be played: its place says so, if it is still the one playing.
    pub fn fail(&mut self, id: &str) {
        if self.playing.as_deref() == Some(id) {
            self.failed = true;
        }
    }

    /// The feed's video after `id`, to play when `id` ends: none unless autoplay is on, `id` is
    /// the one playing and is still in the feed.
    pub fn after(&self, id: &str) -> Option<usize> {
        if !self.autoplay || self.playing.as_deref() != Some(id) {
            return None;
        }
        self.next()
    }

    /// The feed's video after the one playing, if there is one.
    fn next(&self) -> Option<usize> {
        let playing = self.playing.as_deref()?;
        let at = self.entries.iter().position(|e| e.id == playing)?;
        (at + 1 < self.entries.len()).then_some(at + 1)
    }

    /// Carries out the highlighted control.
    fn use_control(&mut self) -> Action {
        match CONTROL_ORDER[self.control.min(CONTROL_ORDER.len() - 1)] {
            Control::PlayPause if self.failed => Action::None,
            Control::PlayPause => {
                self.paused = !self.paused;
                Action::Pause
            }
            Control::Back => Action::Skip(-SKIP),
            Control::Forward => Action::Skip(SKIP),
            Control::Next => self.next().map_or(Action::None, Action::Next),
        }
    }

    /// Left turns the volume down a step and right up one, as far as it goes.
    fn turn_volume(&mut self, press: u8) -> Action {
        let turned = if press == nav::LEFT {
            self.volume.saturating_sub(1)
        } else {
            (self.volume + 1).min(LOUDEST)
        };
        if turned == self.volume {
            return Action::None;
        }
        self.volume = turned;
        Action::Volume(turned)
    }

    /// Whether left and right turn the volume.
    pub fn sliding(&self) -> bool {
        let taken = self.slide && self.spot == VOLUME_SPOT;
        taken && self.typing.is_none() && self.view() != View::Full
    }

    /// Pauses what plays, or on its side has it fill the screen or go back to its place; `None` for
    /// any other press, or with nothing playing.
    fn control(&mut self, press: u8) -> Option<Action> {
        self.playing.as_ref()?;
        match press {
            // There is nothing to pause or fill the screen with.
            nav::PAUSE | nav::FILL if self.failed => Some(Action::None),
            nav::PAUSE => {
                self.paused = !self.paused;
                Some(Action::Pause)
            }
            nav::FILL if self.hold == Hold::Side => {
                self.full = !self.full;
                Some(Action::Fill)
            }
            _ => None,
        }
    }

    /// One press of the arrows, accept, back, pause or fill, as `nav` bits.
    pub fn press(&mut self, press: u8) -> Action {
        // While typing, accept sends the search and back leaves the box, as Enter and Esc do.
        if self.typing.is_some() {
            return match press {
                nav::ACCEPT => self.key(VK_ENTER),
                nav::BACK => self.key(VK_ESCAPE),
                _ => Action::None,
            };
        }
        if let Some(action) = self.control(press) {
            return action;
        }
        // While the video fills the screen, back puts it in its place on the page and nothing else
        // moves; pause and fill came first.
        if self.view() == View::Full {
            if press == nav::BACK {
                self.full = false;
                return Action::Fill;
            }
            return Action::None;
        }
        // While the volume is taken, left and right turn it, and accept or back lets it go.
        if self.sliding() {
            return match press {
                nav::LEFT | nav::RIGHT => self.turn_volume(press),
                nav::ACCEPT | nav::BACK => {
                    self.slide = false;
                    Action::Redraw
                }
                _ => Action::None,
            };
        }
        let last = FIRST_ROW + self.entries.len();
        let playing = self.playing.is_some();
        if self.hold == Hold::Side && self.cross(press) {
            self.follow();
            return Action::Redraw;
        }
        match press {
            // Up goes to the switch above: the penguin button is under the first, the search box
            // reaches under the second.
            nav::UP if self.spot == PENGUIN_SPOT => self.spot = BACKGROUND_SPOT,
            nav::UP if self.spot == SEARCH_SPOT => self.spot = AUTOPLAY_SPOT,
            // While a video plays, its controls sit between the search box and the feed.
            nav::UP if self.spot == FIRST_ROW && playing => self.spot = CONTROLS_SPOT,
            nav::UP if self.spot == FIRST_ROW || self.spot == CONTROLS_SPOT => {
                self.spot = SEARCH_SPOT;
            }
            nav::UP if self.spot > FIRST_ROW => self.spot -= 1,
            nav::DOWN if self.spot < PENGUIN_SPOT => self.spot = SEARCH_SPOT,
            nav::DOWN if self.spot < CONTROLS_SPOT && playing => self.spot = CONTROLS_SPOT,
            nav::DOWN if self.spot < FIRST_ROW && FIRST_ROW < last => self.spot = FIRST_ROW,
            nav::LEFT if self.spot == CONTROLS_SPOT && self.control > 0 => self.control -= 1,
            nav::RIGHT if self.spot == CONTROLS_SPOT && self.control + 1 < CONTROL_ORDER.len() => {
                self.control += 1;
            }
            nav::DOWN if self.spot >= FIRST_ROW && self.spot + 1 < last => self.spot += 1,
            nav::LEFT if self.spot == AUTOPLAY_SPOT => self.spot = BACKGROUND_SPOT,
            nav::LEFT if self.spot == SEARCH_SPOT => self.spot = PENGUIN_SPOT,
            nav::RIGHT if self.spot == BACKGROUND_SPOT => self.spot = AUTOPLAY_SPOT,
            nav::RIGHT if self.spot == AUTOPLAY_SPOT => self.spot = VOLUME_SPOT,
            nav::LEFT if self.spot == VOLUME_SPOT => self.spot = AUTOPLAY_SPOT,
            nav::RIGHT if self.spot == PENGUIN_SPOT => self.spot = SEARCH_SPOT,
            nav::ACCEPT => {
                return match self.spot {
                    PENGUIN_SPOT => Action::Penguins,
                    SEARCH_SPOT => {
                        self.typing = Some(self.query.clone());
                        Action::Redraw
                    }
                    BACKGROUND_SPOT => {
                        self.background = !self.background;
                        Action::Background(self.background)
                    }
                    AUTOPLAY_SPOT => {
                        self.autoplay = !self.autoplay;
                        Action::Autoplay(self.autoplay)
                    }
                    VOLUME_SPOT => {
                        self.slide = true;
                        Action::Redraw
                    }
                    CONTROLS_SPOT => self.use_control(),
                    row => Action::Play(row - FIRST_ROW),
                };
            }
            nav::BACK => return Action::Close,
            _ => return Action::None,
        }
        self.follow();
        Action::Redraw
    }

    /// On its side, left and right also go between the feed and what is beside it. Whether `press`
    /// did.
    fn cross(&mut self, press: u8) -> bool {
        let last_control = self.control + 1 >= CONTROL_ORDER.len();
        let at_edge = match self.spot {
            VOLUME_SPOT | SEARCH_SPOT => true,
            CONTROLS_SPOT => last_control,
            _ => false,
        };
        match press {
            nav::RIGHT if at_edge && !self.entries.is_empty() => {
                self.spot = FIRST_ROW + self.top;
                true
            }
            nav::LEFT if self.spot >= FIRST_ROW => {
                self.spot = match self.playing {
                    Some(_) => CONTROLS_SPOT,
                    None => SEARCH_SPOT,
                };
                true
            }
            _ => false,
        }
    }

    /// A key pressed with Ctrl held, while the search box takes typing: V pastes, Backspace clears
    /// the box.
    pub fn chord(&mut self, vk: u8) -> Action {
        let Some(typing) = self.typing.as_mut() else {
            return Action::None;
        };
        match vk {
            VK_V => Action::Paste,
            VK_BACKSPACE if !typing.is_empty() => {
                typing.clear();
                Action::Redraw
            }
            _ => Action::None,
        }
    }

    /// Puts `text`, pasted, at the end of the search being typed, as one line and no longer than
    /// [`LONGEST`] in all. Whether the box changed.
    pub fn paste(&mut self, text: &str) -> bool {
        self.write(&crate::link::clean(text))
    }

    /// Puts `text`, typed, at the end of the search being typed, as far as it fits in [`LONGEST`].
    /// Whether the box changed.
    pub fn write(&mut self, text: &str) -> bool {
        let Some(typing) = self.typing.as_mut() else {
            return false;
        };
        let room = LONGEST.saturating_sub(typing.chars().count());
        let before = typing.len();
        typing.extend(text.chars().take(room));
        typing.len() != before
    }

    /// A key pressed on the keyboard while the search box takes typing. What it types comes to
    /// [`App::write`].
    pub fn key(&mut self, vk: u8) -> Action {
        let Some(typing) = self.typing.as_mut() else {
            return Action::None;
        };
        match vk {
            VK_ENTER => {
                let query = typing.trim().to_string();
                self.typing = None;
                if query.is_empty() {
                    return Action::Redraw;
                }
                self.query = query.clone();
                Action::Search(query)
            }
            VK_ESCAPE => {
                self.typing = None;
                Action::Redraw
            }
            VK_BACKSPACE => {
                typing.pop();
                Action::Redraw
            }
            _ => Action::None,
        }
    }

    /// The screen as it is now, over `backdrop`, with the player's name pill at the top and
    /// PengTube's icon as the penguin button.
    pub fn draw(&self, backdrop: &Art, pill: Option<&Art>, icon: Option<&Art>) -> Art {
        let layout = self.layout();
        let (hold, (width, height)) = (layout.hold, layout.screen);
        let mut canvas = draw::canvas(width, height, [15, 15, 15, 255]);
        let all = (0, i64::from(height));
        draw::picture(&mut canvas, backdrop, 0, 0, all);
        match pill {
            Some(pill) => {
                let room = layout.header;
                let x = room.x as i64 + (room.width as i64 - i64::from(pill.width)) / 2;
                let y = room.y as i64 + (room.height as i64 - i64::from(pill.height)) / 2;
                draw::picture(&mut canvas, pill, x, y, all);
            }
            None => {
                let (room, font, size) = (layout.header, draw::bold(hold), 34.0 * layout.tall);
                let name = "PengTube";
                let x = room.x + (room.width - draw::width(font, size, name)) / 2.0;
                let at = (x, room.y + room.height);
                draw::text(&mut canvas, font, size, name, at, WHITE, all);
            }
        }
        self.draw_switches(&mut canvas);
        self.draw_search(&mut canvas, icon);
        if self.playing.is_some() {
            self.draw_controls(&mut canvas);
        }
        if self.failed {
            let (font, size) = (draw::regular(hold), 22.0 * layout.tall);
            let note = "Cannot play this video";
            let ((left, top), (wide, high)) = (layout.video_at, layout.video);
            let x = left as f32 + (wide as f32 - draw::width(font, size, note)) / 2.0;
            let at = (x, (top + high / 2) as f32);
            draw::text(&mut canvas, font, size, note, at, GRAY, all);
        }
        self.draw_feed(&mut canvas);
        canvas
    }

    fn draw_search(&self, canvas: &mut Art, icon: Option<&Art>) {
        let layout = self.layout();
        let (hold, search, button) = (layout.hold, layout.search, layout.button);
        let (all, tall) = ((0, i64::from(layout.screen.1)), layout.tall);
        let (radius, thick) = (search.height / 2.0, 2.5 * tall);
        draw::fill(canvas, hold, search, radius, FIELD);
        if let Some(icon) = icon {
            let x = button.x + (button.width - icon.width as f32) / 2.0;
            let y = button.y + (button.height - icon.height as f32) / 2.0;
            draw::picture(canvas, icon, x.round() as i64, y.round() as i64, all);
        }
        if self.spot == PENGUIN_SPOT {
            let out = 3.0 * tall;
            let ring = rect(
                button.x - 3.0,
                button.y - out,
                button.width + 6.0,
                button.height + 2.0 * out,
            );
            draw::outline(canvas, hold, ring, ring.height / 2.0, thick, WHITE);
        }
        let (font, size) = (draw::regular(hold), SEARCH_TEXT * tall);
        let (left, room) = layout.search_text();
        let (shown, color) = match &self.typing {
            // The end of what is typed shows, then the cursor.
            Some(typing) => (tail(font, size, &format!("{typing}|"), room), WHITE),
            None if self.query.is_empty() => ("Search".to_string(), GRAY),
            None => {
                let shown = short_link(&self.query);
                let lines = draw::wrap(font, size, shown, room, 1);
                (lines.into_iter().next().unwrap_or_default(), WHITE)
            }
        };
        let baseline = search.y + search.height / 2.0 + 8.0 * tall;
        let at = (left, baseline);
        draw::text(canvas, font, size, &shown, at, color, all);
        if self.typing.is_some() {
            draw::outline(canvas, hold, search, radius, thick, RED);
        } else if self.spot == SEARCH_SPOT {
            draw::outline(canvas, hold, search, radius, thick, WHITE);
        }
    }

    fn draw_switches(&self, canvas: &mut Art) {
        let layout = self.layout();
        let spots = [
            (
                layout.background,
                "Play in BG",
                self.background,
                BACKGROUND_SPOT,
            ),
            (layout.autoplay, "Autoplay", self.autoplay, AUTOPLAY_SPOT),
        ];
        for (rect, words, on, spot) in spots {
            draw_switch(canvas, layout, rect, words, on, self.spot == spot);
        }
        draw_slider(
            canvas,
            layout,
            layout.volume,
            "Volume",
            self.volume,
            self.spot == VOLUME_SPOT,
            self.sliding(),
        );
    }

    /// The video's controls, each an icon in its share of the row, the skips with how far they
    /// go beside them; the one highlighted outlined.
    fn draw_controls(&self, canvas: &mut Art) {
        let layout = self.layout();
        let (hold, controls, tall) = (layout.hold, layout.controls, layout.tall);
        let all = (0, i64::from(layout.screen.1));
        let count = CONTROL_ORDER.len() as f32;
        let wide = (controls.width - CONTROL_GAP * (count - 1.0)) / count;
        let seconds = SKIP.to_string();
        // On its side the row is a little taller for its text, and the glyphs as wide as upright.
        let (font, size) = (draw::regular(hold), 14.0 * tall.max(0.9));
        let glyph_size = (13.0, 13.0 * tall);
        for (n, control) in CONTROL_ORDER.into_iter().enumerate() {
            let rect = Rect {
                x: controls.x + n as f32 * (wide + CONTROL_GAP),
                width: wide,
                ..controls
            };
            draw::fill(canvas, hold, rect, rect.height / 2.0, FIELD);
            let glyph = match control {
                Control::PlayPause if self.paused => Glyph::Play,
                Control::PlayPause => Glyph::Pause,
                Control::Back => Glyph::Back,
                Control::Forward => Glyph::Forward,
                Control::Next => Glyph::Next,
            };
            let words = matches!(control, Control::Back | Control::Forward);
            let text = draw::width(font, size, &seconds);
            let gap = 5.0;
            let span = glyph_size.0 + if words { gap + text } else { 0.0 };
            let left = rect.x + (rect.width - span) / 2.0;
            let middle = rect.y + rect.height / 2.0;
            let [r, g, b, _] = WHITE;
            let width = canvas.width as usize;
            glyph::draw(
                &mut canvas.rgba,
                width,
                glyph,
                (left + glyph_size.0 / 2.0, middle),
                glyph_size,
                [r, g, b],
                1.0,
            );
            if words {
                let at = (left + glyph_size.0 + gap, middle + size * 0.35);
                draw::text(canvas, font, size, &seconds, at, WHITE, all);
            }
            if self.spot == CONTROLS_SPOT && self.control == n {
                draw::outline(canvas, hold, rect, rect.height / 2.0, 2.5 * tall, WHITE);
            }
        }
    }

    fn draw_feed(&self, canvas: &mut Art) {
        let layout = self.layout();
        let (hold, tall) = (layout.hold, layout.feed_tall);
        let (regular, bold) = (draw::regular(hold), draw::bold(hold));
        let ((left, wide), top) = (layout.feed, self.feed_top());
        let bottom = layout.screen.1;
        let clip = (top as i64, i64::from(bottom));
        let centered = |canvas: &mut Art, size: f32, words: &str, y: f32| {
            let x = left + (wide - draw::width(regular, size, words)) / 2.0;
            draw::text(canvas, regular, size, words, (x, y), GRAY, clip);
        };
        if let Some(note) = &self.note {
            centered(canvas, 22.0 * tall, note, top + 60.0);
            return;
        }
        let thumb = (layout.thumb.0 as f32, layout.thumb.1 as f32);
        for (row, entry) in self.entries.iter().enumerate().skip(self.top) {
            let y = top + (row - self.top) as f32 * layout.row;
            if y >= bottom as f32 {
                break;
            }
            let thumb_at = (left + 12.0, y + ROW_PAD);
            match &entry.thumb {
                Some([upright, side]) => {
                    let thumb = match hold {
                        Hold::Upright => upright,
                        Hold::Side => side,
                    };
                    draw::picture(canvas, thumb, thumb_at.0 as i64, thumb_at.1 as i64, clip);
                }
                None => {
                    let place = rect(thumb_at.0, thumb_at.1.floor(), thumb.0, thumb.1);
                    draw::fill(canvas, hold, place, 0.0, FIELD);
                }
            }
            if !entry.length.is_empty() {
                let size = 14.0 * tall;
                let w = draw::width(bold, size, &entry.length);
                let tag = rect(
                    thumb_at.0 + thumb.0 - w - 12.0,
                    thumb_at.1 + thumb.1 - 22.0 * tall,
                    w + 8.0,
                    18.0 * tall,
                );
                draw::fill(canvas, hold, tag, 4.0 * tall, [0, 0, 0, 200]);
                let at = (tag.x + 4.0, tag.y + 14.0 * tall);
                draw::text(canvas, bold, size, &entry.length, at, WHITE, clip);
            }
            let x = thumb_at.0 + thumb.0 + 14.0;
            let room = left + wide - x - 12.0;
            let (size, step) = (19.0 * tall, 24.0 * tall);
            let lines = draw::wrap(bold, size, &entry.title, room, 3);
            for (n, line) in lines.iter().enumerate() {
                let at = (x, y + 28.0 * tall + n as f32 * step);
                draw::text(canvas, bold, size, line, at, WHITE, clip);
            }
            let under = draw::wrap(regular, 15.0 * tall, &entry.channel, room, 1);
            if let Some(channel) = under.first() {
                let at = (x, y + 30.0 * tall + lines.len() as f32 * step);
                draw::text(canvas, regular, 15.0 * tall, channel, at, GRAY, clip);
            }
            let around = rect(left + 4.0, y + 1.0, wide - 8.0, layout.row - 2.0);
            let highlighted = self.spot == FIRST_ROW + row;
            if highlighted {
                draw::outline(canvas, hold, around, 12.0 * tall, 3.0 * tall, WHITE);
            }
            // The video playing has a thin red border; on the highlighted row it sits just inside
            // the highlight, so both show.
            if self.playing.as_deref() == Some(entry.id.as_str()) {
                let (ring, radius) = if highlighted {
                    let inset = Rect {
                        x: around.x + hold.squeeze(),
                        y: around.y + 1.0,
                        width: around.width - 2.0 * hold.squeeze(),
                        height: around.height - 2.0,
                    };
                    (inset, 11.0 * tall)
                } else {
                    (around, 12.0 * tall)
                };
                draw::outline(canvas, hold, ring, radius, 2.0 * tall, RED);
            }
        }
        if self.loading {
            let y = top + self.entries.len().saturating_sub(self.top) as f32 * layout.row;
            centered(canvas, 19.0 * tall, "Loading…", y + 40.0);
        }
    }
}

/// A switch in `rect`: its words, then the switch itself beside them, red and to the right when
/// `on`, both centered, and outlined when `selected`.
fn draw_switch(
    canvas: &mut Art,
    layout: &Layout,
    rect: Rect,
    words: &str,
    on: bool,
    selected: bool,
) {
    let (hold, tall) = (layout.hold, layout.tall);
    let all = (0, i64::from(layout.screen.1));
    let (font, size) = (draw::regular(hold), 18.0 * tall);
    let (wide, gap, track_width) = (draw::width(font, size, words), 12.0, 46.0);
    let left = rect.x + (rect.width - wide - gap - track_width) / 2.0;
    let at = (left, rect.y + rect.height / 2.0 + 6.0 * tall);
    draw::text(canvas, font, size, words, at, WHITE, all);
    let track = Rect {
        x: left + wide + gap,
        y: rect.y + (rect.height - 20.0 * tall) / 2.0,
        width: track_width,
        height: 20.0 * tall,
    };
    let color = if on { RED } else { [90, 90, 90, 255] };
    draw::fill(canvas, hold, track, 10.0 * tall, color);
    let knob = Rect {
        x: if on {
            track.x + track.width - 20.0
        } else {
            track.x + 2.0
        },
        y: track.y + tall,
        width: 18.0,
        height: 18.0 * tall,
    };
    draw::fill(canvas, hold, knob, 9.0 * tall, WHITE);
    if selected {
        draw::outline(canvas, hold, rect, rect.height / 2.0, 2.5 * tall, WHITE);
    }
}

/// A slider in `rect`: its words, then a track filled red up to `step` of [`LOUDEST`] with the knob
/// there, both centered, and outlined when `selected`.
/// `taken` rings the knob in the highlight's place: left and right turn it.
fn draw_slider(
    canvas: &mut Art,
    layout: &Layout,
    rect: Rect,
    words: &str,
    step: u8,
    selected: bool,
    taken: bool,
) {
    let (hold, tall) = (layout.hold, layout.tall);
    let all = (0, i64::from(layout.screen.1));
    let (font, size) = (draw::regular(hold), 18.0 * tall);
    let (wide, gap, track_width) = (draw::width(font, size, words), 12.0, 56.0);
    let left = rect.x + (rect.width - wide - gap - track_width) / 2.0;
    let at = (left, rect.y + rect.height / 2.0 + 6.0 * tall);
    draw::text(canvas, font, size, words, at, WHITE, all);
    let track = Rect {
        x: left + wide + gap,
        y: rect.y + (rect.height - 6.0 * tall) / 2.0,
        width: track_width,
        height: 6.0 * tall,
    };
    draw::fill(canvas, hold, track, 3.0 * tall, [90, 90, 90, 255]);
    // The knob's middle goes from one end of the track to the other, its edges staying on it.
    let middle = 9.0 + (track.width - 18.0) * f32::from(step) / f32::from(LOUDEST);
    let filled = Rect {
        width: middle,
        ..track
    };
    draw::fill(canvas, hold, filled, 3.0 * tall, RED);
    let knob = Rect {
        x: track.x + middle - 9.0,
        y: rect.y + (rect.height - 18.0 * tall) / 2.0,
        width: 18.0,
        height: 18.0 * tall,
    };
    draw::fill(canvas, hold, knob, 9.0 * tall, WHITE);
    if taken {
        let ring = Rect {
            x: knob.x - 4.0,
            y: knob.y - 4.0 * tall,
            width: knob.width + 8.0,
            height: knob.height + 8.0 * tall,
        };
        draw::outline(canvas, hold, ring, ring.height / 2.0, 2.0 * tall, WHITE);
    }
    if selected && !taken {
        draw::outline(canvas, hold, rect, rect.height / 2.0, 2.5 * tall, WHITE);
    }
}

/// How loud a volume step plays: its share of full, squared, as loudness is heard.
pub fn gain(step: u8) -> f32 {
    (f32::from(step.min(LOUDEST)) / f32::from(LOUDEST)).powi(2)
}

pub const VK_BACKSPACE: u8 = 0x08;
pub const VK_ENTER: u8 = 0x0d;
pub const VK_ESCAPE: u8 = 0x1b;
pub const VK_V: u8 = 0x56;

/// As much of the end of `text` as fits in `room` at `size`.
fn tail(font: draw::Type, size: f32, text: &str, room: f32) -> String {
    let mut start = text.len();
    for (at, _) in text.char_indices().rev() {
        if draw::width(font, size, &text[at..]) > room {
            break;
        }
        start = at;
    }
    text[start..].to_string()
}

/// A search as the box shows it once searched: a link without its `https://www.`, and only as
/// much as could ever fit, as the box cuts it to fit with an ellipsis.
fn short_link(query: &str) -> &str {
    let lower = query.get(..8).unwrap_or(query).to_ascii_lowercase();
    let mut shown = query;
    for scheme in ["https://", "http://"] {
        if lower.starts_with(scheme) {
            shown = &shown[scheme.len()..];
        }
    }
    if shown
        .get(..4)
        .is_some_and(|w| w.eq_ignore_ascii_case("www."))
    {
        shown = &shown[4..];
    }
    let end = shown
        .char_indices()
        .nth(120)
        .map_or(shown.len(), |(at, _)| at);
    &shown[..end]
}

/// The size of the search box's text.
const SEARCH_TEXT: f32 = 22.0;

impl Layout {
    /// Where the search box's text starts, and how wide it may be.
    fn search_text(&self) -> (f32, f32) {
        let left = self.button.x + self.button.width + 14.0;
        (left, self.search.x + self.search.width - left - 24.0)
    }
}

/// Searches for penguins: one picked at random the first time PengTube opens, and each time the
/// penguin button is pressed. They are in `penguins.txt`, one to a line.
pub fn penguins() -> Vec<&'static str> {
    include_str!("../penguins.txt")
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(id: &str) -> Entry {
        Entry {
            id: id.to_string(),
            title: format!("video {id}"),
            channel: "someone".into(),
            length: "1:00".into(),
            seconds: None,
            thumb: None,
        }
    }

    #[test]
    fn a_video_that_cannot_play_says_so_in_its_place_until_another_plays() {
        let mut app = app_with(5);
        app.play(1);
        // Whether anything is drawn where the video goes.
        let says = |app: &App| {
            let (page, layout) = (page(app), app.layout());
            let ((left, top), (width, height)) = (layout.video_at, layout.video);
            let mut rows = top..top + height;
            rows.any(|y| (left..left + width).any(|x| page.at(x.into(), y.into()) != BLANK))
        };
        for hold in [Hold::Upright, Hold::Side] {
            app.rotate(hold);
            app.play(1);
            let id = app.playing.clone().unwrap();
            let shown = app.view();
            app.fail("another");
            assert_eq!(app.view(), shown, "{hold:?}: one no longer playing");
            assert!(!says(&app), "{hold:?}: nothing while it plays");
            app.fail(&id);
            assert_eq!(app.view(), View::Page(hold));
            assert!(says(&app), "{hold:?}: it says so");
            for press in [nav::PAUSE, nav::FILL] {
                assert_eq!(app.press(press), Action::None);
            }
            assert_eq!((app.paused, app.view()), (false, View::Page(hold)));
            app.play(2);
            assert!(!says(&app), "{hold:?}: gone with the next");
        }
    }

    const BLANK: [u8; 4] = [15, 15, 15, 255];

    fn page(app: &App) -> Art {
        let (width, height) = app.layout().screen;
        app.draw(&draw::canvas(width, height, BLANK), None, None)
    }

    fn app_with(rows: usize) -> App {
        let mut app = App::new("penguins".into(), false, true, LOUDEST);
        app.found((0..rows).map(|n| entry(&n.to_string())).collect());
        app
    }

    #[test]
    fn the_highlight_moves_through_the_switches_the_search_box_and_the_feed() {
        let (bg, auto) = (BACKGROUND_SPOT, AUTOPLAY_SPOT);
        let cases = [
            ("right to autoplay", bg, nav::RIGHT, auto),
            ("left back to play in BG", auto, nav::LEFT, bg),
            ("not past play in BG", bg, nav::LEFT, bg),
            ("right to the volume", auto, nav::RIGHT, VOLUME_SPOT),
            ("left back to autoplay", VOLUME_SPOT, nav::LEFT, auto),
            (
                "nothing right of the volume",
                VOLUME_SPOT,
                nav::RIGHT,
                VOLUME_SPOT,
            ),
            ("nothing above the switches", auto, nav::UP, auto),
            (
                "nothing above the volume",
                VOLUME_SPOT,
                nav::UP,
                VOLUME_SPOT,
            ),
            ("down from play in BG", bg, nav::DOWN, SEARCH_SPOT),
            ("down from autoplay", auto, nav::DOWN, SEARCH_SPOT),
            ("down from the volume", VOLUME_SPOT, nav::DOWN, SEARCH_SPOT),
            ("up from the penguin button", PENGUIN_SPOT, nav::UP, bg),
            ("up from the search box", SEARCH_SPOT, nav::UP, auto),
            (
                "left to the penguin button",
                SEARCH_SPOT,
                nav::LEFT,
                PENGUIN_SPOT,
            ),
            (
                "right back to the search box",
                PENGUIN_SPOT,
                nav::RIGHT,
                SEARCH_SPOT,
            ),
            (
                "down from the search box",
                SEARCH_SPOT,
                nav::DOWN,
                FIRST_ROW,
            ),
            (
                "down from the penguin button",
                PENGUIN_SPOT,
                nav::DOWN,
                FIRST_ROW,
            ),
            ("down the feed", FIRST_ROW, nav::DOWN, FIRST_ROW + 1),
            (
                "not past the last row",
                FIRST_ROW + 4,
                nav::DOWN,
                FIRST_ROW + 4,
            ),
            ("up to the search box", FIRST_ROW, nav::UP, SEARCH_SPOT),
            ("up the feed", FIRST_ROW + 2, nav::UP, FIRST_ROW + 1),
            (
                "sideways does nothing in the feed",
                FIRST_ROW,
                nav::LEFT,
                FIRST_ROW,
            ),
        ];
        for (name, from, press, want) in cases {
            let mut app = app_with(5);
            app.spot = from;
            app.press(press);
            assert_eq!(app.spot, want, "{name}");
        }
        let mut empty = app_with(0);
        empty.spot = SEARCH_SPOT;
        empty.press(nav::DOWN);
        assert_eq!(empty.spot, SEARCH_SPOT, "no feed to go down to");
    }

    #[test]
    fn while_a_video_plays_its_controls_sit_between_the_search_box_and_the_feed() {
        let cases = [
            (
                "down from the search box",
                SEARCH_SPOT,
                0,
                nav::DOWN,
                CONTROLS_SPOT,
                0,
            ),
            (
                "down from the penguin",
                PENGUIN_SPOT,
                0,
                nav::DOWN,
                CONTROLS_SPOT,
                0,
            ),
            (
                "down to the feed",
                CONTROLS_SPOT,
                2,
                nav::DOWN,
                FIRST_ROW,
                2,
            ),
            ("up from the feed", FIRST_ROW, 0, nav::UP, CONTROLS_SPOT, 0),
            (
                "up to the search box",
                CONTROLS_SPOT,
                1,
                nav::UP,
                SEARCH_SPOT,
                1,
            ),
            (
                "right along them",
                CONTROLS_SPOT,
                1,
                nav::RIGHT,
                CONTROLS_SPOT,
                2,
            ),
            (
                "left along them",
                CONTROLS_SPOT,
                1,
                nav::LEFT,
                CONTROLS_SPOT,
                0,
            ),
            (
                "not right past the last",
                CONTROLS_SPOT,
                3,
                nav::RIGHT,
                CONTROLS_SPOT,
                3,
            ),
            (
                "not left past the first",
                CONTROLS_SPOT,
                0,
                nav::LEFT,
                CONTROLS_SPOT,
                0,
            ),
        ];
        for (name, from, control, press, spot, want) in cases {
            let mut app = app_with(5);
            app.play(1);
            app.spot = from;
            app.control = control;
            app.press(press);
            assert_eq!((app.spot, app.control), (spot, want), "{name}");
        }
        let mut stopped = app_with(5);
        stopped.spot = SEARCH_SPOT;
        stopped.press(nav::DOWN);
        assert_eq!(stopped.spot, FIRST_ROW, "no controls while nothing plays");
        stopped.press(nav::UP);
        assert_eq!(stopped.spot, SEARCH_SPOT, "nor on the way back up");
    }

    #[test]
    fn the_video_s_controls_pause_skip_and_play_the_next() {
        let cases = [
            ("pause", 1, Control::PlayPause, Action::Pause, true),
            ("back", 1, Control::Back, Action::Skip(-SKIP), false),
            ("forward", 1, Control::Forward, Action::Skip(SKIP), false),
            ("the next", 1, Control::Next, Action::Next(2), false),
            ("none after the last", 4, Control::Next, Action::None, false),
        ];
        for (name, playing, control, want, paused) in cases {
            let mut app = app_with(5);
            app.play(playing);
            app.spot = CONTROLS_SPOT;
            app.control = CONTROL_ORDER.iter().position(|c| *c == control).unwrap();
            assert_eq!(app.press(nav::ACCEPT), want, "{name}");
            assert_eq!(app.paused, paused, "{name}: paused");
        }
        let mut app = app_with(5);
        app.play(1);
        app.spot = CONTROLS_SPOT;
        app.press(nav::ACCEPT);
        app.press(nav::ACCEPT);
        assert!(!app.paused, "a second press plays on");
    }

    #[test]
    fn accept_does_what_the_highlight_is_on() {
        let cases = [
            ("a row plays", FIRST_ROW + 2, Action::Play(2)),
            (
                "play in BG switches",
                BACKGROUND_SPOT,
                Action::Background(true),
            ),
            ("autoplay switches", AUTOPLAY_SPOT, Action::Autoplay(false)),
            ("the search box takes typing", SEARCH_SPOT, Action::Redraw),
            (
                "the penguin button searches",
                PENGUIN_SPOT,
                Action::Penguins,
            ),
        ];
        for (name, spot, want) in cases {
            let mut app = app_with(5);
            app.spot = spot;
            assert_eq!(app.press(nav::ACCEPT), want, "{name}");
        }
        let mut app = app_with(5);
        assert_eq!(app.press(nav::BACK), Action::Close, "back closes");
    }

    #[test]
    fn new_results_keep_the_highlight_only_on_the_penguin_button_and_the_video_s_controls() {
        let cases = [
            ("controls, results", CONTROLS_SPOT, 5, CONTROLS_SPOT),
            ("penguin button, results", PENGUIN_SPOT, 5, PENGUIN_SPOT),
            ("penguin button, nothing", PENGUIN_SPOT, 0, PENGUIN_SPOT),
            ("search box, results", SEARCH_SPOT, 5, FIRST_ROW),
            ("search box, nothing", SEARCH_SPOT, 0, SEARCH_SPOT),
        ];
        for (name, spot, rows, want) in cases {
            let mut app = app_with(5);
            app.spot = spot;
            app.found((0..rows).map(|n| entry(&n.to_string())).collect());
            assert_eq!(app.spot, want, "{name}");
        }
    }

    #[test]
    fn the_video_after_the_one_that_ends_plays_next() {
        let cases = [
            ("the next in the feed", 2, "2", Some(3)),
            ("none after the last", 4, "4", None),
            ("not one that no longer plays", 2, "1", None),
        ];
        for (name, playing, ended, want) in cases {
            let mut app = app_with(5);
            app.play(playing);
            assert_eq!(app.after(ended), want, "{name}");
        }
        let mut app = app_with(5);
        app.play(2);
        app.found(vec![entry("7"), entry("8")]);
        assert_eq!(app.after("2"), None, "not once the feed changed");
        let mut app = app_with(5);
        app.play(2);
        app.autoplay = false;
        assert_eq!(app.after("2"), None, "not with autoplay off");
    }

    #[test]
    fn left_and_right_hold_on_the_volume_only_where_they_turn_it() {
        type Set = fn(&mut App);
        let cases: [(&str, usize, Set, bool); 5] = [
            ("taken", VOLUME_SPOT, |app| app.slide = true, true),
            ("on the volume, not taken", VOLUME_SPOT, |_| {}, false),
            (
                "typing",
                VOLUME_SPOT,
                |app| {
                    app.slide = true;
                    app.typing = Some(String::new());
                },
                false,
            ),
            (
                "full screen",
                VOLUME_SPOT,
                |app| {
                    app.play(0);
                    app.slide = true;
                    app.rotate(Hold::Side);
                },
                false,
            ),
            ("on autoplay", AUTOPLAY_SPOT, |app| app.slide = true, false),
        ];
        for (name, spot, set, want) in cases {
            let mut app = app_with(3);
            set(&mut app);
            app.spot = spot;
            assert_eq!(app.sliding(), want, "{name}");
            let turned = matches!(app.press(nav::LEFT), Action::Volume(_));
            assert_eq!(turned, want, "{name}: left turns the volume");
        }
    }

    #[test]
    fn accept_takes_the_volume_and_accept_or_back_lets_it_go() {
        let mut app = App::new("penguins".into(), false, true, 10);
        app.spot = VOLUME_SPOT;
        // (name, press, action, volume, taken)
        let steps = [
            ("accept takes it", nav::ACCEPT, Action::Redraw, 10, true),
            ("left turns it down", nav::LEFT, Action::Volume(9), 9, true),
            (
                "right turns it up",
                nav::RIGHT,
                Action::Volume(10),
                10,
                true,
            ),
            ("up stays on it", nav::UP, Action::None, 10, true),
            ("down stays on it", nav::DOWN, Action::None, 10, true),
            ("accept lets it go", nav::ACCEPT, Action::Redraw, 10, false),
            (
                "accept takes it again",
                nav::ACCEPT,
                Action::Redraw,
                10,
                true,
            ),
            (
                "back lets it go, not closing",
                nav::BACK,
                Action::Redraw,
                10,
                false,
            ),
        ];
        for (name, press, action, volume, taken) in steps {
            assert_eq!(app.press(press), action, "{name}");
            assert_eq!(
                (app.volume, app.slide, app.spot),
                (volume, taken, VOLUME_SPOT),
                "{name}"
            );
        }
        assert_eq!(
            app.press(nav::LEFT),
            Action::Redraw,
            "left moves once let go"
        );
        assert_eq!(
            app.spot, AUTOPLAY_SPOT,
            "left moves to autoplay once let go"
        );
    }

    #[test]
    fn left_and_right_on_the_volume_turn_it_down_and_up_as_far_as_it_goes() {
        let cases = [
            ("down a step", 6, nav::LEFT, 5, Action::Volume(5)),
            ("up a step", 6, nav::RIGHT, 7, Action::Volume(7)),
            ("not below silent", 0, nav::LEFT, 0, Action::None),
            ("not above full", LOUDEST, nav::RIGHT, LOUDEST, Action::None),
        ];
        for (name, volume, press, want, action) in cases {
            let mut app = App::new("penguins".into(), false, true, volume);
            app.spot = VOLUME_SPOT;
            app.slide = true;
            assert_eq!(app.press(press), action, "{name}");
            assert_eq!((app.volume, app.spot), (want, VOLUME_SPOT), "{name}");
        }
        assert_eq!(
            App::new("x".into(), false, true, 200).volume,
            LOUDEST,
            "a saved step past full"
        );
    }

    #[test]
    fn the_volume_plays_silent_to_full_and_louder_at_each_step() {
        assert_eq!((gain(0), gain(LOUDEST)), (0.0, 1.0));
        for step in 1..=LOUDEST {
            assert!(gain(step) > gain(step - 1), "step {step} is louder");
        }
        assert!(gain(LOUDEST / 2) < 0.5, "half way plays quieter than half");
    }

    #[test]
    fn the_feed_asks_for_more_only_near_its_end_and_once_at_a_time() {
        let full = feed::PAGE;
        let cases = [
            ("highlight far from the end", full, FIRST_ROW, None, None),
            (
                "highlight near the end",
                full,
                FIRST_ROW + full - NEAR,
                None,
                Some(2 * full),
            ),
            (
                "video playing near the end",
                full,
                SEARCH_SPOT,
                Some(full - 1),
                Some(2 * full),
            ),
            (
                "a search that found less than a page",
                full - 1,
                FIRST_ROW + full - 2,
                None,
                None,
            ),
        ];
        for (name, rows, spot, playing, want) in cases {
            let mut app = app_with(rows);
            if let Some(index) = playing {
                app.play(index);
            }
            app.spot = spot;
            assert_eq!(app.ask_more(), want, "{name}");
            assert_eq!(app.loading, want.is_some(), "{name}: says it is loading");
            assert_eq!(app.ask_more(), None, "{name}: not again while loading");
        }
    }

    #[test]
    fn more_videos_go_under_the_feed_and_the_highlight_and_scroll_stay() {
        let mut app = app_with(feed::PAGE);
        for _ in 0..feed::PAGE {
            app.press(nav::DOWN);
        }
        let (spot, top) = (app.spot, app.top);
        assert!(top > 0, "scrolled");
        assert!(app.ask_more().is_some());
        let found: Vec<Entry> = (0..2 * feed::PAGE).map(|n| entry(&n.to_string())).collect();
        let added = app.more(found);
        assert_eq!(
            added,
            feed::PAGE..2 * feed::PAGE,
            "only the new ones are added"
        );
        assert_eq!((app.spot, app.top, app.loading), (spot, top, false));
        app.press(nav::DOWN);
        assert_eq!(app.spot, spot + 1, "the highlight goes on into them");
    }

    #[test]
    fn the_feed_stops_asking_at_its_most_when_nothing_new_comes_or_asking_fails() {
        let page = |from: usize| {
            (from..from + feed::PAGE)
                .map(|n| entry(&n.to_string()))
                .collect()
        };
        let at_end = |app: &mut App| app.spot = FIRST_ROW + app.entries.len() - 1;
        let mut app = app_with(feed::PAGE);
        let mut pages = 1;
        for _ in 0..feed::MOST {
            at_end(&mut app);
            let Some(count) = app.ask_more() else { break };
            app.more(page(app.entries.len()));
            pages += 1;
            assert_eq!(count, pages * feed::PAGE);
        }
        assert_eq!(app.entries.len(), feed::MOST, "stops at the most");
        let mut app = app_with(feed::PAGE);
        at_end(&mut app);
        app.ask_more();
        assert!(app.more(page(0)).is_empty());
        at_end(&mut app);
        assert_eq!(app.ask_more(), None, "nothing new came");
        let mut app = app_with(feed::PAGE);
        at_end(&mut app);
        app.ask_more();
        app.no_more();
        assert_eq!(
            (app.loading, app.ask_more()),
            (false, None),
            "asking failed"
        );
    }

    #[test]
    fn the_feed_scrolls_to_keep_the_highlight_shown() {
        let mut app = app_with(30);
        let shown = app.rows_shown();
        for _ in 0..shown + 3 {
            app.press(nav::DOWN);
        }
        let row = app.spot - FIRST_ROW;
        assert!(row >= app.top && row < app.top + shown, "the row is shown");
        assert!(app.top > 0, "the feed moved");
        for _ in 0..40 {
            app.press(nav::UP);
        }
        assert_eq!((app.spot, app.top), (AUTOPLAY_SPOT, 0), "back at the top");
    }

    #[test]
    fn typing_edits_the_search_until_enter_or_escape() {
        let mut app = app_with(3);
        app.spot = SEARCH_SPOT;
        app.press(nav::ACCEPT);
        assert_eq!(
            app.typing.as_deref(),
            Some("penguins"),
            "starts from the search"
        );
        app.key(VK_BACKSPACE);
        app.write("S !");
        assert_eq!(app.typing.as_deref(), Some("penguinS !"));
        assert_eq!(
            app.press(nav::DOWN),
            Action::None,
            "the arrows wait while typing"
        );
        assert_eq!(app.key(VK_ENTER), Action::Search("penguinS !".into()));
        assert_eq!(
            (app.typing.as_deref(), app.query.as_str()),
            (None, "penguinS !")
        );

        app.press(nav::ACCEPT);
        app.write("x");
        app.key(VK_ESCAPE);
        assert_eq!(
            (app.typing.as_deref(), app.query.as_str()),
            (None, "penguinS !"),
            "escape keeps the search as it was"
        );
    }

    #[test]
    fn a_sends_the_search_and_b_leaves_it_as_enter_and_esc_do() {
        let cases = [
            (
                "A sends",
                nav::ACCEPT,
                Action::Search("penguinsx".into()),
                "penguinsx",
            ),
            ("B leaves", nav::BACK, Action::Redraw, "penguins"),
        ];
        for (name, press, want, query) in cases {
            let mut app = app_with(3);
            app.spot = SEARCH_SPOT;
            app.press(nav::ACCEPT);
            app.write("x");
            assert_eq!(app.press(press), want, "{name}");
            assert_eq!(
                (app.typing.as_deref(), app.query.as_str()),
                (None, query),
                "{name}: the box is left"
            );
        }
    }

    #[test]
    fn ctrl_v_pastes_one_clean_line_up_to_the_longest_and_ctrl_backspace_clears() {
        let mut app = app_with(3);
        assert_eq!(app.chord(VK_V), Action::None, "not while not typing");
        assert!(!app.paste("x"), "nothing to paste into");
        app.spot = SEARCH_SPOT;
        app.press(nav::ACCEPT);
        app.chord(VK_BACKSPACE);
        assert_eq!(app.typing.as_deref(), Some(""), "cleared");
        assert_eq!(app.chord(VK_V), Action::Paste);
        assert!(app.paste("  https://youtu.be/dQw4w9WgXcQ\r\n"));
        assert_eq!(app.typing.as_deref(), Some("https://youtu.be/dQw4w9WgXcQ"));
        assert_eq!(app.chord(b'X'), Action::None, "other chords type nothing");
        app.chord(VK_BACKSPACE);
        assert!(app.paste(&"a".repeat(2 * LONGEST)));
        assert_eq!(
            app.typing.as_ref().map(|t| t.chars().count()),
            Some(LONGEST)
        );
        assert!(!app.paste("more"), "full");
        assert!(!app.write("a"), "typing stops at the longest too");
        app.chord(VK_BACKSPACE);
        app.paste("one\ntwo\u{1b}three");
        assert_eq!(app.typing.as_deref(), Some("one two three"));
    }

    #[test]
    fn a_long_link_shows_its_end_while_typed_and_its_start_once_searched() {
        let link = format!("https://www.youtube.com/playlist?list={}", "x".repeat(400));
        let mut app = app_with(3);
        app.spot = SEARCH_SPOT;
        app.press(nav::ACCEPT);
        app.chord(VK_BACKSPACE);
        app.paste(&link);
        let (font, (_, room)) = (draw::regular(Hold::Upright), UPRIGHT.search_text());
        let shown = tail(font, SEARCH_TEXT, &format!("{link}|"), room);
        assert!(shown.ends_with("xx|") && shown.len() < 60, "{shown}");
        assert_eq!(app.key(VK_ENTER), Action::Search(link.clone()));
        assert!(short_link(&link).starts_with("youtube.com/playlist?list=xx"));
        assert!(short_link(&link).chars().count() <= 120);
        assert_eq!(short_link("penguins"), "penguins");
        page(&app);
    }

    #[test]
    fn what_plays_fills_the_screen_once_the_phone_is_on_its_side() {
        let (upright, side) = (View::Page(Hold::Upright), View::Page(Hold::Side));
        let mut app = app_with(5);
        assert_eq!(app.view(), upright);
        app.rotate(Hold::Side);
        assert_eq!(app.view(), side, "nothing plays: the page");
        app.play(0);
        assert_eq!(app.view(), View::Full, "chosen on its side");
        app.rotate(Hold::Upright);
        assert_eq!(app.view(), upright);
        app.rotate(Hold::Side);
        assert_eq!(app.view(), View::Full, "turned while it plays");
        app.press(nav::BACK);
        assert_eq!(app.view(), side, "back to the page");
        app.rotate(Hold::Upright);
        app.rotate(Hold::Side);
        assert_eq!(app.view(), View::Full, "turned again");
    }

    #[test]
    fn while_the_video_fills_the_screen_only_back_does_anything() {
        let cases = [
            ("up", nav::UP, Action::None, View::Full),
            ("down", nav::DOWN, Action::None, View::Full),
            ("left", nav::LEFT, Action::None, View::Full),
            ("accept", nav::ACCEPT, Action::None, View::Full),
            (
                "back to its place",
                nav::BACK,
                Action::Fill,
                View::Page(Hold::Side),
            ),
        ];
        for (name, press, want, view) in cases {
            let mut app = app_with(5);
            app.spot = FIRST_ROW + 1;
            app.play(1);
            app.rotate(Hold::Side);
            assert_eq!(app.press(press), want, "{name}");
            assert_eq!(app.view(), view, "{name}: shown after");
            assert_eq!(app.spot, FIRST_ROW + 1, "{name}: the highlight stays");
        }
    }

    #[test]
    fn x_pauses_and_y_fills_the_screen_only_on_its_side() {
        let (upright, side) = (View::Page(Hold::Upright), View::Page(Hold::Side));
        let (up, turned) = (Hold::Upright, Hold::Side);
        // (name, held, filling the screen, press, asked, paused after, shown after)
        let cases = [
            ("x", up, true, nav::PAUSE, Action::Pause, true, upright),
            ("y", up, true, nav::FILL, Action::None, false, upright),
            (
                "x on its side",
                turned,
                true,
                nav::PAUSE,
                Action::Pause,
                true,
                View::Full,
            ),
            (
                "y to its place",
                turned,
                true,
                nav::FILL,
                Action::Fill,
                false,
                side,
            ),
            (
                "y to fill",
                turned,
                false,
                nav::FILL,
                Action::Fill,
                false,
                View::Full,
            ),
        ];
        for (name, hold, full, press, want, paused, view) in cases {
            let mut app = app_with(2);
            app.rotate(hold);
            assert_eq!(app.press(press), Action::None, "{name}: nothing playing");
            app.play(0);
            app.full = full;
            assert_eq!(app.press(press), want, "{name}");
            assert_eq!((app.paused, app.view()), (paused, view), "{name}");
        }
    }

    #[test]
    fn on_its_side_left_and_right_go_between_the_feed_and_what_is_beside_it() {
        let last = CONTROL_ORDER.len() - 1;
        // (name, playing, highlight, control, press, highlight after)
        let cases = [
            ("volume", false, VOLUME_SPOT, 0, nav::RIGHT, FIRST_ROW + 2),
            ("search", false, SEARCH_SPOT, 0, nav::RIGHT, FIRST_ROW + 2),
            (
                "last control",
                true,
                CONTROLS_SPOT,
                last,
                nav::RIGHT,
                FIRST_ROW + 2,
            ),
            (
                "between controls",
                true,
                CONTROLS_SPOT,
                0,
                nav::RIGHT,
                CONTROLS_SPOT,
            ),
            (
                "between switches",
                false,
                BACKGROUND_SPOT,
                0,
                nav::RIGHT,
                AUTOPLAY_SPOT,
            ),
            ("row", false, FIRST_ROW + 4, 0, nav::LEFT, SEARCH_SPOT),
            (
                "row while playing",
                true,
                FIRST_ROW + 4,
                0,
                nav::LEFT,
                CONTROLS_SPOT,
            ),
        ];
        for (name, playing, spot, control, press, want) in cases {
            let mut app = app_with(20);
            app.rotate(Hold::Side);
            if playing {
                app.play(0);
                app.full = false;
            }
            (app.top, app.spot, app.control) = (2, spot, control);
            assert_eq!(app.press(press), Action::Redraw, "{name}");
            assert_eq!((app.spot, app.top), (want, 2), "{name}: the feed stays");
        }
        let mut empty = App::new("penguins".into(), false, true, LOUDEST);
        empty.rotate(Hold::Side);
        assert_eq!(empty.press(nav::RIGHT), Action::None, "no feed to go to");
        let mut upright = app_with(5);
        upright.spot = FIRST_ROW + 1;
        assert_eq!(upright.press(nav::LEFT), Action::None, "upright, nothing");
    }

    #[test]
    fn each_layout_fits_its_screen_without_one_thing_over_another() {
        for layout in [&UPRIGHT, &SIDE] {
            let hold = layout.hold;
            let place = |(x, y): (u32, u32), (w, h): (u32, u32)| {
                rect(x as f32, y as f32, w as f32, h as f32)
            };
            let (x, y, w, h) = layout.title;
            let feed_height = layout.screen.1 as f32 - layout.feed_top.1;
            let parts = [
                layout.header,
                layout.background,
                layout.autoplay,
                layout.volume,
                layout.search,
                place((x, y), (w, h)),
                place(layout.video_at, layout.video),
                layout.controls,
                rect(layout.feed.0, layout.feed_top.1, layout.feed.1, feed_height),
            ];
            for (n, a) in parts.iter().enumerate() {
                let (right, bottom) = (a.x + a.width, a.y + a.height);
                let (wide, high) = (layout.screen.0 as f32, layout.screen.1 as f32);
                assert!(
                    a.x >= 0.0 && a.y >= 0.0 && right <= wide && bottom <= high,
                    "{hold:?}: {n} is on the screen"
                );
                for (m, b) in parts.iter().enumerate().skip(n + 1) {
                    let apart = right <= b.x
                        || b.x + b.width <= a.x
                        || bottom <= b.y
                        || b.y + b.height <= a.y;
                    assert!(apart, "{hold:?}: {n} and {m}");
                }
            }
            for (name, (width, height)) in [("video", layout.video), ("thumb", layout.thumb)] {
                // As the phone shows it.
                let shape = width as f32 / (height as f32 * hold.squeeze());
                assert!(
                    (shape - 16.0 / 9.0).abs() < 0.03,
                    "{hold:?}: {name} {shape}"
                );
            }
        }
    }

    #[test]
    fn the_screen_draws_with_and_without_a_video() {
        let mut app = app_with(12);
        let still = page(&app);
        app.play(0);
        let playing = page(&app);
        let mut short = app_with(2);
        let done = page(&short);
        short.loading = true;
        let loading = page(&short);
        assert!(
            done.rgba != loading.rgba,
            "a row under the feed says more are loading"
        );
        let mut slider = app_with(2);
        slider.spot = VOLUME_SPOT;
        let highlighted = page(&slider);
        slider.slide = true;
        let taken = page(&slider);
        // Taken, the knob's ring stands in for the outline: the outline's left end goes, and the
        // ring shows above the knob, under where the outline's top runs.
        let red =
            |art: &Art, x: f32, y: f32| art.rgba[((y as u32 * art.width + x as u32) * 4) as usize];
        let (rect, middle) = (
            UPRIGHT.volume,
            UPRIGHT.volume.y + UPRIGHT.volume.height / 2.0,
        );
        assert!(
            red(&highlighted, rect.x + 1.0, middle) > 200,
            "highlighted has an outline"
        );
        assert!(
            red(&taken, rect.x + 1.0, middle) < 100,
            "taken has no outline"
        );
        let ring = |art: &Art| {
            (rect.x as u32 + 60..(rect.x + rect.width) as u32 - 20)
                .any(|x| red(art, x as f32, rect.y + 3.0) > 200)
        };
        assert!(!ring(&highlighted), "highlighted has no ring");
        assert!(ring(&taken), "taken rings the knob");
        assert_eq!(still.rgba.len(), 512 * 1024 * 4);
        assert_ne!(still.rgba, playing.rgba, "the feed moves under the video");
        let penguins = penguins();
        assert!(penguins.len() >= 100, "at least a hundred penguin searches");
        let mut names = penguins.clone();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), penguins.len(), "every penguin search differs");
        for layout in [&UPRIGHT, &SIDE] {
            let (font, room) = (draw::regular(layout.hold), layout.search_text().1);
            for search in &penguins {
                let width = draw::width(font, SEARCH_TEXT * layout.tall, search);
                assert!(width <= room, "{:?}: {search} fits", layout.hold);
            }
        }
    }
}
