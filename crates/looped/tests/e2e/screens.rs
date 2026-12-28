//! Acceptance criteria in `docs/features/screens.md`.

use crate::console::light;
use crate::files::{played_by_hand, song_file, tone_file};
use crate::support::{TestApp, assert_no_clicks, peak, tone};

const HZ: f32 = 1_000.0;
const PAD: u8 = 0x14;
const FADER_CUTS: u8 = 0x07;

/// What can be read on the screen of a deck. None is what was never sent.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Screen {
    pub bpm: Option<f64>,
    /// In percent.
    pub tempo: Option<f64>,
    /// In seconds.
    pub duration: Option<f64>,
    pub time: Option<f64>,
    remaining: Option<bool>,
    /// Marks from 0 to 52, and those of the platter.
    position: Option<u8>,
    platter: Option<u8>,
    pub faster: Option<bool>,
    pub slower: Option<bool>,
}

impl Screen {
    /// Takes the messages for a deck, from 0. Returns how many they are.
    pub fn read(&mut self, deck: u8, sent: &[Vec<u8>]) -> usize {
        let before = sent.len();
        let ignored = sent.iter().filter(|message| !self.take(deck, message));
        before - ignored.count()
    }

    fn take(&mut self, deck: u8, message: &[u8]) -> bool {
        if let [0xF0, 0x00, 0x20, 0x7F, screen, what, digits @ .., 0xF7] = message {
            // Without digits it asks for the positions.
            if *screen != deck + 1 || !(1..=4).contains(what) || digits.is_empty() {
                return false;
            }
            assert_eq!(digits.len(), if *what <= 2 { 6 } else { 8 });
            let (sign, rest) = match (what, digits[0]) {
                (1, _) => (1.0, digits),
                (_, 8) => (1.0, &digits[1..]),
                (_, 7) => (-1.0, &digits[1..]),
                _ => panic!("no sign in {message:?}"),
            };
            let number = rest.iter().fold(0, |number, digit| {
                assert!(*digit < 16);
                number * 16 + i64::from(*digit)
            });
            let number = if sign < 0.0 {
                number - 16_i64.pow(rest.len() as u32)
            } else {
                number
            } as f64;
            match what {
                1 => self.bpm = Some(number / 100.0),
                2 => self.tempo = Some(number / 100.0),
                3 => self.duration = Some(number / 1_000.0),
                _ => self.time = Some(number / 1_000.0),
            }
            return true;
        }
        let &[status, number, value] = message else {
            return false;
        };
        if status & 0x0F != deck {
            return false;
        }
        match (status & 0xF0, number) {
            (0x90, 0x46) => self.remaining = Some(value == 0x7F),
            (0xB0, 0x3F) => self.position = Some(value),
            (0xB0, 0x06) => self.platter = Some(value - 0x40),
            (0x80, 0x09) => self.slower = Some(value == 1),
            (0x80, 0x0A) => self.faster = Some(value == 1),
            _ => return false,
        }
        true
    }
}

/// The app with both screens.
struct Decks {
    app: TestApp,
    screens: [Screen; 2],
}

impl Decks {
    fn start() -> Self {
        let mut decks = Self {
            app: TestApp::start_with_console(&[]),
            screens: Default::default(),
        };
        decks.look();
        decks
    }

    /// Reads the screens, once they have had the time to change.
    fn look(&mut self) -> &[Screen; 2] {
        self.app.update();
        self.app.update();
        let sent = self.app.sent_to_console();
        for (deck, screen) in (0..).zip(&mut self.screens) {
            screen.read(deck, &sent);
        }
        &self.screens
    }
}

fn close(value: Option<f64>, expected: f64, tolerance: f64) {
    let value = value.expect("never sent");
    assert!((value - expected).abs() <= tolerance, "{value}, {expected}");
}

