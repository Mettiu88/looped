//! Acceptance criteria in `docs/features/mixer.md`.

use crate::files::{AudioFile, Sound, TONE_A, TONE_B, sine, tone_file};
use crate::support::{CONSOLE, MONITOR, TestApp, assert_no_clicks, distortion, peak, tone};

/// One tone for each band of the equaliser.
const BANDS: [f32; 3] = [60.0, 700.0, 8_000.0];
const BAND_NAMES: [&str; 3] = ["Low", "Mid", "High"];
const LEVEL: f32 = 0.1;

/// Several tones together, 20 seconds long.
fn tones_file(tones: &'static [f32], level: f32) -> AudioFile {
    let wave = |_, time: f64| tones.iter().map(|hz| sine(*hz, level, time)).sum();
    Sound::new(44_100, 1, 20.0, wave).write_wav("tones.wav")
}

/// Only deck A in the mix, playing, with master and headphones at full.
fn playing(file: &AudioFile) -> TestApp {
    let mut app = TestApp::start(&[MONITOR, CONSOLE]);
    app.drag("Master", 1.0);
    app.turn("Headphones", 200.0);
    app.drag("Crossfader", 0.0);
    app.load("A", file);
    app.click("Play A");
    app.listen();
    app
}

/// Levels of some tones in the master, compared to those in the file.
fn levels(app: &mut TestApp, tones: &[f32]) -> Vec<f32> {
    app.listen_for(0.2);
    let heard = &app.listen_for(1.0)[0];
    tones.iter().map(|hz| tone(heard, *hz) / LEVEL).collect()
}

fn assert_close(actual: f32, expected: f32, what: &str) {
    assert!(
        (actual - expected).abs() < 0.03 * expected.max(1.0),
        "{what}: {actual} instead of {expected}"
    );
}

fn from_db(text: &str) -> f32 {
    let db: f32 = text.strip_suffix(" dB").unwrap().parse().unwrap();
    10.0_f32.powf(db / 20.0)
}

/// EQF-1
#[test]
fn centred_knobs_change_nothing() {
    // Also on the limits between bands, where a filter could leave a dent.
    const TONES: [f32; 7] = [40.0, 120.0, 200.0, 700.0, 2_500.0, 5_000.0, 14_000.0];
    let file = tones_file(&TONES, LEVEL);
    let mut app = playing(&file);
    for hz_and_level in TONES.iter().zip(levels(&mut app, &TONES)) {
        assert!((hz_and_level.1 - 1.0).abs() < 0.005, "{hz_and_level:?}");
    }
    for name in ["Gain", "Low", "Mid", "High", "Filter"] {
        for deck in ["A", "B"] {
            assert_eq!(app.knob(&format!("{name} {deck}")), 0.0);
        }
    }

    app.load("B", &file);
    app.drag("Crossfader", 1.0);
    app.click("Play B");
    for level in levels(&mut app, &TONES) {
        assert!((level - 1.0).abs() < 0.005, "{level}");
    }
}

/// EQF-2
#[test]
fn the_gain_changes_the_level() {
    let mut app = playing(&tones_file(&[TONE_A], LEVEL));
    for points in [35.0, 200.0, -150.0, -200.0] {
        app.turn("Gain A", points);
        let expected = from_db(&app.knob_text("Gain A"));
        let level = levels(&mut app, &[TONE_A])[0];
        assert!((level / expected - 1.0).abs() < 0.01, "{level}, {expected}");
    }
    assert_eq!(app.knob_text("Gain A"), "-12.0 dB");
    app.turn("Gain A", 200.0);
    assert_eq!(app.knob_text("Gain A"), "+12.0 dB");

    // The other deck has its own.
    app.load("B", &tones_file(&[TONE_B], LEVEL));
    app.drag("Crossfader", 1.0);
    app.click("Play B");
    assert_close(levels(&mut app, &[TONE_B])[0], 1.0, "deck B");
}

