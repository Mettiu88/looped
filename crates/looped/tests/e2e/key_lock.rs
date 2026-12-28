//! Acceptance criteria in `docs/features/key-lock.md`.

use std::path::Path;

use crate::console::light;
use crate::files::{Sound, beats_file, sine, song_file, steps_file, tone_file};
use crate::scratch::{LET_GO, TOUCH, pitch, turn};
use crate::support::{MONITOR, SAMPLE_RATE, TestApp, assert_no_clicks, tone};

const HZ: f32 = 1_000.0;
const LEVEL: f32 = 0.25;
const KEY: [[u8; 3]; 2] = [[0x90, 0x2B, 0x7F], [0x80, 0x2B, 0x00]];

/// With the master at full, only deck A in the mix, and its tempo fader going up to ±16%.
fn start(file: &Path, key_lock: bool) -> TestApp {
    let mut app = TestApp::start_with_console(&[]);
    app.console(&[[0xBE, 0x23, 127], [0xBF, 0x08, 0]]);
    app.click("Range 16% A");
    app.load("A", file);
    if key_lock {
        app.click("Key lock A");
    }
    app
}

/// Moves the tempo fader of the console. Returns the speed.
fn set_tempo(app: &mut TestApp, percent: f64) -> f64 {
    let position = (percent / 16.0 * 8_192.0 + 8_192.0).clamp(0.0, 16_383.0) as u16;
    let [coarse, fine] = [position / 128, position % 128].map(|part| part as u8);
    app.console(&[[0xB0, 0x09, coarse], [0xB0, 0x29, fine]]);
    let shown = app.tempo("A");
    assert!((shown - percent).abs() < 0.01, "{shown}");
    1.0 + shown / 100.0
}

fn position(app: &mut TestApp, deck: &str) -> f64 {
    app.update();
    app.knob(&format!("Position {deck}"))
}

/// When each beat of `beats_file` begins, in seconds.
fn beats(heard: &[f32]) -> Vec<f64> {
    let rate = f64::from(SAMPLE_RATE);
    let mut found: Vec<f64> = Vec::new();
    // The first moment with a fifth of the energy of a beat, which lasts 50 ms.
    let whole: f32 = 0.05 * SAMPLE_RATE as f32 * 0.8 * 0.8 / 2.0;
    let window = SAMPLE_RATE as usize / 50;
    let mut energy = 0.0;
    for (index, sample) in heard.iter().enumerate() {
        energy += sample * sample;
        if index >= window {
            energy -= heard[index - window].powi(2);
        }
        let time = index as f64 / rate;
        if energy > whole / 5.0 && found.last().is_none_or(|last| time - last > 0.15) {
            found.push(time);
        }
    }
    found
}

/// LCK-1
#[test]
fn the_pitch_stays() {
    for hz in [100.0, HZ, 5_000.0] {
        let mut app = start(&tone_file(hz), true);
        app.click("Play A");
        for percent in [-16.0, -8.0, -1.0, 0.0, 3.0, 8.0, 15.99] {
            let speed = set_tempo(&mut app, percent);
            app.listen_for(0.2);
            let from = position(&mut app, "A");
            let heard = &app.listen_for(1.0)[0];
            let level = tone(heard, hz);
            assert!(
                (level / LEVEL - 1.0).abs() < 0.02,
                "{hz} Hz, {percent}%: {level}"
            );
            for part in heard.chunks_exact(heard.len() / 4) {
                let level = tone(part, hz);
                assert!((level / LEVEL - 1.0).abs() < 0.05, "{hz} Hz, {percent}%");
            }
            let gone = position(&mut app, "A") - from;
            assert!((gone - speed).abs() < 0.01, "{gone} at {percent}%");
        }
    }

    // Left and right stay where they are.
    let sides = Sound::new(SAMPLE_RATE, 2, 5.0, |channel, time| match channel {
        0 => sine(440.0, 0.25, time),
        _ => sine(660.0, 0.125, time),
    });
    let mut app = start(&sides.write_wav("sides.wav"), true);
    set_tempo(&mut app, 8.0);
    app.click("Play A");
    app.listen_for(0.5);
    let heard = app.listen_for(1.0);
    for (channel, hz, level, other) in [(0, 440.0, 0.25, 660.0), (1, 660.0, 0.125, 440.0)] {
        assert!((tone(&heard[channel], hz) / level - 1.0).abs() < 0.02);
        assert!(tone(&heard[channel], other) < 0.001);
    }
}

