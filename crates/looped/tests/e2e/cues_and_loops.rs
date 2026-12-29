//! Acceptance criteria in `docs/features/cues-and-loops.md`.

use std::fs;

use looped::library::Places;
use looped::waveform_view::{LOOP_COLOUR, LOOP_IN_COLOUR};

use crate::console::light;
use crate::files::{
    AudioFile, Sound, mp3_with_cues, new_path, serato_cue, serato_entry, serato_loop, serato_text,
    song, tone_file,
};
use crate::support::{MONITOR, SAMPLE_RATE, TestApp, assert_no_clicks, peak};

const RATE: f64 = SAMPLE_RATE as f64;
/// Of the songs used here, in seconds.
const BEAT: f64 = 0.5;
const FIRST_BEAT: f64 = 0.2;
const LENGTH: f64 = 40.0;
/// Colours given to the first hot cues.
const RED: [u8; 4] = [0xCC, 0, 0, 0xFF];
const ORANGE: [u8; 4] = [0xCC, 0x88, 0, 0xFF];
const GREEN: [u8; 4] = [0, 0xCC, 0, 0xFF];
/// Buttons of the console, on the channel of the pads.
const HOT_CUE: u8 = 0x00;
const BEAT_JUMP: u8 = 0x02;
const AUTO_LOOP: u8 = 0x0D;
const PAD: u8 = 0x14;
const PAD_WITH_SHIFT: u8 = 0x1C;
const HALVE: u8 = 0x34;
const DOUBLE: u8 = 0x35;
const LOOP_IN: u8 = 0x36;
const LOOP_OUT: u8 = 0x37;
const LOOP: u8 = 0x40;

/// A song at 120 BPM where a noise makes every moment different, so that a sound tells
/// where it comes from.
struct Song {
    file: AudioFile,
    /// As they come out of looped: the equaliser changes the phases.
    samples: Vec<f32>,
}

impl Song {
    fn new() -> Self {
        let song = song(120.0, FIRST_BEAT);
        let wave = |channel, time: f64| {
            let (step, along) = ((time * 4_000.0) as u32, (time * 4_000.0).fract() as f32);
            let level = |step: u32| {
                let mixed = step.wrapping_mul(0x9E37_79B1);
                let mixed = (mixed ^ mixed >> 15).wrapping_mul(0x85EB_CA77);
                (mixed >> 16) as f32 / 65_536.0 - 0.5
            };
            let noise = level(step) * (1.0 - along) + level(step + 1) * along;
            song(channel, time) * 0.5 + noise * 0.3
        };
        let file = Sound::new(SAMPLE_RATE, 1, LENGTH as f32, wave).write_wav("song.wav");
        let mut app = TestApp::start(&[MONITOR]);
        app.load("A", &file);
        app.click("Play A");
        let samples = app.listen_for(LENGTH as f32).remove(0);
        Self { file, samples }
    }

    /// Where a sound begins in the song, in seconds, given about where.
    fn find(&self, heard: &[f32], about: f64) -> f64 {
        let around = ((about - 0.04).max(0.0) * RATE) as usize;
        let last = (((about + 0.04) * RATE) as usize).min(self.samples.len() - heard.len());
        let likeness = |start: usize| {
            let original = &self.samples[start..start + heard.len()];
            let (mut both, mut one, mut other) = (0.0_f64, 0.0_f64, 0.0_f64);
            for (a, b) in heard.iter().zip(original) {
                let (a, b) = (f64::from(*a), f64::from(*b));
                both += a * b;
                one += a * a;
                other += b * b;
            }
            both / (one * other).sqrt()
        };
        let found = (around..last).map(|start| (likeness(start), start));
        let (likeness, start) = found.max_by(|a, b| a.0.total_cmp(&b.0)).unwrap();
        assert!(likeness > 0.98, "not around {about} s: {likeness}");
        start as f64 / RATE
    }

    /// Where the deck is now, given about where, after playing a little more.
    fn now(&self, app: &mut TestApp, about: f64) -> f64 {
        // After a jump two points are heard for a moment.
        app.listen_for(0.03);
        let heard = &app.listen_for(0.05)[0];
        let start = self.find(heard, about + 0.03);
        app.update();
        start + 0.05
    }
}

fn is_near(a: f64, b: f64, within: f64) -> bool {
    (a - b).abs() <= within
}

/// How far a point is from the beat before it, in seconds.
fn after_beat(time: f64) -> f64 {
    (time - FIRST_BEAT).rem_euclid(BEAT)
}

fn start(song: &Song) -> TestApp {
    let mut app = TestApp::start(&[MONITOR]);
    app.load_with_beats("A", &song.file);
    assert!(app.shows("120.0 BPM"));
    app
}

/// Plays until a point of the song and a little more. Returns where it is.
fn play_until(app: &mut TestApp, song: &Song, seconds: f64) -> f64 {
    app.click("Play A");
    app.listen_for(seconds as f32);
    song.now(app, seconds)
}

