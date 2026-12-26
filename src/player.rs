//! Playing a video on the phone: `yt-dlp` finds the video's stream, one `ffmpeg` decodes its
//! picture into frames PengTube paints on the phone's screen, and another decodes its sound into
//! one of PengVIn's mod audio streams. The pictures follow the sound's clock. The programs start
//! through [`crate::launch`].

use std::fs::File;
use std::io::{BufRead, BufReader, Read};
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU32, AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use pengvin_kit::prelude::*;

use crate::draw::Hold;
use crate::ui::{RED, VIDEO, View};
use crate::{glyph, launch, loading, screen};

/// Frames a second.
const FPS: u32 = 30;
const RATE: u32 = 48_000;
const CHANNELS: u16 = 2;
/// How much sound to keep queued ahead of what plays.
const AHEAD: Duration = Duration::from_millis(300);
/// How much is decoded ahead of what plays: a second of pictures, and ten of sound in chunks of
/// 1024 samples of each channel.
const FRAMES_AHEAD: usize = FPS as usize;
const SOUND_CHUNK: usize = 1024 * CHANNELS as usize * 4;
const SOUND_CHUNKS_AHEAD: usize = 10 * RATE as usize / 1024;

/// Where a video's picture and sound come from, once found: a file, or YouTube's stream and the
/// browser it expects to be asked by. Found once, a video starts again from any second quickly.
#[derive(Clone, Debug, PartialEq)]
pub struct Stream {
    pub address: String,
    /// Where the sound is when it is not with the picture.
    pub sound: Option<String>,
    pub browser: Option<String>,
}

/// What to play: `what` is a file, a link, or words to search for, `found` its stream if already
/// found, `from` the second to start at, and `length`, in seconds, fills a bar under the picture.
pub struct Video {
    pub what: String,
    pub found: Option<Stream>,
    pub from: f64,
    pub length: Option<f64>,
}

/// A video playing, stopped when dropped: its threads stop reading, and the programs end when
/// they next write. While paused the sound and the pictures wait; while not shown the sound plays
/// on and the pictures are not painted.
pub struct Player {
    stop: Arc<AtomicBool>,
    pub paused: Arc<AtomicBool>,
    pub shown: Arc<AtomicBool>,
    view: Arc<AtomicU8>,
    /// How loud the sound plays, from 0 to 1, as the bits of an `f32`.
    pub volume: Arc<AtomicU32>,
    /// The second of the video showing, as the bits of an `f64`.
    position: Arc<AtomicU64>,
    found: Arc<Mutex<Option<Stream>>>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl Drop for Player {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
    }
}

/// A player's switches, for its threads.
#[derive(Clone)]
struct Flags {
    stop: Arc<AtomicBool>,
    paused: Arc<AtomicBool>,
    shown: Arc<AtomicBool>,
    /// How the video shows, as [`VIEWS`] has it.
    view: Arc<AtomicU8>,
    volume: Arc<AtomicU32>,
    position: Arc<AtomicU64>,
    found: Arc<Mutex<Option<Stream>>>,
    /// The player's number, to paint while it is the newest.
    painter: u64,
}

impl Flags {
    fn stopped(&self) -> bool {
        self.stop.load(Ordering::Acquire)
    }

    fn paused(&self) -> bool {
        self.paused.load(Ordering::Acquire)
    }

    fn view(&self) -> View {
        VIEWS[usize::from(self.view.load(Ordering::Acquire)) % VIEWS.len()]
    }

    fn shown(&self) -> bool {
        self.shown.load(Ordering::Acquire)
    }

    fn volume(&self) -> f32 {
        f32::from_bits(self.volume.load(Ordering::Acquire))
    }
}

/// The ways a video can show, numbered for a player's threads.
const VIEWS: [View; 3] = [
    View::Page(Hold::Upright),
    View::Page(Hold::Side),
    View::Full,
];

fn number(view: View) -> u8 {
    VIEWS.iter().position(|&v| v == view).unwrap_or(0) as u8
}

/// The sound played so far, in samples of one channel, for the pictures to follow.
struct Clock {
    written: AtomicU64,
    stream: Mutex<Option<u32>>,
    started: Mutex<Option<Instant>>,
}

impl Player {
    /// Has the video show as `view` from the next frame.
    pub fn show_as(&self, view: View) {
        self.view.store(number(view), Ordering::Release);
    }

