//! Acceptance criteria in `docs/features/tracks.md`.

use std::fs;

use crate::files::{
    AudioFile, STEPS, Sound, TONE_A, TONE_B, fixture, new_path, save, sine, step, steps_file,
    tone_file, two_tones,
};
use crate::support::{CONSOLE, MONITOR, SAMPLE_RATE, TestApp, assert_no_clicks, peak, tone};

/// Only deck A in the mix, at its original level.
fn deck_a_at_full() -> TestApp {
    let mut app = TestApp::start(&[MONITOR]);
    app.drag("Master", 1.0);
    app.drag("Crossfader", 0.0);
    app
}

/// TRK-1
#[test]
fn an_empty_deck_cannot_play() {
    let mut app = TestApp::start(&[CONSOLE]);
    assert!(app.shows("No track loaded"));
    for button in ["Play A", "Play B"] {
        assert!(!app.is_enabled(button));
        app.click(button);
    }
    assert!(app.listen().iter().all(|channel| peak(channel) == 0.0));
}

/// TRK-2
#[test]
fn load_prepares_the_chosen_track() {
    let mut app = deck_a_at_full();
    app.load("A", &fixture("tone.mp3"));

    assert!(app.shows("Two tones") && app.shows("Looped tests"));
    assert!(app.shows("0:00") && app.shows("-0:01"));
    assert!(app.is_enabled("Play A") && !app.is_enabled("Play B"));
    assert_eq!(peak(&app.listen()[0]), 0.0);

    // Without tags, the file name.
    app.load("B", &fixture("tone.flac"));
    assert!(app.shows("tone.flac"));
}

/// TRK-3
#[test]
fn cancelling_the_dialog_changes_nothing() {
    let mut app = TestApp::start(&[CONSOLE]);
    app.load("A", &fixture("tone.mp3"));
    app.add_folder(None);
    assert!(app.shows("Two tones") && app.is_enabled("Play A") && app.is_enabled("Add folder"));
    assert!(app.shows("0 tracks") && !app.is_enabled("Load A"));
}

/// TRK-4
#[test]
fn a_dropped_file_loads_on_that_deck() {
    for (across, on, off) in [(0.1, "Play A", "Play B"), (0.9, "Play B", "Play A")] {
        let mut app = TestApp::start(&[CONSOLE]);
        app.drop_file(&fixture("tone.mp3"), across);
        assert!(app.is_enabled(on) && !app.is_enabled(off));
    }
}

/// TRK-5
#[test]
fn every_format_plays() {
    let files = [
        // LAME lowers the level by 5% when encoding.
        (fixture("tone.mp3"), 0.95),
        (fixture("tone.flac"), 1.0),
        (fixture("tone.m4a"), 1.0),
        (two_tones().write_wav("tone.wav"), 1.0),
        (two_tones().write_aiff("tone.aiff"), 1.0),
        (two_tones().write_aiff("UPPERCASE.AIF"), 1.0),
    ];
    for (file, encoded_level) in files {
        let name = file.file_name().unwrap().display();
        let mut app = deck_a_at_full();
        app.load("A", &file);
        app.click("Play A");
        let sound = app.listen_for(3.0);

        let middle = SAMPLE_RATE as usize / 2..SAMPLE_RATE as usize * 3 / 2;
        let (left, right) = (&sound[0][middle.clone()], &sound[1][middle]);
        for (channel, own, other, level) in [(left, 440.0, 660.0, 0.5), (right, 660.0, 440.0, 0.25)]
        {
            let heard = tone(channel, own);
            assert!(
                (heard - level * encoded_level).abs() < 0.01,
                "{name}: {heard}"
            );
            assert!(tone(channel, other) < 0.01, "{name}: channels mixed up");
        }
        let last = sound[0]
            .iter()
            .rposition(|sample| sample.abs() > 0.05)
            .unwrap();
        let seconds = last as f32 / SAMPLE_RATE as f32;
        assert!((seconds - 2.0).abs() < 0.15, "{name}: {seconds} s");
    }
}