/// The hot cue of a colour on the small waveform, in seconds.
fn cue_at(app: &TestApp, colour: [u8; 4], length: f64) -> Option<f64> {
    let block = app.picture("Position A").block(colour)?;
    Some(f64::from(block.start) * length)
}

/// The part being repeated, on the small waveform, in seconds.
fn loop_at(app: &TestApp, length: f64) -> Option<(f64, f64)> {
    let part = app.picture("Position A").block(LOOP_COLOUR.to_array())?;
    Some((f64::from(part.start) * length, f64::from(part.end) * length))
}

fn pressed(button: u8) -> [u8; 3] {
    [0x94, button, 0x7F]
}

fn released(button: u8) -> [u8; 3] {
    [0x84, button, 0x00]
}

fn push(app: &mut TestApp, button: u8) {
    app.console(&[pressed(button)]);
    app.console(&[released(button)]);
}

fn places(folder: &AudioFile) -> Places {
    Places {
        serato: folder.join("serato"),
        data: folder.join("looped"),
    }
}

/// HOT-1
#[test]
fn hot_cues_are_set_and_used() {
    let song = Song::new();
    let mut app = start(&song);
    app.click("Quantise");
    let cue = play_until(&mut app, &song, 3.0);
    app.click("Pad 1 A");
    let on_screen = cue_at(&app, RED, LENGTH).unwrap();
    assert!(is_near(on_screen, cue, 0.04), "{on_screen}");

    // Playing it goes on from there.
    app.listen_for(2.0);
    app.click("Pad 1 A");
    let here = song.now(&mut app, cue);
    assert!(is_near(here, cue + 0.08, 0.015), "{here} after {cue}");
    // Paused it stays there.
    app.listen_for(2.0);
    app.click("Pause A");
    app.listen_for(0.1);
    app.click("Pad 1 A");
    assert_eq!(peak(&app.listen()[0]), 0.0);
    app.update();
    app.click("Play A");
    let here = song.now(&mut app, cue);
    assert!(is_near(here, cue + 0.08, 0.015), "{here} after {cue}");

    app.right_click("Pad 1 A");
    app.click("Delete");
    assert_eq!(cue_at(&app, RED, LENGTH), None);
    // The pad is free again.
    app.click("Pad 1 A");
    assert!(cue_at(&app, RED, LENGTH).is_some());
    // The same track on both decks has the same cues.
    app.load("B", &song.file);
    assert_eq!(app.picture("Position B").texts, ["1"]);
    app.click("Pad 2 B");
    assert_eq!(app.picture("Position A").texts, ["1", "2"]);

    // The same from the console.
    let mut app = TestApp::start_with_console(&[[0xBE, 0x23, 127], [0xBF, 0x08, 0]]);
    app.load_with_beats("A", &song.file);
    app.click("Quantise");
    let cue = play_until(&mut app, &song, 3.0);
    push(&mut app, PAD + 1);
    app.listen_for(2.0);
    push(&mut app, PAD + 1);
    let here = song.now(&mut app, cue);
    assert!(is_near(here, cue + 0.08, 0.015), "{here} after {cue}");
    push(&mut app, PAD_WITH_SHIFT + 1);
    assert_eq!(cue_at(&app, ORANGE, LENGTH), None);
}

/// HOT-5
#[test]
fn hot_cues_play_as_long_as_they_are_held() {
    let song = Song::new();
    let mut app = TestApp::start_with_console(&[[0xBE, 0x23, 127], [0xBF, 0x08, 0]]);
    app.load_with_beats("A", &song.file);
    app.click("Quantise");
    let first = play_until(&mut app, &song, 3.0);
    app.click("Pad 1 A");
    app.listen_for(2.0);
    let second = song.now(&mut app, first + 2.0);
    app.click("Pad 2 A");
    app.click("Pause A");
    app.listen_for(0.1);
    app.update();
    let pads = [[0x94, PAD, 0x7F], [0x94, PAD + 1, 0x7F]];
    let releases = [[0x84, PAD, 0], [0x84, PAD + 1, 0]];
    let is_silent = |app: &mut TestApp| {
        app.listen_for(0.1);
        peak(&app.listen()[0]) == 0.0
    };

    // From console and window, longer than a click, and always from the same point.
    for from_console in [true, false, true] {
        if from_console {
            app.console(&pads[..1]);
        } else {
            app.press("Pad 1 A", 0.5);
        }
        let here = song.now(&mut app, first);
        assert!(is_near(here, first + 0.08, 0.015), "{here} after {first}");
        app.listen_for(1.5);
        app.update();
        assert!(peak(&app.listen()[0]) > 0.1);
        if from_console {
            app.console(&releases[..1]);
        } else {
            app.release("Pad 1 A", 0.5);
        }
        assert!(is_silent(&mut app));
        app.update();
        assert!(app.is_enabled("Play A"));
    }

    // The last pad pressed is the one that counts.
    app.console(&pads[..1]);
    app.listen_for(0.3);
    app.console(&pads[1..]);
    let here = song.now(&mut app, second);
    assert!(is_near(here, second + 0.08, 0.02), "{here} after {second}");
    app.console(&releases[..1]);
    app.listen_for(0.1);
    assert!(peak(&app.listen()[0]) > 0.1);
    // The Cue button does not stop what a pad is playing.
    app.console(&[[0x90, 0x01, 0x7F], [0x80, 0x01, 0]]);
    app.listen_for(0.1);
    assert!(peak(&app.listen()[0]) > 0.1);
    app.console(&releases[1..]);
    assert!(is_silent(&mut app));

    // With Play meanwhile, it goes on.
    app.console(&pads[..1]);
    app.listen_for(0.3);
    app.console(&[[0x90, 0x00, 0x7F], [0x80, 0x00, 0]]);
    app.console(&releases[..1]);
    app.listen_for(0.5);
    assert!(peak(&app.listen()[0]) > 0.1);
    app.update();
    assert!(app.is_enabled("Pause A"));
    // While playing, letting go of a pad changes nothing.
    app.console(&pads[1..]);
    app.console(&releases[1..]);
    app.listen_for(0.5);
    assert!(peak(&app.listen()[0]) > 0.1);
}