    /// Starts playing `video`, showing as `view`. `volume`,
    /// from 0 to 1, is how loud. `ended` is called when it is over without being
    /// stopped: true if it played to its end, false if it could not be played.
    pub fn start(
        video: Video,
        view: View,
        volume: f32,
        ended: Box<dyn FnOnce(bool) + Send>,
    ) -> Player {
        let mut player = Player {
            stop: Arc::new(AtomicBool::new(false)),
            paused: Arc::new(AtomicBool::new(false)),
            shown: Arc::new(AtomicBool::new(true)),
            view: Arc::new(AtomicU8::new(number(view))),
            volume: Arc::new(AtomicU32::new(volume.to_bits())),
            position: Arc::new(AtomicU64::new(video.from.to_bits())),
            found: Arc::new(Mutex::new(video.found.clone())),
            thread: None,
        };
        let flags = Flags {
            stop: Arc::clone(&player.stop),
            paused: Arc::clone(&player.paused),
            shown: Arc::clone(&player.shown),
            view: Arc::clone(&player.view),
            volume: Arc::clone(&player.volume),
            position: Arc::clone(&player.position),
            found: Arc::clone(&player.found),
            painter: take_painting(),
        };
        let spawned = std::thread::Builder::new()
            .name("pengtube-player".into())
            .spawn(move || {
                let Some(session) = crate::session() else {
                    return;
                };
                let what = video.what.clone();
                match play(session, video, &flags) {
                    _ if flags.stopped() => {}
                    Ok(true) => ended(true),
                    Ok(false) => {}
                    Err(e) => {
                        crate::log(LogLevel::Warn, &format!("cannot play {what}: {e}"));
                        ended(false);
                    }
                }
            });
        match spawned {
            Ok(thread) => player.thread = Some(thread),
            Err(e) => {
                crate::log(LogLevel::Error, &format!("cannot start the player: {e}"));
            }
        }
        player
    }

    /// Stops the video, and waits a moment for its threads to end.
    pub fn end(mut self) {
        self.stop.store(true, Ordering::Release);
        let until = Instant::now() + Duration::from_millis(250);
        if let Some(thread) = self.thread.take() {
            while !thread.is_finished() && Instant::now() < until {
                std::thread::sleep(Duration::from_millis(5));
            }
        }
    }

    /// One that plays nothing.
    #[cfg(test)]
    pub fn silent() -> Player {
        Player {
            stop: Arc::default(),
            paused: Arc::default(),
            shown: Arc::default(),
            view: Arc::default(),
            volume: Arc::default(),
            position: Arc::default(),
            found: Arc::default(),
            thread: None,
        }
    }

    /// The second of the video showing.
    pub fn position(&self) -> f64 {
        f64::from_bits(self.position.load(Ordering::Acquire))
    }

    /// The video's stream, once found.
    pub fn found(&self) -> Option<Stream> {
        self.found.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }
}

/// A way to ask YouTube for a video: what yt-dlp says it is, if not its own choice, and the format,
/// no larger than the phone needs.
struct Route {
    client: Option<&'static str>,
    format: &'static str,
}

/// The ways, each tried when the one before gives nothing that plays. The streams in segments come
/// first: YouTube refuses the plain ones of some videos (403), and of others now and then.
const ROUTES: [Route; 2] = [
    Route {
        client: Some("youtube:player_client=visionos"),
        format: "bv[width<=640][height<=640][protocol^=m3u8][vcodec^=avc1]+ba[protocol^=m3u8]\
                 /bv[width<=640][height<=640][protocol^=m3u8]+ba[protocol^=m3u8]\
                 /b[protocol^=m3u8]",
    },
    Route {
        client: None,
        format: "18/b[height<=480]/b",
    },
];

/// Finds where `what` plays from: a file as it is; anything else, through yt-dlp, a link or the
/// first video words find, by `route`.
fn find(what: &str, route: &Route) -> Result<Stream, String> {
    if std::path::Path::new(what).is_file() {
        return Ok(Stream {
            address: what.to_string(),
            sound: None,
            browser: None,
        });
    }
    let target = if what.contains("://") {
        what.to_string()
    } else {
        format!("ytsearch1:{what}")
    };
    let mut ask = vec!["-q", "--no-warnings", "--no-playlist", "-f", route.format];
    if let Some(client) = route.client {
        ask.extend(["--extractor-args", client]);
    }
    #[rustfmt::skip]
    ask.extend(["--print", "urls", "--print", "%(http_headers.User-Agent)s", "--", &target]);
    let mut found = launch::yt_dlp(&ask)?;
    let errors = log_lines("yt-dlp", found.errors, 20);
    let mut said = String::new();
    found
        .output
        .read_to_string(&mut said)
        .map_err(|e| e.to_string())?;
    let _ = errors.join();
    stream_from(&said).ok_or_else(|| format!("yt-dlp found no stream for {target}"))
}