/// LCK-2
#[test]
fn the_beats_stay_in_place() {
    for (rate, percent) in [
        (44_100, -16.0),
        (44_100, -8.0),
        (44_100, 4.0),
        (44_100, 8.0),
        (44_100, 15.99),
        (48_000, -8.0),
        (48_000, 8.0),
    ] {
        let listen = |key_lock| {
            let mut app = start(&beats_file(rate, 0.1, 0.5), key_lock);
            let speed = set_tempo(&mut app, percent);
            app.click("Play A");
            let heard = app.listen_for(3.9 / speed as f32)[0].clone();
            (beats(&heard), position(&mut app, "A"))
        };
        let ((locked, locked_position), (plain, plain_position)) = (listen(true), listen(false));
        assert_eq!(locked_position, plain_position);
        assert_eq!((locked.len(), plain.len()), (8, 8), "{percent}%");
        for (locked, plain) in locked.iter().zip(&plain) {
            let away = (locked - plain) * 1_000.0;
            assert!(away.abs() < 5.0, "{away:.1} ms at {percent}%");
        }
    }
}

/// LCK-3
#[test]
fn the_original_tempo_is_untouched() {
    let file = song_file(44_100, 120.0, 0.1);
    let mut apps = [true, false].map(|key_lock| start(&file, key_lock));
    let mut listen = |percent: Option<f64>| {
        let [locked, plain] = apps.each_mut().map(|app| {
            match percent {
                Some(percent) => drop(set_tempo(app, percent)),
                None => app.click("Play A"),
            }
            app.listen_for(0.05);
            app.listen_for(2.0)[0].clone()
        });
        locked == plain
    };
    assert!(listen(None));
    assert!(!listen(Some(4.0)));
    // Also after having been elsewhere.
    assert!(listen(Some(0.0)));
}

/// LCK-4
#[test]
fn key_lock_makes_no_clicks() {
    let mut app = start(&tone_file(HZ), false);
    app.click("Play A");
    let mut heard = Vec::new();
    // The last movements pass by the original tempo, and push and slow down around it.
    for percent in [8.0, 15.99, -3.0, 0.5, 0.0] {
        set_tempo(&mut app, percent);
        for _ in 0..4 {
            heard.extend(&app.listen_for(0.0833)[0]);
            app.console(&KEY);
        }
        app.console(&KEY);
        heard.extend(&app.listen_for(0.1)[0]);
        app.console(&[[0x90, 0x0B, 0x7F]]);
        heard.extend(&app.listen_for(0.0921)[0]);
        app.console(&[[0x80, 0x0B, 0x00]]);
        heard.extend(&app.listen_for(0.1)[0]);
        app.console(&KEY);
    }
    // Pauses.
    app.console(&KEY);
    set_tempo(&mut app, 8.0);
    for _ in 0..3 {
        app.console(&[[0x90, 0x00, 0x7F], [0x80, 0x00, 0x00]]);
        heard.extend(&app.listen_for(0.2)[0]);
    }
    assert!(heard.len() > SAMPLE_RATE as usize);
    assert_no_clicks(&heard, HZ * 1.2, LEVEL);
}