/// HOT-2
#[test]
fn hot_cues_have_names_and_colours() {
    let song = Song::new();
    let mut app = start(&song);
    app.click("Pad 1 A");
    play_until(&mut app, &song, 1.2);
    app.click("Pause A");
    app.listen_for(0.1);
    app.update();
    app.click("Pad 2 A");
    for name in ["Waveform A", "Position A"] {
        let picture = app.picture(name);
        let [first, second] = [RED, ORANGE].map(|colour| picture.block(colour).unwrap().start);
        // One second, on the whole track or on the eight seconds in sight.
        let across = if name == "Position A" { LENGTH } else { 8.0 };
        let apart = f64::from(second - first) * across;
        assert!(is_near(apart, 1.0, 0.02), "{name}: {apart}");
        assert_eq!(picture.texts, ["1", "2"]);
    }

    app.right_click("Pad 2 A");
    app.write("Name", "Voice");
    app.click("Green");
    for name in ["Waveform A", "Position A"] {
        let picture = app.picture(name);
        assert_eq!(picture.texts, ["1", "2 Voice"]);
        assert!(picture.block(GREEN).is_some() && picture.block(ORANGE).is_none());
    }
}

/// HOT-3
#[test]
fn cues_and_loops_are_remembered() {
    let song = Song::new();
    let folder = new_path("data");
    let check = |app: &mut TestApp| {
        assert!(cue_at(app, RED, LENGTH).is_none());
        let cue = cue_at(app, GREEN, LENGTH).unwrap();
        assert!(is_near(cue, 2.2, 0.02), "{cue}");
        assert_eq!(app.picture("Position A").texts, ["1 Voice"]);
        app.click("Saved Loops A");
        assert!(app.is_enabled("Pad 3 A") && !app.is_enabled("Pad 1 A"));
        app.click("Pad 3 A");
        let (start, end) = loop_at(app, LENGTH).unwrap();
        assert!(is_near(start, 2.2, 0.02) && is_near(end, 4.2, 0.02));
        app.click("Loop A");
    };
    {
        let mut app = TestApp::start_with_library(&places(&folder));
        app.load_with_beats("A", &song.file);
        play_until(&mut app, &song, 2.1);
        app.click("Pad 1 A");
        app.right_click("Pad 1 A");
        app.write("Name", "Voice");
        app.click("Pad 1 A");
        app.click("Loop A");
        app.click("Saved Loops A");
        app.click("Pad 3 A");
        app.click("Hot Cue A");
        app.right_click("Pad 1 A");
        app.click("Green");
        app.click("Saved Loops A");
        // Another track has none of them.
        app.load("A", &tone_file(300.0));
        assert!(app.picture("Position A").texts.is_empty());
        assert!(loop_at(&app, LENGTH).is_none() && !app.is_enabled("Pad 3 A"));
        app.load("A", &song.file);
        check(&mut app);
    }
    let mut app = TestApp::start_with_library(&places(&folder));
    app.load("A", &song.file);
    check(&mut app);
}

/// A tone playing, with a grid given by hand.
fn tone_with_beats(hz: f32) -> TestApp {
    let mut app = TestApp::start(&[MONITOR]);
    app.load_with_beats("A", &tone_file(hz));
    app.click("Play A");
    app.click("Grid A");
    for _ in 0..4 {
        app.tap("Tap A");
        app.play_along(0.5);
    }
    app.click("Grid A");
    app
}