/// The stream yt-dlp printed: its address, that of its sound if it has its own, then the browser to
/// ask as.
fn stream_from(said: &str) -> Option<Stream> {
    let mut lines = said.lines().map(str::trim).filter(|l| !l.is_empty());
    let address = lines.next().filter(|a| a.starts_with("http"))?.to_string();
    let mut lines = lines.map(str::to_string).peekable();
    let sound = lines.next_if(|a| a.starts_with("http"));
    let browser = lines.next().filter(|b| b != "NA");
    Some(Stream {
        address,
        sound,
        browser,
    })
}

/// Logs the first `most` lines a program writes about itself, as they come. The rest are read
/// too, unlogged: a program whose messages go unread is stopped.
fn log_lines(name: &'static str, from: File, most: usize) -> std::thread::JoinHandle<()> {
    std::thread::spawn(move || {
        let lines = BufReader::new(from).lines().map_while(Result::ok);
        for (n, line) in lines.enumerate() {
            if n < most {
                crate::log(LogLevel::Info, &format!("{name}: {line}"));
            }
        }
    })
}

/// Plays `video` until it ends or is stopped, from where it was found or else by each of [`ROUTES`]
/// in turn until one plays. Whether it played.
fn play(session: &'static Host, video: Video, flags: &Flags) -> Result<bool, String> {
    let mut picture = Picture::new(session, flags.painter);
    let mut loading = Loading::new();
    let known = video.found.iter().map(|found| Way::Known(found.clone()));
    let mut played = Ok(false);
    for way in known.chain(ROUTES.iter().map(Way::Ask)) {
        played = play_by(way, &video, &mut picture, &mut loading, flags);
        if flags.stopped() || played == Ok(true) {
            break;
        }
        // One that does not play is not started from again.
        *flags.found.lock().unwrap_or_else(|e| e.into_inner()) = None;
        let why = played.as_ref().err().map_or("nothing came", |e| e);
        crate::log(LogLevel::Warn, &format!("did not play: {why}"));
        played = Err(why.to_string());
    }
    // A frame painted after PengTube closed would stay; the last word is to paint nothing.
    picture.clear();
    played
}

