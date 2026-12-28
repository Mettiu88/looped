//! Acceptance criteria in `docs/features/sampler.md`.

use std::fs;

use looped::library::Places;

use crate::console::light;
use crate::files::{AudioFile, Sound, new_path, sine, tone_file};
use crate::support::{MONITOR, TestApp, assert_no_clicks, peak, tone};

/// Of the sounds, and the level of them all.
const HORN: f32 = 440.0;
const VOICE: f32 = 880.0;
const LEVEL: f32 = 0.25;
/// Buttons of the console, on the channel of the pads.
const SAMPLER: u8 = 0x0B;
const HOT_CUE: u8 = 0x00;
const PAD: u8 = 0x14;
const PAD_WITH_SHIFT: u8 = 0x1C;

/// A tone made of whole cycles.
fn sound(name: &str, hz: f32, seconds: f32) -> AudioFile {
    let wave = |_, time| sine(hz, LEVEL, time);
    Sound::new(44_100, 1, seconds, wave).write_wav(name)
}

/// The panel is open, and the master at full.
fn start() -> TestApp {
    let mut app = TestApp::start_with_console(&[[0xBE, 0x23, 127]]);
    app.click("Sampler");
    app
}

fn push(app: &mut TestApp, button: u8) {
    app.console(&[[0x94, button, 0x7F]]);
    app.console(&[[0x84, button, 0x00]]);
}

/// Level of a tone in the next tenth of a second.
fn level(app: &mut TestApp, hz: f32) -> f32 {
    tone(&app.play_along(0.1), hz)
}

fn is_near(a: f32, b: f32) -> bool {
    (a - b).abs() < 0.01
}

fn places(folder: &AudioFile) -> Places {
    Places {
        serato: folder.join("serato"),
        data: folder.join("looped"),
    }
}

/// SMP-1
#[test]
fn samples_play_over_the_mix() {
    let mut app = start();
    app.load("A", &tone_file(220.0));
    app.click("Play A");
    app.play_along(0.1);
    let deck = level(&mut app, 220.0);
    assert!(!app.is_enabled("Sample 1"));

    app.drop_on("Sample 1", &sound("horn.wav", HORN, 5.0));
    // The deck did not take it.
    assert!(app.shows("Pause A") && app.is_enabled("Sample 1"));
    app.click("Sample 1");
    app.play_along(0.05);
    let heard = app.play_along(0.1);
    assert!(is_near(tone(&heard, HORN), LEVEL) && is_near(tone(&heard, 220.0), deck));

    // With its button, and played from the console, also with the panel closed.
    app.click("Load sample 8");
    app.choose_file("From a file", &sound("voice.wav", VOICE, 5.0));
    app.click("Sampler");
    push(&mut app, SAMPLER);
    push(&mut app, PAD + 7);
    app.play_along(0.05);
    let heard = app.play_along(0.1);
    for (hz, expected) in [(HORN, LEVEL), (VOICE, LEVEL), (220.0, deck)] {
        assert!(is_near(tone(&heard, hz), expected), "{hz}");
    }

    // What does not work is said, and changes nothing.
    app.click("Sampler");
    app.drop_on("Sample 1", &sound("speech.wav", VOICE, 31.0));
    assert!(app.shows("Cannot load speech.wav: it is longer than 30 seconds"));
    app.click("Stop sample 1");
    app.play_along(0.05);
    assert!(level(&mut app, HORN) < 0.01);
    app.click("Sample 1");
    app.play_along(0.05);
    assert!(is_near(level(&mut app, HORN), LEVEL));

    app.click("Edit sample 1");
    app.click("Remove");
    app.play_along(0.05);
    assert!(level(&mut app, HORN) < 0.01 && !app.is_enabled("Sample 1"));

    // Where a slot was there is only a deck once the panel is closed.
    app.drop_on("Sample 1", &sound("horn.wav", HORN, 1.0));
    app.click("Sampler");
    app.drop_there_again(&sound("track.wav", VOICE, 31.0));
    assert!(app.shows("track.wav") && !app.shows("Cannot load track.wav"));
}

/// SMP-1
#[test]
fn samples_come_from_the_library_too() {
    let folder = new_path("music");
    fs::create_dir_all(&*folder).unwrap();
    fs::copy(&*sound("horn.wav", HORN, 1.0), folder.join("horn.wav")).unwrap();
    let data = new_path("data");
    let mut app = TestApp::start_with_library(&places(&data));
    app.add_folder(Some(&folder));
    app.click("Sampler");
    app.drag_track("horn.wav, ", 0.38, "Sample 3");
    app.wait_while("Loading...");
    assert!(app.is_enabled("Sample 3"));
}