/// HOT-4
#[test]
fn jumps_make_no_clicks() {
    let hz = 220.0;
    let mut app = tone_with_beats(hz);
    app.click("Pad 1 A");
    app.play_along(1.33);
    app.click("Pad 2 A");
    let mut heard = app.play_along(0.21);
    // In time, and then exactly where they are.
    for _ in 0..2 {
        for (pad, seconds) in [(1, 0.013), (2, 0.004), (1, 0.31), (1, 0.002), (2, 0.4)] {
            app.click(&format!("Pad {pad} A"));
            heard.extend(app.play_along(seconds));
            heard.extend(&app.listen_for(seconds)[0]);
        }
        app.click("Quantise");
    }
    app.click("Beat Jump A");
    for pad in [5, 1, 6, 2, 2] {
        app.click(&format!("Pad {pad} A"));
        heard.extend(&app.listen_for(0.123)[0]);
        app.update();
    }
    assert_no_clicks(&heard, hz, 0.25);
    // The music never stops for long.
    let longest = heard.split(|sample| sample.abs() > 0.02).map(<[f32]>::len);
    assert!(longest.max().unwrap() < SAMPLE_RATE as usize / 20);
}

/// SER-1
#[test]
fn cues_of_serato_are_read() {
    let folder = new_path("data");
    let entries = [
        serato_entry("COLOR", &[0; 4]),
        serato_cue(0, 500, ""),
        serato_cue(4, 1_500, "Voice"),
        serato_loop(1, 1_000, 1_250),
    ];
    let header = 1_152.0 / RATE;
    for (has_header, shift) in [(false, 0.0), (true, header)] {
        let file = mp3_with_cues(&serato_text(&entries), has_header);
        let mut app = TestApp::start_with_library(&places(&folder));
        app.load("A", &file);
        let length = 2.0;
        let cues = |app: &TestApp| cue_at(app, RED, length);
        let first = cues(&app).unwrap();
        // The file lasts a little more than two seconds.
        assert!(is_near(first, 0.5 - shift, 0.018), "{first}, {has_header}");
        assert_eq!(app.picture("Position A").texts, ["1", "5 Voice"]);
        app.click("Saved Loops A");
        app.click("Pad 2 A");
        let (start, end) = loop_at(&app, length).unwrap();
        assert!(is_near(end - start, 0.25, 0.01), "{start}, {end}");
        app.click("Hot Cue A");

        // Ours win, also after closing.
        app.right_click("Pad 1 A");
        app.click("Delete");
        drop(app);
        let mut app = TestApp::start_with_library(&places(&folder));
        app.load("A", &file);
        assert_eq!(app.picture("Position A").texts, ["5 Voice"]);

        // There is room for its button too.
        assert!(app.is_left_of("Read from Serato again A", "Hot Cue B"));
        assert!(app.is_left_of("Pad 8 A", "Pad 1 B"));
        app.click("Read from Serato again A");
        assert!(app.shows("Replace cues and loops with those of Serato?"));
        app.click("Keep");
        assert_eq!(app.picture("Position A").texts, ["5 Voice"]);
        app.click("Read from Serato again A");
        app.click("Replace");
        assert_eq!(app.picture("Position A").texts, ["1", "5 Voice"]);
        assert!(!app.shows("Replace cues and loops with those of Serato?"));
    }
}

/// SER-2
#[test]
fn damaged_cues_are_ignored() {
    let good = serato_text(&[serato_cue(0, 500, "First"), serato_cue(1, 900, "Second")]);
    let mut too_long = serato_cue(1, 900, "Second");
    too_long[4] = 0x7F;
    let cases = [
        // Cut inside the second one, and in the first.
        (good[..good.len() - 8].to_vec(), vec!["1 First"]),
        (good[..14].to_vec(), vec![]),
        (b"!!!! nothing ????".to_vec(), vec![]),
        (vec![], vec![]),
        (
            serato_text(&[serato_cue(0, 500, "First"), too_long]),
            vec!["1 First"],
        ),
        (
            serato_text(&[
                serato_entry("NEW THING", &[1, 2, 3]),
                serato_cue(200, 500, "Nowhere"),
                serato_loop(0, 900, 300),
                serato_cue(0, 500, "First"),
            ]),
            vec!["1 First"],
        ),
    ];
    for (text, expected) in cases {
        let file = mp3_with_cues(&text, true);
        let before = fs::read(&*file).unwrap();
        let mut app = TestApp::start(&[MONITOR]);
        app.load("A", &file);
        assert_eq!(app.picture("Position A").texts, expected);
        app.click("Saved Loops A");
        assert!(!app.is_enabled("Pad 1 A"));
        app.click("Hot Cue A");
        app.click("Pad 3 A");
        app.click("Play A");
        assert!(peak(&app.listen()[0]) > 0.2);
        drop(app);
        assert!(fs::read(&*file).unwrap() == before);
    }
}

/// Lets some sound go, in seconds, a multiple of half a second.
fn skip(app: &mut TestApp, seconds: f64) {
    for _ in 0..(seconds / BEAT).round() as usize {
        app.listen_for(BEAT as f32);
    }
}