/// Where a try to play a video starts from.
enum Way {
    Known(Stream),
    Ask(&'static Route),
}

/// Plays `video` found by `way` until it ends or is stopped. Whether any of it played.
fn play_by(
    way: Way,
    video: &Video,
    picture: &mut Picture,
    loading: &mut Loading,
    flags: &Flags,
) -> Result<bool, String> {
    // Finding the video and starting ffmpeg take a moment, longer on a slow connection: they go
    // on beside the loading picture, which shows from the start.
    let (send, ready) = std::sync::mpsc::channel();
    let side = (video.what.clone(), video.from, flags.clone());
    std::thread::Builder::new()
        .name("pengtube-open".into())
        .spawn(move || {
            let (what, from, flags) = side;
            let _ = send.send(open(&what, way, from, &flags));
        })
        .map_err(|e| e.to_string())?;
    let opened = loop {
        if flags.stopped() {
            break Ok(None);
        }
        loading.show(picture, flags);
        match ready.recv_timeout(loading::EVERY) {
            Ok(opened) => break opened,
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => break Err("the player stopped".to_string()),
        }
    };
    let (out, sound) = match opened {
        Ok(Some(outputs)) if !flags.stopped() => outputs,
        Ok(_) => return Ok(false),
        Err(e) => return Err(e),
    };
    let (width, height) = VIDEO;
    let frames = read_ahead(out, (width * height * 4) as usize, FRAMES_AHEAD);
    let samples = read_ahead(sound, SOUND_CHUNK, SOUND_CHUNKS_AHEAD);

    let clock = Arc::new(Clock {
        written: AtomicU64::new(0),
        stream: Mutex::new(None),
        started: Mutex::new(None),
    });
    let (sound_clock, sound_flags) = (Arc::clone(&clock), flags.clone());
    let sound = std::thread::Builder::new()
        .name("pengtube-sound".into())
        .spawn(move || {
            if let Some(session) = crate::session() {
                feed_sound(session, samples, &sound_clock, &sound_flags);
            }
        });
    let sound = sound.map_err(|e| e.to_string())?;
    let shown = show_pictures(
        picture,
        loading,
        frames,
        (video.from, video.length),
        &clock,
        flags,
    );
    // The sound plays out before anything plays next.
    let _ = sound.join();
    Ok(shown > 0 || clock.written.load(Ordering::Acquire) > 0)
}

/// Finds `what` by `way`, and starts ffmpeg decoding it from `from` seconds
/// on: its picture and its sound. `None` if the player stopped meanwhile.
fn open(what: &str, way: Way, from: f64, flags: &Flags) -> Result<Option<(File, File)>, String> {
    let found = match way {
        Way::Known(found) => found,
        Way::Ask(route) => {
            crate::log(LogLevel::Info, &format!("finding {what}"));
            find(what, route)?
        }
    };
    *flags.found.lock().unwrap_or_else(|e| e.into_inner()) = Some(found.clone());
    if flags.stopped() {
        return Ok(None);
    }
    crate::log(LogLevel::Info, &format!("playing from {from:.1}s"));
    let scale = format!("fps={FPS},scale={}:{}", VIDEO.0, VIDEO.1);
    let (rate, channels) = (RATE.to_string(), CHANNELS.to_string());
    let from = format!("{:.3}", from.max(0.0));
    let online = found.address.starts_with("http");
    let mut decode: Vec<&str> = vec!["-nostdin", "-loglevel", "error"];
    // ffmpeg jumps to `from` in the stream before it decodes, so a later start is quick.
    for address in [Some(&found.address), found.sound.as_ref()]
        .into_iter()
        .flatten()
    {
        if let Some(browser) = &found.browser {
            decode.extend(["-user_agent", browser.as_str()]);
        }
        decode.extend(["-ss", &from, "-i", address]);
    }
    let sound = if found.sound.is_some() {
        "1:a:0?"
    } else {
        "0:a:0?"
    };
    #[rustfmt::skip]
    decode.extend([
        "-map", "0:v:0", "-vf", &scale, "-f", "rawvideo", "-pix_fmt", "rgba", "pipe:1",
        "-map", sound, "-ac", &channels, "-ar", &rate, "-f", "f32le", "pipe:3",
    ]);
    // The picture comes out of ffmpeg's output, the sound out of the first extra one.
    let decoded = launch::run("ffmpeg", &decode, online, None, 1)?;
    log_lines("ffmpeg", decoded.errors, 20);
    let sound = decoded.extra.into_iter().next().ok_or("no sound")?;
    Ok(Some((decoded.output, sound)))
}

/// Reads `from` in whole chunks of `size` bytes, up to `most` of them ahead of what is taken:
/// ffmpeg writes the picture and the sound as it decodes them, and must not wait on one while the
/// other runs dry. A chunk cut short at the end is dropped. Chunks given back are read into again.
fn read_ahead(mut from: File, size: usize, most: usize) -> Ahead {
    let (send, chunks) = std::sync::mpsc::sync_channel(most);
    let (spare, spares) = std::sync::mpsc::channel::<Vec<u8>>();
    std::thread::spawn(move || {
        loop {
            let mut chunk = spares.try_recv().unwrap_or_default();
            chunk.resize(size, 0);
            if from.read_exact(&mut chunk).is_err() || send.send(chunk).is_err() {
                break;
            }
        }
    });
    Ahead { chunks, spare }
}

/// The chunks of a program's output read ahead, and the way back for those done with.
struct Ahead {
    chunks: Receiver<Vec<u8>>,
    spare: Sender<Vec<u8>>,
}

impl Ahead {
    /// Gives `chunk` back to be read into again.
    fn give_back(&self, chunk: Vec<u8>) {
        let _ = self.spare.send(chunk);
    }
}

/// Copies the decoded sound into a mod audio stream, keeping [`AHEAD`] of it queued.
fn feed_sound(session: &Host, from: Ahead, clock: &Clock, flags: &Flags) {
    let mut volume = flags.volume();
    let Some(stream) = session.audio().stream_open(RATE, CHANNELS, volume) else {
        crate::log(
            LogLevel::Warn,
            "PengVIn gave no audio stream; playing without sound",
        );
        return;
    };
    *clock.stream.lock().unwrap_or_else(|e| e.into_inner()) = Some(stream);
    let ahead = (AHEAD.as_secs_f64() * f64::from(RATE)) as usize * usize::from(CHANNELS);
    let mut samples = Vec::with_capacity(SOUND_CHUNK / 4);
    while !flags.stopped() {
        // A stop does not wait for the network.
        let bytes = match from.chunks.recv_timeout(Duration::from_millis(50)) {
            Ok(bytes) => bytes,
            Err(RecvTimeoutError::Timeout) => continue,
            Err(RecvTimeoutError::Disconnected) => break,
        };
        samples.clear();
        samples.extend(
            bytes
                .as_chunks::<4>()
                .0
                .iter()
                .map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]])),
        );
        from.give_back(bytes);
        let mut rest = &samples[..];
        while !rest.is_empty() && !flags.stopped() {
            if flags.volume() != volume {
                volume = flags.volume();
                session.audio().stream_set_volume(stream, volume);
            }
            if flags.paused() || session.audio().stream_queued(stream) > ahead {
                std::thread::sleep(Duration::from_millis(5));
                continue;
            }
            let took = session.audio().stream_write(stream, rest);
            clock.written.fetch_add(took as u64, Ordering::AcqRel);
            clock
                .started
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .get_or_insert_with(Instant::now);
            rest = &rest[took..];
            if took == 0 {
                std::thread::sleep(Duration::from_millis(5));
            }
        }
    }
    // Let what is queued play out unless stopped.
    while !flags.stopped() && session.audio().stream_queued(stream) > 0 {
        std::thread::sleep(Duration::from_millis(20));
    }
    session.audio().stream_close(stream);
    *clock.stream.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