/// TRK-6
#[test]
fn rate_and_channels_are_adapted() {
    for rate in [22_050, 48_000, 96_000] {
        let sound = Sound::new(rate, 1, 1.0, |_, time| sine(440.0, 0.25, time));
        let mut app = deck_a_at_full();
        app.load("A", &sound.write_wav("mono.wav"));
        app.click("Play A");
        let heard = app.listen_for(1.5);

        assert_eq!(heard[0], heard[1]);
        let level = tone(&heard[0][4_410..SAMPLE_RATE as usize - 4_410], 440.0);
        assert!((level - 0.25).abs() < 0.005, "{rate} Hz: {level}");
        // The last sound: what the filters of the mixer leave behind is far below this.
        let last = heard[0].iter().rposition(|sample| sample.abs() > 0.01);
        let last = last.unwrap();
        // The limiter delays everything by 2 ms.
        let end = SAMPLE_RATE as usize * 1_002 / 1_000;
        assert!(last.abs_diff(end) < 200, "{rate} Hz: {last}");
    }
}

/// TRK-7
#[test]
fn loading_does_not_disturb_the_other_deck() {
    let mut app = deck_a_at_full();
    app.load("A", &tone_file(TONE_A));
    app.click("Play A");
    let mut heard = app.listen_for(0.1)[0].clone();

    let long =
        Sound::new(44_100, 2, 60.0, |_, time| sine(TONE_B, 0.25, time)).write_wav("long.wav");
    app.start_loading("B", &long);
    assert!(app.is_loading() && !app.is_enabled("Play B"));
    while app.is_loading() {
        assert!(
            heard.len() < SAMPLE_RATE as usize * 19,
            "loading takes too long"
        );
        heard.extend(&app.listen_for(0.01)[0]);
        app.update();
    }
    heard.extend(&app.listen_for(0.1)[0]);

    assert!(app.is_enabled("Play B") && app.shows("Pause A"));
    assert_no_clicks(&heard, TONE_A, 0.25);
    let whole = heard.len() / 441 * 441;
    assert!((tone(&heard[882..whole], TONE_A) - 0.25).abs() < 0.005);
}

/// TRK-8
#[test]
fn a_playing_deck_goes_on_with_the_new_track() {
    let mut app = deck_a_at_full();
    app.load("A", &tone_file(TONE_A));
    app.click("Play A");
    app.listen();

    // The old track is heard until the new one is ready.
    let steps = steps_file();
    app.start_loading("A", &steps);
    let mut heard = Vec::new();
    while app.is_loading() {
        assert!(app.shows("Pause A") && app.is_enabled("Pause A"));
        heard.extend(&app.listen_for(0.01)[0]);
        app.update();
    }
    heard.extend(&app.listen_for(0.1)[0]);
    assert_no_clicks(&heard, STEPS[0], 0.25);

    // Then the new one, from the beginning and without pressing Play again.
    assert!(app.shows("steps.wav") && app.shows("Pause A"));
    assert_eq!(step(&mut app), 0);
    app.listen_for(1.0);
    assert_eq!(step(&mut app), 1);

    // Dropping a file does the same.
    app.drop_file(&tone_file(TONE_B), 0.1);
    app.listen();
    assert!((tone(&app.listen()[0], TONE_B) - 0.25).abs() < 0.005);
}

/// TRK-9
#[test]
fn the_last_load_wins() {
    let mut app = deck_a_at_full();
    let long =
        Sound::new(44_100, 2, 60.0, |_, time| sine(TONE_B, 0.25, time)).write_wav("long.wav");
    app.start_loading("A", &long);
    app.load("A", &tone_file(TONE_A));
    assert!(app.shows("tone 220 Hz.wav"));

    // Time for the first one to arrive, if it were still on its way.
    std::thread::sleep(std::time::Duration::from_millis(500));
    app.update();
    assert!(app.shows("tone 220 Hz.wav") && !app.shows("long.wav"));
    app.click("Play A");
    app.listen();
    assert!((tone(&app.listen()[0], TONE_A) - 0.25).abs() < 0.005);
}