/// EQF-3
#[test]
fn each_equaliser_knob_acts_on_its_band() {
    let file = tones_file(&BANDS, LEVEL);
    for (band, name) in BAND_NAMES.into_iter().enumerate() {
        let knob = format!("{name} A");
        let mut app = playing(&file);
        for (points, text, expected) in [(-200.0, "off", 0.0), (200.0, "+6.0 dB", 1.995)] {
            app.turn(&knob, points);
            assert_eq!(app.knob_text(&knob), text);
            for (index, level) in levels(&mut app, &BANDS).into_iter().enumerate() {
                let expected = if index == band { expected } else { 1.0 };
                let what = format!("{knob} {text}, {} Hz", BANDS[index]);
                assert_close(level, expected, &what);
            }
        }
    }

    // All of them off: silence.
    let mut app = playing(&file);
    for name in BAND_NAMES {
        app.turn(&format!("{name} A"), -200.0);
    }
    app.listen();
    assert_eq!(peak(&app.listen()[0]), 0.0);
}

/// EQF-4
#[test]
fn the_filter_removes_highs_or_lows() {
    const TONES: [f32; 5] = [60.0, 300.0, 1_200.0, 5_000.0, 12_000.0];
    let file = tones_file(&TONES, LEVEL);
    for (points, side) in [(-20.0, '<'), (20.0, '>')] {
        let mut app = playing(&file);
        let mut previous = levels(&mut app, &TONES);
        let mut removed = 0;
        for _ in 0..5 {
            app.turn("Filter A", points);
            assert!(app.knob_text("Filter A").starts_with(side));
            let now = levels(&mut app, &TONES);
            for (now, previous) in now.iter().zip(&previous) {
                assert!(*now < previous + 0.01, "{now} after {previous}");
            }
            // From the side of the highs when going left, of the lows when going right.
            let mut ordered = now.clone();
            if side == '<' {
                ordered.reverse();
            }
            assert!(ordered.windows(2).all(|pair| pair[0] < pair[1] + 0.01));
            let gone = now.iter().filter(|level| **level < 0.1).count();
            assert!(gone >= removed);
            removed = gone;
            previous = now;
        }
        // At the end, only the last tone is still there.
        assert_eq!(removed, 4, "{previous:?}");
        app.double_click("Filter A");
        assert_eq!(app.knob_text("Filter A"), "off");
        for level in levels(&mut app, &TONES) {
            assert_close(level, 1.0, "filter off");
        }
    }
}

/// EQF-5
#[test]
fn knobs_move_without_clicks() {
    const HZ: f32 = 1_000.0;
    // The highest gain each one can give.
    for (name, highest) in [
        ("Gain A", 4.0),
        ("Low A", 2.0),
        ("Mid A", 2.0),
        ("High A", 2.0),
        ("Filter A", 1.0),
    ] {
        let mut app = playing(&tones_file(&[HZ], LEVEL));
        let mut heard = Vec::new();
        for points in [200.0, -200.0, -200.0, 200.0, 200.0] {
            // A single leap, the worst case.
            app.turn(name, points);
            heard.extend(&app.listen_for(0.1)[0]);
        }
        app.double_click(name);
        heard.extend(&app.listen_for(0.1)[0]);
        assert_no_clicks(&heard, HZ, LEVEL * highest);
    }
}

/// EQF-6
#[test]
fn knobs_follow_the_mouse() {
    let mut app = TestApp::start(&[CONSOLE]);
    app.turn("Mid B", 50.0);
    let position = app.knob("Mid B");
    assert!((position - 0.5).abs() < 0.01, "{position}");
    app.turn("Mid B", -100.0);
    let position = app.knob("Mid B");
    assert!((position + 0.5).abs() < 0.01, "{position}");
    // Near the centre it stays in the centre.
    app.turn("Mid B", 52.0);
    assert_eq!(app.knob("Mid B"), 0.0);

    app.hover_knob("Mid B");
    app.turn_wheel(2.0);
    let position = app.knob("Mid B");
    assert!((position - 0.1).abs() < 0.001, "{position}");
    app.turn_wheel(-3.0);
    app.turn_wheel(1.0);
    assert_eq!(app.knob("Mid B"), 0.0);

    app.turn("Mid B", 200.0);
    assert_eq!(app.knob("Mid B"), 1.0);
    app.double_click("Mid B");
    assert_eq!(app.knob_text("Mid B"), "0.0 dB");
    assert_eq!(app.knob("Mid A"), 0.0);
}