/// Where the sound is, in seconds, or `None` before it starts.
fn heard(session: &Host, clock: &Clock) -> Option<f64> {
    let stream = (*clock.stream.lock().unwrap_or_else(|e| e.into_inner()))?;
    clock
        .started
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .as_ref()?;
    let written = clock.written.load(Ordering::Acquire) as usize;
    let played = written.saturating_sub(session.audio().stream_queued(stream));
    Some(played as f64 / (f64::from(RATE) * f64::from(CHANNELS)))
}

/// Which player may paint the video's place: the newest. One that was replaced paints nothing
/// more, not even its last clearing, so nothing of it is left over the next.
static PAINTER: Mutex<u64> = Mutex::new(0);
static PLAYERS: AtomicU64 = AtomicU64::new(0);

/// Makes the next player the one to paint, and gives its number.
fn take_painting() -> u64 {
    let painter = PLAYERS.fetch_add(1, Ordering::AcqRel) + 1;
    *PAINTER.lock().unwrap_or_else(|e| e.into_inner()) = painter;
    painter
}

/// Leave to paint, held while painting, if `painter` is the newest player.
fn newest(painter: u64) -> Option<std::sync::MutexGuard<'static, u64>> {
    let newest = PAINTER.lock().unwrap_or_else(|e| e.into_inner());
    (*newest == painter).then_some(newest)
}

/// The video's place on the phone, as one player paints it.
struct Picture {
    session: &'static Host,
    painter: u64,
    fitted: Vec<u8>,
    /// Whether something may be on the screen that this player is to take away.
    on: bool,
}

impl Picture {
    fn new(session: &'static Host, painter: u64) -> Picture {
        Picture {
            session,
            painter,
            fitted: Vec::new(),
            // The player before may have left a picture.
            on: true,
        }
    }

    /// Paints `frame`, [`VIDEO`]'s size, as large as it is in `view`. Nothing if a newer player
    /// paints.
    fn paint(&mut self, frame: &[u8], view: View) {
        let Some(_painting) = newest(self.painter) else {
            return;
        };
        if view.video() == VIDEO {
            screen::video(frame, view);
        } else {
            stretch(frame, VIDEO, view.video(), &mut self.fitted);
            screen::video(&self.fitted, view);
        }
        self.on = true;
    }

    /// Takes what this player painted away. Nothing if a newer player paints.
    fn clear(&mut self) {
        let Some(_painting) = newest(self.painter) else {
            return;
        };
        screen::no_video();
        self.on = false;
    }
}

/// What the video's place shows until the first frame: PengTube loading it.
struct Loading {
    spinner: loading::Spinner,
    frame: Vec<u8>,
    /// The first frame showed, and the loading picture is done.
    done: bool,
}