/// SMP-2
#[test]
fn samples_have_three_modes() {
    let mut app = start();
    // Two pitches, half a second each.
    let wave = |_, time| sine(if time < 0.5 { HORN } else { VOICE }, LEVEL, time);
    let file = Sound::new(44_100, 1, 1.0, wave).write_wav("horn.wav");
    app.drop_on("Sample 1", &file);

    // Once: to the end, and from the beginning when it is pressed again.
    app.click("Sample 1");
    app.play_along(0.6);
    assert!(is_near(level(&mut app, VOICE), LEVEL));
    app.click("Sample 1");
    app.play_along(0.05);
    let heard = app.play_along(0.1);
    assert!(is_near(tone(&heard, HORN), LEVEL) && tone(&heard, VOICE) < 0.01);
    assert!(app.is_enabled("Stop sample 1"));
    app.play_along(0.9);
    assert_eq!(peak(&app.play_along(0.1)), 0.0);
    assert!(!app.is_enabled("Stop sample 1"));

    // Held: as long as it is pressed, with the mouse or on the console.
    app.click("Mode sample 1");
    assert!(app.shows("Mode sample 1"));
    app.press("Sample 1", 0.5);
    app.play_along(0.3);
    assert!(is_near(level(&mut app, HORN), LEVEL));
    app.release("Sample 1", 0.5);
    app.play_along(0.05);
    assert_eq!(peak(&app.play_along(0.1)), 0.0);
    push(&mut app, SAMPLER);
    app.console(&[[0x94, PAD, 0x7F]]);
    app.play_along(0.3);
    assert!(is_near(level(&mut app, HORN), LEVEL));
    // The pads may do something else by now.
    push(&mut app, HOT_CUE);
    app.console(&[[0x84, PAD, 0x00]]);
    app.play_along(0.05);
    assert_eq!(peak(&app.play_along(0.1)), 0.0);

    // Loop: until it is pressed again.
    app.click("Mode sample 1");
    app.click("Sample 1");
    app.play_along(3.2);
    assert!(is_near(level(&mut app, HORN), LEVEL));
    app.click("Sample 1");
    app.play_along(0.05);
    assert_eq!(peak(&app.play_along(0.1)), 0.0);

    // Shift stops it, whatever the mode: here loop, then once.
    push(&mut app, SAMPLER);
    for seconds in [1.2, 0.1] {
        push(&mut app, PAD);
        app.play_along(seconds);
        assert!(is_near(level(&mut app, HORN), LEVEL));
        push(&mut app, PAD_WITH_SHIFT);
        app.play_along(0.05);
        assert_eq!(peak(&app.play_along(0.1)), 0.0);
        app.click("Mode sample 1");
    }
}

/// SMP-3
#[test]
fn the_sampler_has_its_own_levels() {
    let mut app = start();
    app.drop_on("Sample 1", &sound("horn.wav", HORN, 1.0));
    app.drop_on("Sample 2", &sound("voice.wav", VOICE, 1.0));
    for sample in ["1", "2"] {
        for _ in 0..2 {
            app.click(&format!("Mode sample {sample}"));
        }
        app.click(&format!("Sample {sample}"));
    }
    app.turn("Volume sample 1", -100.0);
    app.play_along(0.1);
    let half = app.knob("Volume sample 1") as f32;
    assert!((0.4..0.6).contains(&half));
    let heard = app.play_along(0.1);
    assert!(is_near(tone(&heard, HORN), LEVEL * half) && is_near(tone(&heard, VOICE), LEVEL));

    for side in [0.0, 1.0] {
        app.drag("Crossfader", side);
        app.play_along(0.1);
        assert!(is_near(level(&mut app, VOICE), LEVEL));
    }

    // In the headphones even when nobody else hears it.
    app.turn("Sampler volume", -250.0);
    app.play_along(0.1);
    let silent = app.listen();
    assert_eq!((peak(&silent[0]), peak(&silent[2])), (0.0, 0.0));
    app.click("Cue sampler");
    app.listen();
    let heard = app.listen();
    assert_eq!(peak(&heard[0]), 0.0);
    assert!(tone(&heard[2], VOICE) > LEVEL * 0.4);

    let mut app = TestApp::start(&[MONITOR]);
    app.click("Sampler");
    assert!(!app.is_enabled("Cue sampler"));
}