/// TRK-10
#[test]
fn a_file_that_does_not_load_shows_the_reason() {
    let too_long = Sound {
        sample_rate: 1_000,
        channels: 1,
        samples: vec![0; 31 * 60 * 1_000],
    };
    let files: [(AudioFile, &str); 6] = [
        (new_path("missing.mp3"), "cannot be opened"),
        (save("notes.txt", b"not music"), "not supported"),
        (save("noise.wav", &[7; 5_000]), "no audio"),
        (save("empty.mp3", b""), "no audio"),
        (
            Sound::new(44_100, 3, 0.1, |_, _| 0.1).write_wav("three.wav"),
            "3 channels",
        ),
        (too_long.write_wav("endless.wav"), "longer than 30 minutes"),
    ];
    let mut app = deck_a_at_full();
    app.load("A", &tone_file(TONE_A));
    for (file, reason) in files {
        app.load("A", &file);
        let name = file.file_name().unwrap().to_str().unwrap();
        assert!(app.shows(&format!("Cannot load {name}")), "{name}");
        assert!(app.shows(reason), "{name}: {reason}");
        assert!(app.shows("tone 220 Hz.wav"));
    }
    app.click("Play A");
    app.load("A", &new_path("missing.mp3"));
    assert!(app.shows("Cannot load missing.mp3") && app.shows("Pause A"));
    app.listen();
    assert!((tone(&app.listen()[0], TONE_A) - 0.25).abs() < 0.005);
}

/// TRK-11
#[test]
fn play_resumes_where_it_paused() {
    let mut app = deck_a_at_full();
    app.load("A", &steps_file());
    app.click("Play A");
    app.listen_for(2.3);
    app.click("Pause A");
    app.listen_for(5.0);
    assert!(app.shows("0:02"));

    app.click("Play A");
    app.listen_for(0.05);
    assert_eq!(step(&mut app), 2);
}

/// TRK-12
#[test]
fn the_deck_stops_at_the_end() {
    let mut app = deck_a_at_full();
    app.load("A", &steps_file());
    app.click("Play A");
    app.listen_for(4.5);
    app.update();
    assert!(app.shows("Play A") && app.shows("0:04") && app.shows("-0:00"));
    assert_eq!(peak(&app.listen()[0]), 0.0);

    app.click("Play A");
    app.listen_for(0.05);
    app.update();
    assert!(app.shows("Pause A"));
    assert_eq!(step(&mut app), 0);
}

/// TRK-13
#[test]
fn the_position_bar_moves_the_track() {
    let mut app = deck_a_at_full();
    app.load("A", &steps_file());

    // Paused.
    app.drag("Position A", 0.65);
    app.listen_for(0.05);
    app.update();
    assert!(app.shows("0:02") && app.shows("-0:01"));
    assert_eq!(peak(&app.listen()[0]), 0.0);
    app.click("Play A");
    app.listen_for(0.05);
    assert_eq!(step(&mut app), 2);

    // Playing.
    let mut heard = app.listen_for(0.05)[0].clone();
    app.drag("Position A", 0.3);
    heard.extend(&app.listen_for(0.1)[0]);
    assert_no_clicks(&heard, 600.0, 0.25);
    assert_eq!(step(&mut app), 1);
    app.update();
    assert!(app.shows("0:01"));

    // To the very end and back.
    app.drag("Position A", 1.0);
    app.listen_for(0.1);
    app.update();
    assert!(app.shows("Play A"));
    app.drag("Position A", 0.0);
    app.click("Play A");
    app.listen_for(0.05);
    assert_eq!(step(&mut app), 0);
}

/// TRK-14
#[test]
fn tracks_survive_a_device_change() {
    let mut app = TestApp::start(&[MONITOR, CONSOLE]);
    app.drag("Master", 1.0);
    app.drag("Crossfader", 0.0);
    app.load("A", &steps_file());
    app.click("Play A");
    app.listen_for(2.3);
    app.update();
    app.choose_device(MONITOR);

    assert!(app.shows("steps.wav") && app.shows("0:02"));
    assert_eq!(peak(&app.listen()[0]), 0.0);
    app.click("Play A");
    app.listen_for(0.05);
    assert_eq!(step(&mut app), 2);
}

/// The user's files are never modified.
#[test]
fn loading_leaves_the_file_untouched() {
    let file = tone_file(TONE_A);
    let before = (
        fs::read(&*file).unwrap(),
        fs::metadata(&*file).unwrap().modified().unwrap(),
    );
    let mut app = deck_a_at_full();
    app.load("A", &file);
    app.click("Play A");
    app.listen();
    let after = (
        fs::read(&*file).unwrap(),
        fs::metadata(&*file).unwrap().modified().unwrap(),
    );
    assert!(before == after);
}