/// EQF-7
#[test]
fn knobs_survive_loads_and_devices() {
    let file = tones_file(&BANDS, LEVEL);
    let mut app = playing(&file);
    app.turn("Gain A", 50.0);
    app.turn("Low A", -200.0);
    app.turn("High A", -50.0);
    app.turn("Filter A", 30.0);
    let before = levels(&mut app, &BANDS);
    assert!(before[0] < 0.03 && before[1] > 1.5 && before[2] < before[1] * 0.6);

    app.load("A", &file);
    let assert_same = |app: &mut TestApp| {
        for (now, before) in levels(app, &BANDS).into_iter().zip(&before) {
            assert_close(now, *before, "after the change");
        }
    };
    assert_same(&mut app);
    app.choose_device(MONITOR);
    app.click("Play A");
    assert_same(&mut app);
}

/// EQF-8
#[test]
fn deck_meters_include_the_knobs() {
    // -20 dB.
    let mut app = playing(&tones_file(&[60.0], LEVEL));
    app.drag("Volume A", 0.0);
    let assert_meter = |app: &mut TestApp, expected: f32| {
        app.wait_seconds(2);
        app.listen();
        app.update();
        // It has started to fall by the time it is read.
        let level = app.meter("Level A").unwrap();
        assert!(
            (expected - 3.0..=expected + 0.6).contains(&level),
            "{level}"
        );
    };
    assert_meter(&mut app, -20.0);
    app.turn("Gain A", 200.0);
    assert_meter(&mut app, -8.0);
    app.turn("Low A", 200.0);
    assert_meter(&mut app, -2.0);
    app.double_click("Low A");
    app.turn("Filter A", 200.0);
    app.listen();
    app.wait_seconds(2);
    app.listen();
    app.update();
    assert_eq!(app.meter("Level A"), None);
}

/// Deck A with one tone, deck B with another, both playing. Only B reaches the audience.
fn two_decks() -> TestApp {
    let mut app = playing(&tones_file(&[TONE_A], LEVEL));
    app.load("B", &tones_file(&[TONE_B], LEVEL));
    app.click("Play B");
    app.drag("Crossfader", 1.0);
    app.drag("Volume A", 0.0);
    app
}

/// Levels of deck A and deck B in the master and in the headphones.
fn outputs(app: &mut TestApp) -> [[f32; 2]; 2] {
    app.listen_for(0.1);
    let channels = app.listen();
    assert_eq!(channels.len(), 4);
    assert!(channels[0] == channels[1] && channels[2] == channels[3]);
    [0, 2].map(|channel| [TONE_A, TONE_B].map(|hz| tone(&channels[channel], hz) / LEVEL))
}

fn assert_outputs(app: &mut TestApp, expected: [[f32; 2]; 2]) {
    let heard = outputs(app);
    for (heard, expected) in heard.iter().flatten().zip(expected.iter().flatten()) {
        assert_close(*heard, *expected, "one of the outputs");
    }
}

/// CUE-1
#[test]
fn cue_is_heard_in_the_headphones_only() {
    let mut app = two_decks();
    let master = [0.0, 1.0];
    assert_outputs(&mut app, [master, [0.0, 0.0]]);
    app.click("Cue A");
    assert_outputs(&mut app, [master, [1.0, 0.0]]);
    app.click("Cue B");
    assert_outputs(&mut app, [master, [1.0, 1.0]]);
    app.click("Cue A");
    assert_outputs(&mut app, [master, [0.0, 1.0]]);
    app.click("Cue B");
    assert_outputs(&mut app, [master, [0.0, 0.0]]);

    // What is heard is what the knobs do.
    app.click("Cue A");
    app.turn("Low A", -200.0);
    app.turn("Mid A", -200.0);
    let [_, [a, _]] = outputs(&mut app);
    assert!(a < 0.05, "{a}");
}

/// CUE-2
#[test]
fn cue_mix_blends_decks_and_master() {
    let half = std::f32::consts::FRAC_1_SQRT_2;
    let mut app = two_decks();
    app.click("Cue A");
    let master = [0.0, 1.0];
    assert_eq!(app.knob("Cue/Mix"), 0.0);
    assert_outputs(&mut app, [master, [1.0, 0.0]]);
    app.hover_knob("Cue/Mix");
    app.turn_wheel(20.0);
    assert_eq!(app.knob_text("Cue/Mix"), "50%");
    assert_outputs(&mut app, [master, [half, half]]);
    app.turn("Cue/Mix", 200.0);
    assert_outputs(&mut app, [master, [0.0, 1.0]]);
    // The mix follows the crossfader and the volumes.
    app.drag("Crossfader", 0.0);
    app.drag("Volume A", 1.0);
    assert_outputs(&mut app, [[1.0, 0.0], [1.0, 0.0]]);
}