/// The same part is heard again and again: every `seconds`, and not more often. Both are
/// multiples of half a second.
fn assert_repeats(app: &mut TestApp, seconds: f64, turns: usize) {
    // From anywhere in the loop, until its first whole turn begins.
    let window = seconds.max(BEAT);
    skip(app, window);
    let first = app.listen_for(window as f32).remove(0);
    skip(app, turns as f64 * seconds - window);
    let last = app.listen_for(window as f32).remove(0);
    let apart = |a: &[f32], b: &[f32]| {
        let apart = a.iter().zip(b).map(|(a, b)| (a - b).abs());
        apart.fold(0.0, f32::max)
    };
    let error = apart(&first, &last);
    assert!(error < 0.01, "{error} every {seconds} s");
    let half = (seconds / 2.0 * RATE) as usize;
    assert!(apart(&first, &first[half..]) > 0.05, "{seconds} s");
    app.update();
}

/// LOP-1
#[test]
fn loops_stay_in_time() {
    let song = Song::new();
    let check = |lengths: &[(usize, f64)]| {
        let mut app = start(&song);
        play_until(&mut app, &song, 4.1);
        app.click("Auto Loop A");
        for (pad, beats) in lengths {
            app.click(&format!("Pad {pad} A"));
            let (start, end) = loop_at(&app, LENGTH).unwrap();
            assert!(is_near(end - start, beats * BEAT, 0.01), "{start}, {end}");
            assert!(is_near(start, 4.2, 0.02), "{start}");
            assert_repeats(&mut app, beats * BEAT, 100);
        }
    };
    // The last one alone takes as long as the others: it is half an hour of music.
    std::thread::scope(|threads| {
        threads.spawn(|| check(&[(8, 32.0)]));
        check(&[
            (1, 0.25),
            (2, 0.5),
            (3, 1.0),
            (4, 2.0),
            (5, 4.0),
            (6, 8.0),
            (7, 16.0),
        ]);
    });
}

/// LOP-2
#[test]
fn loops_are_clean() {
    let hz = 220.0;
    let mut app = tone_with_beats(hz);
    app.click("Auto Loop A");
    let mut heard = app.play_along(0.1);
    for pad in [5, 1, 2, 3, 1, 4, 4, 2, 2] {
        app.click(&format!("Pad {pad} A"));
        heard.extend(app.play_along(0.77));
    }
    app.click("Roll A");
    for pad in 1..=4 {
        let pad = format!("Pad {pad} A");
        app.press(&pad, 0.5);
        heard.extend(app.play_along(0.61));
        app.release(&pad, 0.5);
        heard.extend(app.play_along(0.05));
    }
    assert_no_clicks(&heard, hz, 0.25);

    // Choosing the same length again leaves the loop, and so does going elsewhere.
    app.click("Auto Loop A");
    for leave in ["Pad 6 A", "Position A"] {
        app.click("Pad 6 A");
        assert!(loop_at(&app, 20.0).is_some());
        if leave == "Position A" {
            app.press(leave, 0.95);
            app.release(leave, 0.95);
        } else {
            app.click(leave);
        }
        assert_eq!(loop_at(&app, 20.0), None, "{leave}");
    }

    // Leaving, the track goes on from where it is.
    let song = Song::new();
    let mut app = start(&song);
    play_until(&mut app, &song, 4.1);
    app.click("Loop A");
    // One turn is two seconds.
    app.listen_for(2.0);
    let before = song.now(&mut app, 4.18);
    app.click("Loop A");
    assert_eq!(loop_at(&app, LENGTH), None);
    app.listen_for(3.0);
    let after = song.now(&mut app, before + 3.0);
    assert!(is_near(after, before + 3.08, 0.001), "{before}, {after}");
}

/// LOP-3
#[test]
fn loops_can_be_halved_and_doubled() {
    let song = Song::new();
    let mut app = start(&song);
    assert!(!app.is_enabled("Halve loop A") && !app.is_enabled("Double loop A"));
    play_until(&mut app, &song, 4.1);
    app.click("Loop A");
    for (button, seconds) in [
        ("Double loop A", 4.0),
        ("Halve loop A", 2.0),
        ("Halve loop A", 1.0),
        ("Halve loop A", 0.5),
        ("Double loop A", 1.0),
    ] {
        app.click(button);
        let (start, end) = loop_at(&app, LENGTH).unwrap();
        assert!(is_near(start, 4.2, 0.02) && is_near(end - start, seconds, 0.01));
        assert_repeats(&mut app, seconds, 2);
    }
    // Not beyond the end of the track.
    for _ in 0..8 {
        app.click("Double loop A");
    }
    let (_, end) = loop_at(&app, LENGTH).unwrap();
    assert!(is_near(end, 36.2, 0.05), "{end}");
}

/// Where the window says the deck is, in seconds.
fn app_position(app: &TestApp) -> f64 {
    f64::from(app.picture("Position A").position.unwrap()) * LENGTH
}