impl Loading {
    fn new() -> Loading {
        Loading {
            spinner: loading::Spinner::new(Instant::now()),
            frame: Vec::new(),
            done: false,
        }
    }

    /// Paints the loading picture if it is time it moved on, with the glyph of a press over it;
    /// takes it away while PengTube is not shown.
    fn show(&mut self, picture: &mut Picture, flags: &Flags) {
        if self.done {
            return;
        }
        if !flags.shown() {
            if picture.on {
                picture.clear();
            }
            return;
        }
        let now = Instant::now();
        let Some(spun) = self.spinner.next(now) else {
            return;
        };
        self.frame.clear();
        self.frame.extend_from_slice(spun);
        glyph::draw_flash(&mut self.frame, VIDEO, now);
        picture.paint(&self.frame, flags.view());
    }
}

/// Paints each decoded frame when the sound reaches it, skipping frames that are already late,
/// with a bar of how much has played unless it fills the screen, and the glyph of a press
/// over it. The loading picture shows until the first. How many frames came.
fn show_pictures(
    picture: &mut Picture,
    loading: &mut Loading,
    from: Ahead,
    (start, length): (f64, Option<f64>),
    clock: &Clock,
    flags: &Flags,
) -> u64 {
    let session = picture.session;
    let begun = Instant::now();
    let mut index = 0u64;
    let mut composed = Vec::new();
    // The frame last painted, when it is due, and how it was shown.
    let mut last: Option<(Vec<u8>, f64, View)> = None;
    // Whether the frame on the screen has a press's glyph over it, and when it was painted.
    let mut flashed = false;
    let mut repainted = Instant::now();
    // Paints a frame with the bar and the glyph of the last press; whether the glyph showed.
    let mut paint = |picture: &mut Picture, frame: &[u8], due: f64, view: View| {
        composed.clear();
        composed.extend_from_slice(frame);
        if let Some(length) = length
            && length > 0.0
            && view != View::Full
        {
            progress(&mut composed, VIDEO, (start + due) / length);
        }
        let flashed = glyph::draw_flash(&mut composed, VIDEO, Instant::now());
        picture.paint(&composed, view);
        flashed
    };
    while !flags.stopped() {
        let frame = loop {
            match from.chunks.recv_timeout(loading::EVERY) {
                Ok(frame) => break Some(frame),
                Err(RecvTimeoutError::Disconnected) => break None,
                Err(RecvTimeoutError::Timeout) if flags.stopped() => break None,
                Err(RecvTimeoutError::Timeout) => {
                    loading.show(picture, flags);
                    // While the next frame is awaited, the last one still turns with the phone.
                    if let Some((frame, due, was)) = last.as_mut()
                        && flags.shown()
                        && *was != flags.view()
                    {
                        *was = flags.view();
                        flashed = paint(picture, frame, *due, *was);
                    }
                }
            }
        };
        let Some(frame) = frame else {
            break;
        };
        let due = index as f64 / f64::from(FPS);
        index += 1;
        loop {
            if flags.stopped() {
                break;
            }
            if flags.paused() {
                // While paused, the frame on the screen goes when PengTube is put away and comes
                // back with it, turns as the video does, and a press's glyph comes and goes over it.
                let now = Instant::now();
                let view = flags.view();
                if !flags.shown() {
                    if picture.on {
                        picture.clear();
                    }
                } else if let Some((frame, due, was)) = last.as_mut() {
                    let flashing = (flashed || glyph::showing(now))
                        && now.duration_since(repainted) >= loading::EVERY;
                    if !picture.on || *was != view || flashing {
                        flashed = paint(picture, frame, *due, view);
                        repainted = now;
                        *was = view;
                    }
                }
                loading.show(picture, flags);
                std::thread::sleep(Duration::from_millis(10));
                continue;
            }
            // Without sound yet, the pictures wait for it for a moment, then keep their own time.
            let now = heard(session, clock).unwrap_or_else(|| {
                let waited = begun.elapsed().as_secs_f64();
                if waited < 2.0 { -1.0 } else { waited - 2.0 }
            });
            if now >= due {
                break;
            }
            loading.show(picture, flags);
            std::thread::sleep(Duration::from_secs_f64((due - now).clamp(0.001, 0.01)));
        }
        if flags.stopped() {
            break;
        }
        let late = heard(session, clock).is_some_and(|now| now - due > 2.0 / f64::from(FPS));
        if !flags.shown() {
            if picture.on {
                picture.clear();
            }
        } else if !late {
            let view = flags.view();
            flashed = paint(picture, &frame, due, view);
            repainted = Instant::now();
            flags
                .position
                .store((start + due).to_bits(), Ordering::Release);
            if let Some((done, ..)) = last.replace((frame, due, view)) {
                from.give_back(done);
            }
            loading.done = true;
            continue;
        }
        // A frame not painted is read into again.
        from.give_back(frame);
    }
    index
}