/// SCR-1
#[test]
fn the_screens_show_bpm_and_tempo() {
    let mut decks = Decks::start();
    let app = &mut decks.app;
    app.load_with_beats("A", &song_file(44_100, 120.0, 0.2));
    app.load_with_beats("B", &song_file(44_100, 125.0, 0.2));
    let [a, b] = decks.look();
    close(a.bpm, 120.0, 0.05);
    close(b.bpm, 125.0, 0.05);
    assert_eq!((a.tempo, b.tempo), (Some(0.0), Some(0.0)));

    // The fader at both ends.
    for (coarse, fine, tempo) in [(0, 0, -8.0), (127, 127, 8.0)] {
        decks
            .app
            .console(&[[0xB0, 0x09, coarse], [0xB0, 0x29, fine]]);
        let [a, b] = decks.look();
        close(a.tempo, tempo, 0.0);
        close(a.bpm, 120.0 * (1.0 + tempo / 100.0), 0.05);
        close(b.bpm, 125.0, 0.05);
    }
    decks.app.click("Sync A");
    let [a, b] = decks.look();
    assert_eq!(a.bpm, b.bpm);
    close(a.tempo, 4.17, 0.05);
}

/// SCR-2
#[test]
fn the_screens_show_the_time() {
    let mut decks = Decks::start();
    decks.app.load("B", &tone_file(HZ));
    let [_, b] = decks.look();
    let duration = b.duration.unwrap();
    assert!(duration > 1.0);
    assert_eq!((b.time, b.remaining), (Some(0.0), Some(false)));

    decks.app.click("Play B");
    decks.app.play_along(1.0);
    decks.app.click("Pause B");
    let now = decks.app.knob("Position B");
    let [a, b] = decks.look();
    assert!(now > 0.9);
    close(b.time, now, 0.001);
    assert_eq!((b.duration, a.time), (Some(duration), Some(0.0)));

    // Chosen once for both decks. The window always shows both times.
    decks.app.click("Remaining A -0:00");
    let [a, b] = decks.look();
    assert_eq!((a.remaining, b.remaining), (Some(true), Some(true)));
    close(b.time, now, 0.001);
    decks.app.click("Elapsed A 0:00");
    let [a, b] = decks.look();
    assert_eq!((a.remaining, b.remaining), (Some(false), Some(false)));
}

/// SCR-3
#[test]
fn the_screens_show_the_position() {
    let mut decks = Decks::start();
    decks.app.load("A", &song_file(44_100, 120.0, 0.2));
    let [a, _] = decks.look();
    assert_eq!((a.position, a.platter), (Some(0), Some(0)));
    let duration = a.duration.unwrap();

    for along in [0.5, 1.0, 0.25] {
        decks.app.press("Position A", along);
        decks.app.release("Position A", along);
        let now = decks.app.knob("Position A");
        let [a, b] = decks.look();
        assert_eq!(a.position, Some((now / duration * 52.0).round() as u8));
        assert_eq!(a.platter, Some((now % 1.8 / 1.8 * 52.0) as u8));
        assert_eq!((b.position, b.platter), (Some(0), Some(0)));
    }

    // The platter goes all the way round while the track plays, without skipping a mark.
    decks.app.click("Play A");
    decks.look();
    let mut seen = Vec::new();
    for _ in 0..120 {
        decks.app.play_along(1.0 / 60.0);
        decks.screens[0].read(0, &decks.app.sent_to_console());
        seen.extend(decks.screens[0].platter);
    }
    seen.sort_unstable();
    seen.dedup();
    assert_eq!(seen, (0..52).collect::<Vec<_>>());
}

/// SCR-4
#[test]
fn the_arrows_lead_to_the_other_bpm() {
    let arrows = |decks: &mut Decks| {
        let screens = decks.look().each_ref();
        screens.map(|screen| (screen.slower.unwrap(), screen.faster.unwrap()))
    };
    const OFF: (bool, bool) = (false, false);
    const SLOWER: (bool, bool) = (true, false);
    const FASTER: (bool, bool) = (false, true);

    let mut decks = Decks::start();
    decks
        .app
        .load_with_beats("A", &song_file(44_100, 120.0, 0.2));
    assert_eq!(arrows(&mut decks), [OFF, OFF]);
    decks
        .app
        .load_with_beats("B", &song_file(44_100, 126.0, 0.2));
    assert_eq!(arrows(&mut decks), [FASTER, SLOWER]);
    // +8% is beyond the other one.
    decks.app.console(&[[0xB0, 0x09, 127], [0xB0, 0x29, 127]]);
    assert_eq!(arrows(&mut decks), [SLOWER, FASTER]);
    decks.app.click("Sync A");
    assert_eq!(arrows(&mut decks), [OFF, OFF]);

    // Two beats with one, as SYNC does.
    decks.app.click("Grid B");
    decks.app.click("Double BPM B");
    assert_eq!(arrows(&mut decks), [OFF, OFF]);
}