/// LCK-5
#[test]
fn jumps_and_loops_stay_precise() {
    // A jump is heard at once, and what was there before is not.
    let mut app = start(&steps_file(), true);
    set_tempo(&mut app, 8.0);
    app.click("Play A");
    app.listen_for(0.5);
    for (along, hz, other) in [(0.55, 500.0, 300.0), (0.3, 400.0, 500.0)] {
        app.press("Position A", along);
        app.release("Position A", along);
        app.listen_for(0.03);
        let heard = &app.listen_for(0.1)[0];
        assert!(tone(heard, hz) > 0.9 * LEVEL, "{}", tone(heard, hz));
        assert!(tone(heard, other) < 0.05 * LEVEL);
    }

    // The same loop, with and without: the beats come back at the same times.
    let listen = |key_lock| {
        let mut app = start(&beats_file(44_100, 0.1, 0.5), key_lock);
        // The ends of the loop depend on whether there is a grid.
        app.wait_while("Looking for the beat...");
        let speed = set_tempo(&mut app, 8.0) as f32;
        app.click("Play A");
        app.listen_for(0.02);
        app.console(&[[0x94, 0x36, 0x7F], [0x84, 0x36, 0x00]]);
        app.listen_for(1.0 / speed);
        app.console(&[[0x94, 0x37, 0x7F], [0x84, 0x37, 0x00]]);
        let heard = app.listen_for(10.0)[0].clone();
        (beats(&heard), position(&mut app, "A"))
    };
    let ((locked, locked_position), (plain, plain_position)) = (listen(true), listen(false));
    assert_eq!(locked_position, plain_position);
    assert!(
        plain_position < 1.2 && plain.len() > 20,
        "{plain_position}, {plain:?}"
    );
    assert_eq!(locked.len(), plain.len());
    for (locked, plain) in locked.iter().zip(&plain) {
        assert!((locked - plain).abs() < 0.005, "{locked} and {plain}");
    }

    // SYNC brings the beats together as it does without.
    let listen = |key_lock| {
        let mut app = start(&song_file(44_100, 126.0, 0.3), key_lock);
        app.wait_while("Looking for the beat...");
        app.load_with_beats("B", &song_file(44_100, 120.0, 0.1));
        app.click("Play B");
        app.play_along(1.0);
        app.click("Play A");
        app.play_along(0.77);
        app.click("Sync A");
        app.play_along(1.0);
        ["A", "B"].map(|deck| position(&mut app, deck))
    };
    let (locked, plain) = (listen(true), listen(false));
    assert_eq!(locked, plain);
}

/// LCK-6
#[test]
fn scratching_changes_the_pitch() {
    let mut app = start(&tone_file(HZ), true);
    set_tempo(&mut app, 8.0);
    app.click("Play A");
    app.play_along(3.0);
    app.console(&[TOUCH]);
    for speed in [0.5, 1.5, -0.8] {
        let (heard, _) = turn(&mut app, 0.6, |_| speed);
        let heard = pitch(&heard[SAMPLE_RATE as usize / 4..]);
        let expected = HZ * speed.abs() as f32;
        assert!((heard / expected - 1.0).abs() < 0.02, "{heard} at {speed}");
    }
    app.console(&[LET_GO]);
    app.play_along(0.5);
    let heard = pitch(&app.play_along(0.5));
    assert!((heard - HZ).abs() < 3.0, "{heard}");
}

/// LCK-7
#[test]
fn key_lock_is_chosen_from_both() {
    let mut app = start(&tone_file(HZ), false);
    set_tempo(&mut app, 8.0);
    app.click("Play A");
    let light = |app: &mut TestApp, status| light(&app.sent_to_console(), status, 0x0D);
    let is_locked = |app: &mut TestApp| {
        app.listen_for(0.2);
        let heard = pitch(&app.listen_for(0.5)[0]);
        assert!((heard - HZ).abs() < 5.0 || (heard - HZ * 1.08).abs() < 5.0);
        heard < HZ * 1.04
    };
    assert!(!is_locked(&mut app));
    assert_eq!(light(&mut app, 0x80), Some(0));
    app.console(&KEY);
    assert!(is_locked(&mut app));
    assert_eq!(light(&mut app, 0x80), Some(0x7F));
    app.click("Key lock A");
    assert!(!is_locked(&mut app));
    assert_eq!(light(&mut app, 0x80), Some(0));

    // Each deck has its own, which survives a new track and another output.
    app.click("Key lock B");
    assert_eq!(light(&mut app, 0x81), Some(0x7F));
    assert!(!is_locked(&mut app));
    app.click("Key lock A");
    app.load("A", &tone_file(HZ));
    assert!(is_locked(&mut app));
    app.choose_device(MONITOR);
    app.click("Play A");
    assert!(is_locked(&mut app));
}