/// How tall the bar under the picture is, in pixels.
const BAR: usize = 5;

/// Draws a bar along the bottom of `frame`, `size` pixels, red as far as `done` of the way across
/// and gray after.
fn progress(frame: &mut [u8], size: (u32, u32), done: f64) {
    let (width, height) = (size.0 as usize, size.1 as usize);
    let reached = (done.clamp(0.0, 1.0) * width as f64).round() as usize;
    for y in height.saturating_sub(BAR)..height {
        for x in 0..width {
            let color = if x < reached { RED } else { [90, 90, 90, 255] };
            let i = (y * width + x) * 4;
            frame[i..i + 4].copy_from_slice(&color);
        }
    }
}

/// Where each of `screen` pixels along one side of the screen comes from along that side of a
/// frame, `frame` pixels long: the two neighbors it blends, and how far it lies towards the second,
/// out of 256.
fn samples(screen: u32, frame: u32) -> impl Iterator<Item = (usize, usize, u32)> {
    let last = frame as usize - 1;
    (0..screen).map(move |i| {
        let at = ((i as f32 + 0.5) * frame as f32 / screen as f32 - 0.5).max(0.0);
        let first = (at as usize).min(last);
        let towards = (at.fract() * 256.0).round() as u32;
        (first, (first + 1).min(last), towards)
    })
}