/// SCR-10
#[test]
fn a_rough_bpm_has_no_arrows() {
    let mut decks = Decks::start();
    decks.app.load_with_beats("A", &played_by_hand(128.0));
    decks
        .app
        .load_with_beats("B", &song_file(44_100, 120.0, 0.2));
    for (tempo, bpm) in [(0x40, 128.0), (0, 128.0 * 0.92)] {
        decks.app.console(&[[0xB0, 0x09, tempo], [0xB0, 0x29, 0]]);
        let [a, b] = decks.look();
        assert!((a.bpm.unwrap() - bpm).abs() < 0.01, "{:?}", a.bpm);
        assert_eq!(b.bpm, Some(120.0));
        for screen in [a, b] {
            assert_eq!((screen.faster, screen.slower), (Some(false), Some(false)));
        }
    }
}

/// SCR-5
#[test]
fn empty_screens_show_zeros() {
    let zeros = Screen {
        bpm: Some(0.0),
        tempo: Some(0.0),
        duration: Some(0.0),
        time: Some(0.0),
        remaining: Some(false),
        position: Some(0),
        platter: Some(0),
        faster: Some(false),
        slower: Some(false),
    };
    let mut decks = Decks::start();
    assert_eq!(decks.look(), &[zeros.clone(), zeros.clone()]);
    // Also if the tempo was moved.
    decks.app.console(&[[0xB0, 0x09, 0], [0xB0, 0x29, 0]]);
    assert_eq!(decks.look(), &[zeros.clone(), zeros.clone()]);

    // A tone has no beats, but the rest is there.
    decks.app.load_with_beats("A", &tone_file(HZ));
    let [a, _] = decks.look();
    assert_eq!((a.bpm, a.tempo), (Some(0.0), Some(-8.0)));
    assert!(a.duration > Some(1.0));

    decks.app.click("Play A");
    decks.app.click("Remaining B -0:00");
    decks.app.play_along(1.0);
    decks.look();
    let mut screens = decks.screens;
    let last = decks.app.quit();
    for (deck, screen) in (0..).zip(&mut screens) {
        screen.read(deck, &last);
        assert_eq!(*screen, zeros);
    }
    // The console is left to itself after that.
    assert_eq!(last.last().unwrap(), &[0xF0, 0x00, 0x20, 0x7F, 0x02, 0xF7]);
}

/// SCR-6
#[test]
fn the_screens_do_not_flood_the_console() {
    let mut decks = Decks::start();
    decks.app.load("A", &tone_file(HZ));
    decks.look();
    decks.app.wait_seconds(1);
    assert_eq!(decks.app.sent_to_console(), Vec::<Vec<u8>>::new());

    decks.app.click("Play A");
    decks.look();
    decks.app.play_along(1.0);
    let sent = decks.app.sent_to_console();
    let times = sent
        .iter()
        .filter(|message| message.starts_with(&[0xF0, 0x00, 0x20, 0x7F, 1, 4]));
    let times = times.count();
    assert!((28..=30).contains(&times), "{times}");
    // Besides the time only position and platter have changed, and nothing on the other deck.
    let count = decks.screens[0].read(0, &sent);
    assert!(count <= 3 * times, "{count}");
    assert_eq!(decks.screens[1].read(1, &sent), 0);
}