/// SMP-4
#[test]
fn samples_make_no_clicks() {
    let hz = 220.0;
    let mut app = start();
    app.drop_on("Sample 1", &sound("horn.wav", hz, 1.0));
    let mut heard = Vec::new();
    // Started again at any point, stopped, repeated.
    // Not on whole cycles, where the tone is silent.
    for seconds in [0.31, 0.02, 0.017, 0.617] {
        app.click("Sample 1");
        heard.extend(app.play_along(seconds));
    }
    app.click("Stop sample 1");
    heard.extend(app.play_along(0.1));
    for _ in 0..2 {
        app.click("Mode sample 1");
    }
    app.click("Sample 1");
    heard.extend(app.play_along(2.35));
    // Another file takes its place while it plays.
    app.drop_on("Sample 1", &sound("other.wav", hz, 1.0));
    heard.extend(app.play_along(0.1));
    app.click("Sample 1");
    heard.extend(app.play_along(0.5));
    assert!(peak(&heard) > 0.2);
    // For 10 ms the old sound and the new one are heard together.
    assert_no_clicks(&heard, hz, 2.0 * LEVEL);
}

/// SMP-5
#[test]
fn the_slots_are_remembered() {
    let data = new_path("data");
    let (horn, voice) = (sound("horn.wav", HORN, 1.0), sound("voice.wav", VOICE, 1.0));
    {
        let mut app = TestApp::start_with_library(&places(&data));
        app.click("Sampler");
        app.drop_on("Sample 2", &horn);
        app.drop_on("Sample 5", &voice);
        app.drop_on("Sample 6", &voice);
        app.click("Edit sample 5");
        app.write("Name", " of a friend");
        app.click("Sampler");
        app.click("Sampler");
        app.turn("Volume sample 5", -100.0);
        app.click("Mode sample 5");
        app.click("Mode sample 5");
        app.click("Edit sample 6");
        app.click("Remove");
        app.click("Sampler");
    }
    fs::remove_file(&*horn).unwrap();

    let mut app = TestApp::start_with_library(&places(&data));
    // Also with the panel closed.
    app.wait_until("Cannot load horn.wav");
    assert!(app.shows("Cannot load horn.wav: the file cannot be opened"));
    app.click("Sampler");
    assert!(!app.is_enabled("Sample 2") && !app.is_enabled("Sample 6"));
    // Its place is kept, in case the file comes back.
    assert!(app.is_enabled("Mode sample 2") && !app.is_enabled("Mode sample 6"));
    let volume = app.knob("Volume sample 5") as f32;
    assert!((0.4..0.6).contains(&volume));
    app.click("Sample 5");
    // It is in loop mode.
    app.play_along(2.5);
    // The master is halfway.
    assert!(is_near(level(&mut app, VOICE), LEVEL * 0.5 * volume));
    push(&mut app, SAMPLER);
    app.click("Edit sample 5");
    assert_eq!(app.field("Name"), "voice of a friend");
}

/// SMP-6
#[test]
fn sampler_pads_light_up() {
    const LIT: Option<u8> = Some(0x7F);
    const DIM: Option<u8> = Some(0x01);
    let mut app = start();
    app.drop_on("Sample 3", &sound("horn.wav", HORN, 2.0));
    let sent = app.sent_to_console();
    assert_eq!(light(&sent, 0x94, SAMPLER), DIM);
    assert_eq!(light(&sent, 0x94, PAD + 2), DIM);

    push(&mut app, SAMPLER);
    let sent = app.sent_to_console();
    assert_eq!(light(&sent, 0x94, SAMPLER), LIT);
    assert_eq!(light(&sent, 0x94, HOT_CUE), DIM);
    assert_eq!(light(&sent, 0x94, PAD + 2), LIT);
    assert_eq!(light(&sent, 0x94, PAD + 1), None);

    // Playing, it blinks. On the pads of the other deck too, if they are in the same mode.
    app.console(&[[0x95, SAMPLER, 0x7F]]);
    app.sent_to_console();
    push(&mut app, PAD + 2);
    app.play_along(1.5);
    let sent = app.sent_to_console();
    for status in [0x94, 0x95] {
        let changes = sent.iter().filter(|m| m[..2] == [status, PAD + 2]);
        assert!((4..=8).contains(&changes.count()));
    }
    // Then it is lit again.
    app.play_along(1.0);
    let sent = app.sent_to_console();
    assert!([None, LIT].contains(&light(&sent, 0x94, PAD + 2)));
    app.play_along(1.0);
    assert_eq!(app.sent_to_console(), Vec::<Vec<u8>>::new());
}