/// LOP-4
#[test]
fn loops_can_be_set_by_hand() {
    let hz = 220.0;
    let mut app = TestApp::start(&[MONITOR]);
    // 20 seconds without any beat.
    app.load_with_beats("A", &tone_file(hz));
    assert!(!app.is_enabled("Loop out A"));
    app.click("Play A");
    app.play_along(1.0);
    app.click("Loop in A");
    let mark = LOOP_IN_COLOUR.to_array();
    assert!(app.picture("Waveform A").block(mark).is_some());
    app.play_along(0.7);
    app.click("Loop out A");
    assert!(app.picture("Waveform A").block(mark).is_none());
    let (start, end) = loop_at(&app, 20.0).unwrap();
    assert!(is_near(start, 1.0, 0.03) && is_near(end, 1.7, 0.03));
    let heard = app.play_along(3.0);
    assert_no_clicks(&heard, hz, 0.25);
    let along = f64::from(app.picture("Position A").position.unwrap()) * 20.0;
    assert!(start - 0.02 < along && along < end + 0.02, "{along}");

    // With a grid the ends are on the beat, also from the console.
    let song = Song::new();
    let mut app = TestApp::start_with_console(&[[0xBE, 0x23, 127], [0xBF, 0x08, 0]]);
    app.load_with_beats("A", &song.file);
    play_until(&mut app, &song, 4.1);
    push(&mut app, LOOP_IN);
    app.listen_for(1.0);
    app.update();
    push(&mut app, LOOP_OUT);
    let (start, end) = loop_at(&app, LENGTH).unwrap();
    assert!(is_near(start, 4.2, 0.02) && is_near(end, 5.2, 0.02));
    assert_repeats(&mut app, 1.0, 2);
}

/// LOP-5
#[test]
fn loops_can_be_saved() {
    let song = Song::new();
    let mut app = start(&song);
    app.click("Saved Loops A");
    assert!(!app.is_enabled("Pad 1 A"));
    play_until(&mut app, &song, 4.1);
    app.click("Loop A");
    app.click("Pad 1 A");
    // The same pad leaves it, and starts it again.
    app.click("Pad 1 A");
    assert_eq!(loop_at(&app, LENGTH), None);
    app.listen_for(6.0);
    app.update();
    app.click("Pad 1 A");
    let (start, end) = loop_at(&app, LENGTH).unwrap();
    assert!(is_near(start, 4.2, 0.02) && is_near(end, 6.2, 0.02));
    app.listen_for(2.5);
    app.update();
    let here = app_position(&app);
    assert!((4.15..6.25).contains(&here), "{here}");
    app.click("Loop A");
    assert!(app.is_enabled("Pad 1 A"));

    app.right_click("Pad 1 A");
    app.click("Delete");
    assert!(!app.is_enabled("Pad 1 A"));
}

/// LOP-6
#[test]
fn a_roll_does_not_lose_time() {
    let song = Song::new();
    let mut app = TestApp::start_with_console(&[[0xBE, 0x23, 127], [0xBF, 0x08, 0]]);
    app.load_with_beats("A", &song.file);
    let mut here = play_until(&mut app, &song, 4.1);
    app.click("Roll A");
    for pad in ["Pad 1 A", "Pad 3 A", "Pad 4 A"] {
        app.press(pad, 0.5);
        assert!(loop_at(&app, LENGTH).is_some());
        app.listen_for(1.7);
        app.update();
        let inside = app_position(&app);
        assert!(inside < here + 1.2, "{inside}");
        app.release(pad, 0.5);
        assert_eq!(loop_at(&app, LENGTH), None);
        let after = song.now(&mut app, here + 1.7);
        assert!(is_near(after, here + 1.78, 0.001), "{here}, {after}");
        // The window has followed it.
        let shown = app_position(&app);
        assert!(is_near(shown, after, 0.05), "{shown}, {after}");
        here = after;
    }

    // On the console, Shift in Auto Loop mode. Shift can be released first.
    push(&mut app, AUTO_LOOP);
    app.console(&[pressed(PAD_WITH_SHIFT + 1)]);
    app.listen_for(1.3);
    app.console(&[released(PAD + 1)]);
    let after = song.now(&mut app, here + 1.3);
    assert!(is_near(after, here + 1.38, 0.001), "{here}, {after}");
}