/// CUE-3
#[test]
fn headphone_volume_is_independent() {
    let mut app = two_decks();
    app.click("Cue A");
    app.drag("Master", 0.0);
    assert_outputs(&mut app, [[0.0, 0.0], [1.0, 0.0]]);
    app.turn("Cue/Mix", 200.0);
    assert_outputs(&mut app, [[0.0, 0.0], [0.0, 1.0]]);

    app.drag("Master", 1.0);
    app.double_click("Headphones");
    assert_eq!(app.knob_text("Headphones"), "50%");
    assert_outputs(&mut app, [[0.0, 1.0], [0.0, 0.5]]);
    app.turn("Headphones", -200.0);
    app.listen();
    let channels = app.listen();
    assert!(peak(&channels[0]) > 0.0);
    assert_eq!(peak(&channels[2]), 0.0);
}

/// CUE-4
#[test]
fn headphones_need_four_channels() {
    const REASON: &str = "Headphones need a sound card with 4 channels";
    let mut app = two_decks();
    app.click("Cue A");
    assert!(app.is_enabled("Cue A") && !app.shows(REASON));

    app.choose_device(MONITOR);
    assert!(app.shows(REASON));
    for button in ["Cue A", "Cue B"] {
        assert!(!app.is_enabled(button));
        app.click(button);
    }
    app.turn("Cue/Mix", 100.0);
    app.turn("Headphones", -100.0);
    assert_eq!((app.knob("Cue/Mix"), app.knob("Headphones")), (0.0, 1.0));
    app.click("Play A");
    app.click("Play B");
    app.listen_for(0.1);
    let channels = app.listen();
    assert_eq!(channels.len(), 2);
    assert_close(tone(&channels[0], TONE_A) / LEVEL, 0.0, "cue in the master");

    // Back where they were.
    app.choose_device(CONSOLE);
    assert!(app.is_enabled("Cue A") && !app.shows(REASON));
    app.click("Play A");
    app.click("Play B");
    assert_outputs(&mut app, [[0.0, 1.0], [1.0, 0.0]]);
}

/// LIM-1
#[test]
fn the_limiter_avoids_distortion() {
    let mut app = playing(&tone_file(TONE_A));
    app.click("Cue A");
    let heard = |app: &mut TestApp| {
        app.listen();
        let channels = app.listen_for(1.0);
        [0, 2].map(|channel| {
            let sound = &channels[channel];
            (peak(sound), distortion(sound, TONE_A))
        })
    };
    for (level, distortion) in heard(&mut app) {
        assert!((level - 0.25).abs() < 0.001, "{level}");
        assert!(distortion < 0.002, "{distortion}");
    }

    // Four times louder, then doubled by the equaliser: twice the maximum.
    app.turn("Gain A", 200.0);
    app.turn("Low A", 200.0);
    app.turn("Mid A", 200.0);
    for (level, distortion) in heard(&mut app) {
        assert!(level > 0.95 && level <= 1.0, "{level}");
        // Cutting it would add more than 20%.
        assert!(distortion < 0.02, "{distortion}");
    }

    // Lowering the gain, it is untouched again.
    app.double_click("Gain A");
    app.double_click("Low A");
    app.double_click("Mid A");
    app.listen_for(1.0);
    for (level, distortion) in heard(&mut app) {
        assert!((level - 0.25).abs() < 0.001, "{level}");
        assert!(distortion < 0.002, "{distortion}");
    }
}

/// LIM-2
#[test]
fn the_window_shows_the_limiter() {
    let mut app = playing(&tone_file(TONE_A));
    app.play_along(0.5);
    assert!(!app.shows("limiting"));
    app.turn("Gain A", 200.0);
    app.turn("Mid A", 200.0);
    app.turn("Low A", 200.0);
    app.play_along(0.3);
    assert!(app.shows("limiting"));
    app.play_along(2.0);
    assert!(app.shows("limiting"));

    app.turn("Gain A", -100.0);
    app.play_along(2.0);
    assert!(!app.shows("limiting"));
}