/// `frame`, `size` pixels, stretched to `to` pixels into `out`.
fn stretch(frame: &[u8], size: (u32, u32), to: (u32, u32), out: &mut Vec<u8>) {
    let (wide, across) = (size.0 as usize * 4, to.0 as usize * 4);
    out.resize(across * to.1 as usize, 0);
    let columns: Vec<_> = samples(to.0, size.0).collect();
    // Each line of the screen is the two rows of the frame either side of it, mixed once, then
    // each pixel along it the two columns either side.
    let mut mixed: Vec<[u32; 4]> = vec![[0; 4]; size.0 as usize];
    let lines = out.chunks_exact_mut(across);
    for (line, (upper, lower, down)) in lines.zip(samples(to.1, size.1)) {
        let row = |n: usize| frame[n * wide..][..wide].as_chunks::<4>().0;
        for ((mixed, a), b) in mixed.iter_mut().zip(row(upper)).zip(row(lower)) {
            for k in 0..4 {
                mixed[k] = u32::from(a[k]) * (256 - down) + u32::from(b[k]) * down;
            }
        }
        let pixels = line.as_chunks_mut::<4>().0.iter_mut();
        for (pixel, &(left, right, on)) in pixels.zip(&columns) {
            let (a, b) = (&mixed[left], &mixed[right]);
            for k in 0..4 {
                pixel[k] = ((a[k] * (256 - on) + b[k] * on + (1 << 15)) >> 16) as u8;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn output_is_read_in_whole_chunks_and_those_given_back_are_read_into_again() {
        use std::io::Write;
        let (reader, mut writer) = std::io::pipe().unwrap();
        let ahead = read_ahead(File::from(std::os::fd::OwnedFd::from(reader)), 4, 1);
        writer.write_all(&[1, 2, 3, 4]).unwrap();
        let first = ahead.chunks.recv().unwrap();
        assert_eq!(first, [1, 2, 3, 4], "a whole chunk");
        // Given back shorter or longer, a chunk is read into at its size all the same.
        ahead.give_back(vec![9; 7]);
        ahead.give_back(vec![9]);
        writer.write_all(&[5, 6, 7, 8, 9, 10, 11, 12, 13]).unwrap();
        drop(writer);
        let rest: Vec<Vec<u8>> = ahead.chunks.iter().collect();
        assert_eq!(
            rest,
            [vec![5, 6, 7, 8], vec![9, 10, 11, 12]],
            "the end cut short is dropped"
        );
    }

    #[test]
    fn only_the_newest_player_paints() {
        let first = take_painting();
        assert!(newest(first).is_some(), "the only player paints");
        let second = take_painting();
        assert!(newest(first).is_none(), "the one replaced paints no more");
        assert!(newest(second).is_some(), "the newest paints");
    }

    #[test]
    fn the_stream_is_read_from_what_yt_dlp_printed() {
        let stream = |address: &str, browser: Option<&str>| Stream {
            sound: None,
            address: address.to_string(),
            browser: browser.map(str::to_string),
        };
        let cases = [
            (
                "an address and a browser",
                "https://v.example/a\nMozilla/5.0\n",
                Some(stream("https://v.example/a", Some("Mozilla/5.0"))),
            ),
            (
                "no browser asked for",
                "https://v.example/a\nNA\n",
                Some(stream("https://v.example/a", None)),
            ),
            (
                "blank lines around",
                "\n  https://v.example/a  \n\nMozilla/5.0\n",
                Some(stream("https://v.example/a", Some("Mozilla/5.0"))),
            ),
            (
                "only the address",
                "https://v.example/a",
                Some(stream("https://v.example/a", None)),
            ),
            (
                "the sound on its own",
                "https://v.example/a\nhttps://v.example/b\nNA\n",
                Some(Stream {
                    sound: Some("https://v.example/b".into()),
                    ..stream("https://v.example/a", None)
                }),
            ),
            ("not an address", "ERROR: unavailable\n", None),
            ("nothing", "", None),
        ];
        for (name, said, want) in cases {
            assert_eq!(stream_from(said), want, "{name}");
        }
    }

    #[test]
    fn the_bar_under_the_picture_is_red_as_far_as_it_has_played() {
        const GRAY: [u8; 4] = [90, 90, 90, 255];
        const PICTURE: [u8; 4] = [1, 2, 3, 255];
        let size = (10, 8);
        let cases = [
            ("at the start", 0.0, 0),
            ("half way", 0.5, 5),
            ("at the end", 1.0, 10),
            ("past the end", 1.5, 10),
        ];
        for (name, done, red) in cases {
            let mut frame = PICTURE.repeat(10 * 8);
            progress(&mut frame, size, done);
            for y in 0..8 {
                for x in 0..10 {
                    let i = (y * 10 + x) * 4;
                    let want = if y < 8 - BAR {
                        PICTURE
                    } else if x < red {
                        RED
                    } else {
                        GRAY
                    };
                    assert_eq!(frame[i..i + 4], want, "{name}: at {x},{y}");
                }
            }
        }
    }

    #[test]
    fn a_frame_is_stretched_to_its_corners_and_mixed_between() {
        let size = (8u32, 4u32);
        let at = |art: &[u8], wide: u32, x: u32, y: u32| -> [u8; 4] {
            let i = ((y * wide + x) * 4) as usize;
            art[i..i + 4].try_into().unwrap()
        };
        // Red goes from left to right and green from top to bottom.
        let frame: Vec<u8> = (0..size.1)
            .flat_map(|y| (0..size.0).flat_map(move |x| [x as u8 * 30, y as u8 * 80, 7, 255]))
            .collect();
        let mut out = Vec::new();
        for to in [(1024, 512), (480, 238), (4, 2), size] {
            stretch(&frame, size, to, &mut out);
            assert_eq!(out.len(), (to.0 * to.1 * 4) as usize, "{to:?}");
            if to.0 < size.0 {
                continue;
            }
            let (right, bottom) = (to.0 - 1, to.1 - 1);
            let corners = [
                ("top left", (0, 0), [0, 0, 7, 255]),
                ("top right", (right, 0), [210, 0, 7, 255]),
                ("bottom left", (0, bottom), [0, 240, 7, 255]),
                ("bottom right", (right, bottom), [210, 240, 7, 255]),
            ];
            for (name, (x, y), want) in corners {
                assert_eq!(at(&out, to.0, x, y), want, "{to:?}: {name}");
            }
            let middle = at(&out, to.0, to.0 / 2, to.1 / 2);
            assert!((100..=120).contains(&middle[0]), "{to:?}: {middle:?}");
        }
        stretch(&frame, size, size, &mut out);
        assert!(out == frame, "at its own size it stays as it is");
    }

    #[test]
    fn each_way_a_video_shows_has_its_number() {
        for view in VIEWS {
            assert_eq!(VIEWS[usize::from(number(view))], view);
        }
    }
}