/// JMP-1
#[test]
fn beat_jump_moves_by_beats() {
    let song = Song::new();
    let mut app = start(&song);
    let mut here = play_until(&mut app, &song, 8.1);
    app.click("Beat Jump A");
    let jumps = [-1.0, -2.0, -4.0, -8.0, 1.0, 2.0, 4.0, 8.0];
    for (slot, beats) in jumps.into_iter().enumerate() {
        app.click(&format!("Pad {} A", slot + 1));
        let expected = here + beats * BEAT;
        here = song.now(&mut app, expected);
        assert!(is_near(here, expected + 0.08, 0.001), "{here}, {expected}");
    }

    // The loop goes with it.
    app.click("Loop A");
    let before = loop_at(&app, LENGTH).unwrap();
    app.click("Pad 7 A");
    let after = loop_at(&app, LENGTH).unwrap();
    assert!(is_near(after.0, before.0 + 2.0, 0.01) && is_near(after.1, before.1 + 2.0, 0.01));
    app.listen_for(2.0);
    app.update();
    app.listen_for(2.0);
    let here = song.now(&mut app, here + 2.0);
    assert!(after.0 - 0.02 < here && here < after.1 + 0.02, "{here}");

    // Out of the track there is nowhere to go.
    app.click("Loop A");
    app.click("Pause A");
    app.press("Position A", 0.01);
    app.release("Position A", 0.01);
    app.listen_for(0.05);
    app.update();
    app.click("Loop A");
    let before = (app_position(&app), loop_at(&app, LENGTH));
    assert!(before.1.is_some());
    app.click("Pad 4 A");
    app.listen_for(0.05);
    app.update();
    assert!(is_near(app_position(&app), before.0, 0.001));
    assert_eq!(loop_at(&app, LENGTH), before.1);
}

/// QNT-1
#[test]
fn quantise_keeps_the_beat() {
    let song = Song::new();
    let mut app = start(&song);
    let here = play_until(&mut app, &song, 4.0);
    // 120 ms before a beat.
    app.click("Pad 1 A");
    let cue = cue_at(&app, RED, LENGTH).unwrap();
    assert!(is_near(cue, 4.2, 0.02), "{cue}, set at {here}");
    app.listen_for(5.17);
    let before = song.now(&mut app, here + 5.17);
    app.click("Pad 1 A");
    let after = song.now(
        &mut app,
        4.2 + after_beat(before) - BEAT * (after_beat(before) / BEAT).round(),
    );
    let expected = after_beat(before) + 0.08;
    let away = (after_beat(after) - expected + BEAT / 2.0).rem_euclid(BEAT) - BEAT / 2.0;
    assert!(away.abs() < 0.001, "{away}");
    app.click("Loop A");
    let (start, _) = loop_at(&app, LENGTH).unwrap();
    let from_beat = after_beat(start + 0.02) - 0.02;
    assert!(from_beat.abs() < 0.02, "{start}");
    app.click("Loop A");
    // A short loop does not have to wait for a whole beat.
    app.click("Pause A");
    app.press("Position A", 0.5);
    app.release("Position A", 0.5);
    app.listen_for(0.05);
    app.update();
    app.click("Auto Loop A");
    app.click("Pad 1 A");
    let (start, _) = loop_at(&app, LENGTH).unwrap();
    // It is at 20 seconds: 200 ms before a beat, 50 ms after a quarter of one.
    assert!(is_near(start, 19.95, 0.025), "{start}");
    app.click("Loop A");
    app.click("Hot Cue A");
    app.click("Play A");

    // Without it everything is exactly where it is asked.
    app.click("Quantise");
    app.listen_for(1.0);
    app.update();
    let about = app_position(&app);
    let here = song.now(&mut app, about);
    app.click("Pad 2 A");
    let cue = cue_at(&app, ORANGE, LENGTH).unwrap();
    assert!(is_near(cue, here, 0.04), "{cue}, set at {here}");
    app.listen_for(1.23);
    app.update();
    app.click("Pad 2 A");
    let after = song.now(&mut app, here);
    assert!(is_near(after, here + 0.08, 0.015), "{here}, {after}");
}

/// QNT-1
#[test]
fn a_loop_begun_without_the_grid_is_on_the_beat() {
    // As when the beats are found between In and Out.
    let song = Song::new();
    let mut app = start(&song);
    play_until(&mut app, &song, 4.0);
    app.click("Quantise");
    app.click("Loop in A");
    app.click("Quantise");
    app.listen_for(2.0);
    app.update();
    app.click("Loop out A");
    let (start, end) = loop_at(&app, LENGTH).unwrap();
    assert!(is_near(start, 4.2, 0.02), "{start}");
    let beats = (end - start) / BEAT;
    assert!(is_near(beats, beats.round(), 0.05), "{beats}");
}

/// QNT-2
#[test]
fn without_a_grid_what_needs_it_is_disabled() {
    let mut app = TestApp::start(&[MONITOR]);
    assert!(!app.is_enabled("Pad 1 A") && !app.is_enabled("Loop in A"));
    app.load_with_beats("A", &tone_file(300.0));
    app.click("Play A");
    app.play_along(0.5);
    for mode in ["Auto Loop A", "Roll A", "Beat Jump A"] {
        app.click(mode);
        for pad in 1..=8 {
            assert!(!app.is_enabled(&format!("Pad {pad} A")), "{mode} {pad}");
        }
    }
    assert!(!app.is_enabled("Loop A"));
    app.click("Hot Cue A");
    assert!(app.is_enabled("Pad 1 A") && app.is_enabled("Loop in A"));
}