/// SCR-7
#[test]
fn fader_cuts_is_a_mode_of_the_pads() {
    const LIT: Option<u8> = Some(0x09);
    const DIM: Option<u8> = Some(0x01);
    let mut app = TestApp::start_with_console(&[]);
    let sent = app.sent_to_console();
    assert_eq!(light(&sent, 0x94, FADER_CUTS), DIM);
    // The console makes its cuts with all the eight pads.
    let eight_pads = [0xF0, 0x00, 0x20, 0x7F, 0x03, 0xF7];
    assert!(sent.iter().any(|message| *message == eight_pads));

    // A hot cue at the beginning.
    app.load("A", &tone_file(HZ));
    app.console(&[[0x94, PAD, 0x7F], [0x84, PAD, 0x00]]);
    assert_eq!(light(&app.sent_to_console(), 0x94, PAD), Some(0x7F));
    app.click("Play A");
    app.play_along(1.0);

    app.console(&[[0x94, FADER_CUTS, 0x7F], [0x84, FADER_CUTS, 0x00]]);
    let sent = app.sent_to_console();
    assert_eq!(light(&sent, 0x94, FADER_CUTS), LIT);
    assert_eq!(light(&sent, 0x94, 0x00), DIM);
    assert_eq!(light(&sent, 0x94, PAD), DIM);
    assert_eq!(light(&sent, 0x95, FADER_CUTS), None);
    // No other mode lights up.
    for mode in [0x0B, 0x0D] {
        assert_eq!(light(&sent, 0x94, mode), None);
    }
    assert!(!app.is_enabled("Pad 1 A"));
    for shift in [0, 8] {
        for pad in PAD..PAD + 8 {
            app.console(&[[0x94, pad + shift, 0x7F], [0x84, pad + shift, 0x00]]);
        }
    }
    assert!(app.knob("Position A") > 0.9);

    // Back to the hot cues, which are still there.
    app.console(&[[0x94, 0x00, 0x7F], [0x84, 0x00, 0x00]]);
    let sent = app.sent_to_console();
    assert_eq!(light(&sent, 0x94, FADER_CUTS), DIM);
    assert_eq!(light(&sent, 0x94, PAD), Some(0x7F));
    assert_eq!(light(&sent, 0x94, PAD + 1), None);
    app.console(&[[0x94, PAD, 0x7F]]);
    assert!(app.knob("Position A") < 0.1);
}

/// Playing a tone on deck A, with the crossfader all on its side.
fn playing_a_tone() -> TestApp {
    let mut app = TestApp::start_with_console(&[]);
    app.console(&[[0xBE, 0x23, 127], [0xBF, 0x08, 0]]);
    app.load("A", &tone_file(HZ));
    app.click("Play A");
    app.console(&[[0x94, FADER_CUTS, 0x7F], [0x84, FADER_CUTS, 0x00]]);
    app.listen_for(0.1);
    app
}

fn level(app: &mut TestApp) -> f32 {
    app.listen_for(0.05);
    tone(&app.listen_for(0.5)[0], HZ)
}

/// SCR-8
#[test]
fn cuts_move_the_crossfader() {
    let mut app = playing_a_tone();
    let full = level(&mut app);
    assert!((full - 0.25).abs() < 0.002);
    // Each side of the console sends its own.
    for channel in [0, 1] {
        app.console(&[[0x94 + channel, PAD, 0x7F], [0xB0 | channel, 0x08, 127]]);
        assert_eq!(app.knob("Crossfader"), 1.0);
        assert!(level(&mut app) < 0.001);
        app.console(&[[0xB0 | channel, 0x08, 0]]);
        assert!((level(&mut app) - full).abs() < 0.002);
        app.console(&[[0xB0 | channel, 0x08, 127]]);
        app.console(&[[0x84 + channel, PAD, 0x00], [0xBF, 0x08, 0]]);
        assert_eq!(app.knob("Crossfader"), -1.0);
        assert!((level(&mut app) - full).abs() < 0.002);
    }

    // As fast as the console, without clicks.
    let mut heard = Vec::new();
    for value in (0..=127).step_by(4).chain((0..=127).rev().step_by(4)) {
        app.send_from_console(&[&[0xB0, 0x08, value]]);
        heard.extend(app.play_along(1.0 / 60.0));
    }
    assert_no_clicks(&heard, HZ, 0.25);
    assert!(peak(&heard) > 0.2);
}

/// SCR-9
#[test]
fn a_cut_does_not_stay_without_the_console() {
    let mut app = playing_a_tone();
    app.console(&[[0x94, PAD, 0x7F], [0xB0, 0x08, 60], [0xB0, 0x08, 127]]);
    assert!(level(&mut app) < 0.001);
    app.set_console(false);
    app.wait_seconds(2);
    assert!(app.shows("Console controls: disconnected."));
    assert_eq!(app.knob("Crossfader"), -1.0);
    assert!(level(&mut app) > 0.24);

    // Pulled out after a cut had ended, nothing moves.
    let mut app = playing_a_tone();
    app.console(&[[0xB0, 0x08, 127], [0xBF, 0x08, 0], [0xBF, 0x08, 127]]);
    app.set_console(false);
    app.wait_seconds(2);
    assert_eq!(app.knob("Crossfader"), 1.0);
}