/// PAD-1
#[test]
fn pads_work_and_light_up() {
    const LIT: Option<u8> = Some(0x7F);
    const DIM: Option<u8> = Some(0x01);
    let song = Song::new();
    let mut app = TestApp::start_with_console(&[[0xBE, 0x23, 127], [0xBF, 0x08, 0]]);
    let sent = app.sent_to_console();
    assert_eq!(light(&sent, 0x94, HOT_CUE), LIT);
    assert_eq!(light(&sent, 0x94, AUTO_LOOP), DIM);
    app.load_with_beats("A", &song.file);
    play_until(&mut app, &song, 8.1);

    // Hot cues.
    push(&mut app, PAD + 2);
    let sent = app.sent_to_console();
    assert_eq!(light(&sent, 0x94, PAD + 2), LIT);
    assert_eq!(light(&sent, 0x94, PAD_WITH_SHIFT + 2), LIT);
    assert_eq!(light(&sent, 0x95, PAD + 2), None);

    // Automatic loops: the light follows the length.
    push(&mut app, AUTO_LOOP);
    let sent = app.sent_to_console();
    assert_eq!(light(&sent, 0x94, HOT_CUE), DIM);
    assert_eq!(light(&sent, 0x94, AUTO_LOOP), LIT);
    assert_eq!(light(&sent, 0x94, PAD + 2), DIM);
    push(&mut app, LOOP);
    let sent = app.sent_to_console();
    assert_eq!(light(&sent, 0x94, LOOP), LIT);
    assert_eq!(light(&sent, 0x94, PAD + 4), LIT);
    push(&mut app, HALVE);
    let sent = app.sent_to_console();
    assert_eq!(light(&sent, 0x94, PAD + 4), DIM);
    assert_eq!(light(&sent, 0x94, PAD + 3), LIT);
    push(&mut app, DOUBLE);
    assert_eq!(light(&app.sent_to_console(), 0x94, PAD + 4), LIT);

    // Saved loops, after holding the button.
    app.console(&[pressed(AUTO_LOOP)]);
    app.wait_seconds(1);
    app.console(&[released(AUTO_LOOP)]);
    assert_eq!(light(&app.sent_to_console(), 0x94, PAD + 4), DIM);
    push(&mut app, PAD + 6);
    assert_eq!(light(&app.sent_to_console(), 0x94, PAD + 6), LIT);
    push(&mut app, PAD + 6);
    assert_eq!(light(&app.sent_to_console(), 0x94, LOOP), DIM);
    push(&mut app, PAD + 6);
    assert_eq!(light(&app.sent_to_console(), 0x94, LOOP), LIT);
    push(&mut app, PAD_WITH_SHIFT + 6);
    assert_eq!(light(&app.sent_to_console(), 0x94, PAD + 6), DIM);
    push(&mut app, LOOP);

    // Beat jump.
    push(&mut app, BEAT_JUMP);
    app.listen_for(0.1);
    app.update();
    let about = app_position(&app);
    let here = song.now(&mut app, about);
    push(&mut app, PAD + 7);
    let after = song.now(&mut app, here + 4.0);
    assert!(is_near(after, here + 4.08, 0.001), "{here}, {after}");
    push(&mut app, HOT_CUE);
    assert_eq!(light(&app.sent_to_console(), 0x94, PAD + 2), LIT);
}

/// PAD-2
#[test]
fn a_pad_that_jumps_is_lit_while_it_is_held() {
    const LIT: Option<u8> = Some(0x7F);
    const DIM: Option<u8> = Some(0x01);
    let mut app = TestApp::start_with_console(&[]);
    push(&mut app, BEAT_JUMP);
    // Without a grid it does nothing.
    app.console(&[pressed(PAD + 5)]);
    assert!(!app.is_selected("Pad 6 A"));
    app.console(&[released(PAD + 5)]);

    app.load_with_beats("A", &Song::new().file);
    app.sent_to_console();
    app.console(&[pressed(PAD + 5)]);
    assert!(app.is_selected("Pad 6 A") && !app.is_selected("Pad 5 A"));
    let sent = app.sent_to_console();
    assert_eq!(light(&sent, 0x94, PAD + 5), LIT);
    assert_eq!(light(&sent, 0x94, PAD + 4), None);
    app.wait_seconds(2);
    assert!(app.is_selected("Pad 6 A"));
    app.console(&[released(PAD + 5)]);
    assert!(!app.is_selected("Pad 6 A"));
    assert_eq!(light(&app.sent_to_console(), 0x94, PAD + 5), DIM);

    // One pressed with the mouse does not stay lit.
    app.click("Pad 6 A");
    app.update();
    assert!(!app.is_selected("Pad 6 A"));

    // Nor does one that is held when the deck changes, or when the console goes away.
    app.console(&[pressed(PAD + 5)]);
    app.click("Choose deck C");
    app.click("Choose deck A");
    assert!(!app.is_selected("Pad 6 A"));
    app.console(&[released(PAD + 5)]);
    app.console(&[pressed(PAD + 5)]);
    assert!(app.is_selected("Pad 6 A"));
    app.set_console(false);
    app.wait_seconds(2);
    assert!(!app.is_selected("Pad 6 A"));
}
