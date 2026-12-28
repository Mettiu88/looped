//! Acceptance criteria in `docs/features/waveforms.md`.

use looped::waveform_view::{COLOURS, dimmed};

use crate::files::{AudioFile, MIDS_HZ, Sound, beats_file, new_path, sine, step, steps_file};
use crate::support::{CLOSE, MONITOR, Picture, TestApp, assert_same_places, peak};

const BASS_HZ: f32 = 60.0;
const TREBLE_HZ: f32 = 8_000.0;

fn start() -> TestApp {
    let mut app = TestApp::start(&[MONITOR]);
    app.drag("Master", 1.0);
    app.drag("Crossfader", 0.0);
    app
}

/// Each second has its own pitch and level.
fn seconds_file(seconds: &[(f32, f32)]) -> AudioFile {
    let wave = |_, time: f64| {
        let (hz, level) = seconds[time as usize];
        sine(hz, level, time)
    };
    Sound::new(44_100, 1, seconds.len() as f32, wave).write_wav("seconds.wav")
}

/// Seconds across a scrolling waveform, from its beats, which are one second apart.
fn seconds_across(picture: &Picture) -> f32 {
    let beats = picture.beats();
    (beats.len() - 1) as f32 / (beats.last().unwrap() - beats[0])
}

/// WAV-1
#[test]
fn an_empty_deck_has_a_flat_waveform() {
    let app = TestApp::start(&[MONITOR]);
    for name in ["Waveform A", "Waveform B", "Position A", "Position B"] {
        assert!(app.picture(name).is_flat(), "{name}");
    }
}

/// WAV-2
#[test]
fn the_waveform_follows_the_level() {
    let mut app = start();
    let levels = [0.0, 0.8, 0.0, 0.3];
    app.load("A", &seconds_file(&levels.map(|level| (MIDS_HZ, level))));

    let (scrolling, whole) = (app.picture("Waveform A"), app.picture("Position A"));
    assert!(scrolling.has_flat_line && whole.has_flat_line);
    for (second, level) in levels.into_iter().enumerate() {
        let middle = second as f32 + 0.5;
        // At the start of the track, eight seconds across.
        for drawn in [
            scrolling.level(0.5 + middle / 8.0),
            whole.level(middle / 4.0),
        ] {
            assert!((drawn - level).abs() < 0.03, "second {second}: {drawn}");
        }
    }
    // Before the beginning.
    assert_eq!(scrolling.level(0.4), 0.0);
    assert!(app.picture("Waveform B").is_flat() && app.picture("Position B").is_flat());
}

/// WAV-3
#[test]
fn each_band_has_its_colour() {
    let mut app = start();
    app.load(
        "B",
        &seconds_file(&[(BASS_HZ, 0.8), (MIDS_HZ, 0.8), (TREBLE_HZ, 0.8)]),
    );
    let (scrolling, whole) = (app.picture("Waveform B"), app.picture("Position B"));
    for second in 0..3 {
        let middle = second as f32 + 0.5;
        for (band, colour) in COLOURS.into_iter().enumerate() {
            for height in [
                scrolling.height(0.5 + middle / 8.0, colour),
                whole.height(middle / 3.0, colour),
            ] {
                if band == second {
                    assert!(height > 0.5, "band {band}, second {second}: {height}");
                } else {
                    assert!(height < 0.15, "band {band}, second {second}: {height}");
                }
            }
        }
    }
}

/// WAV-4
#[test]
fn the_centre_line_marks_what_is_heard() {
    // Ten seconds with a sound at the start, at 3 s and at the end.
    let wave = |_, time: f64| match time {
        0.0..0.1 | 3.0..3.1 | 9.9.. => sine(MIDS_HZ, 0.8, time),
        _ => 0.0,
    };
    let file = Sound::new(44_100, 1, 10.0, wave).write_wav("marks.wav");
    let mut app = start();
    app.load("A", &file);
    app.click("Zoom in");
    app.click("Zoom in");

    let sides = |app: &TestApp| {
        let picture = app.picture("Waveform A");
        assert_eq!(picture.position, Some(0.5));
        (
            picture.level(0.5 - CLOSE) > 0.5,
            picture.level(0.5 + CLOSE) > 0.5,
        )
    };
    assert_eq!(sides(&app), (false, true));

    // Along the track: what is under the line is what Play makes heard.
    for (position, sound) in [(0.3, true), (0.29, false)] {
        app.drag("Position A", position);
        app.listen();
        app.update();
        assert_eq!(sides(&app), (false, sound));
        app.click("Play A");
        assert_eq!(peak(&app.listen_for(0.05)[0]) > 0.5, sound);
        app.click("Pause A");
        app.listen();
    }

    // While playing: when the sound begins, it is under the line.
    app.drag("Position A", 0.25);
    app.click("Play A");
    let mut steps = 0;
    while peak(&app.play_along(1.0 / 60.0)) < 0.1 {
        steps += 1;
        assert!(steps < 60, "the sound at 3 s was not heard");
    }
    let begins = app.picture("Waveform A").beats()[0];
    // Two seconds across: within 30 ms.
    assert!((begins - 0.5).abs() < 0.015, "{begins}");

    app.drag("Position A", 1.0);
    app.listen();
    app.update();
    assert_eq!(sides(&app), (true, false));
}

/// WAV-5
#[test]
fn the_waveform_scrolls_while_playing() {
    let mut app = start();
    app.load("A", &beats_file(44_100, 0.3, 1.0));
    let first = |app: &TestApp| app.picture("Waveform A").beats()[0];
    let start = first(&app);
    app.click("Play A");
    app.play_along(0.1);

    let mut previous = first(&app);
    for _ in 0..60 {
        app.play_along(1.0 / 60.0);
        let now = first(&app);
        assert!(now < previous, "from {previous} to {now}");
        previous = now;
    }
    // A bit more than one second out of eight.
    let moved = start - previous;
    assert!((moved - 1.1 / 8.0).abs() < 0.01, "{moved}");

    app.click("Pause A");
    app.play_along(0.1);
    let paused = app.picture("Waveform A").beats();
    app.play_along(1.0);
    assert_eq!(app.picture("Waveform A").beats(), paused);
}

/// WAV-6
#[test]
fn both_decks_share_the_time_scale() {
    let mut app = start();
    app.load("A", &beats_file(44_100, 0.3, 1.0));
    app.load("B", &beats_file(48_000, 0.8, 1.0));
    // Half a second apart, like the beats in the two files.
    app.drag("Position A", 1.0 / 8.0);
    app.drag("Position B", 1.5 / 8.0);
    app.listen();
    app.update();
    let a = app.picture("Waveform A").beats();
    assert_eq!(a.len(), 5);
    assert_same_places(&app.picture("Waveform B").beats(), &a);

    app.click("Play A");
    app.click("Play B");
    for _ in 0..10 {
        app.play_along(0.1);
        let a = app.picture("Waveform A").beats();
        assert_same_places(&app.picture("Waveform B").beats(), &a);
    }
}

/// WAV-7
#[test]
fn zoom_changes_both_waveforms() {
    let mut app = start();
    for deck in ["A", "B"] {
        app.load(deck, &beats_file(44_100, 0.3, 1.0));
        app.drag(&format!("Position {deck}"), 0.5);
    }
    app.listen();
    app.update();
    let assert_zoom = |app: &TestApp, seconds: f32| {
        for name in ["Waveform A", "Waveform B"] {
            let across = seconds_across(&app.picture(name));
            assert!((across / seconds - 1.0).abs() < 0.02, "{name}: {across} s");
        }
        assert!(app.shows(&format!("{seconds} s")));
    };

    assert_zoom(&app, 8.0);
    for seconds in [4.0, 2.0] {
        assert!(app.is_enabled("Zoom in"));
        app.click("Zoom in");
        assert_zoom(&app, seconds);
    }
    assert!(!app.is_enabled("Zoom in"));
    for seconds in [4.0, 8.0, 16.0, 32.0] {
        assert!(app.is_enabled("Zoom out"));
        app.click("Zoom out");
        assert_zoom(&app, seconds);
    }
    assert!(!app.is_enabled("Zoom out"));

    app.hover("Waveform B", 0.2);
    app.turn_wheel(1.0);
    assert_zoom(&app, 16.0);
    app.hover("Waveform A", 0.8);
    app.turn_wheel(10.0);
    assert_zoom(&app, 2.0);
    app.turn_wheel(-1.0);
    assert_zoom(&app, 4.0);
    // Elsewhere the wheel does not zoom.
    app.hover("Position A", 0.5);
    app.turn_wheel(-1.0);
    assert_zoom(&app, 4.0);
}

/// WAV-8
#[test]
fn the_whole_track_moves_the_position() {
    let mut app = start();
    app.load("A", &steps_file());

    // A click, paused.
    app.press("Position A", 0.65);
    app.release("Position A", 0.65);
    app.listen();
    app.update();
    assert!(app.shows("0:02") && app.shows("Play A"));
    app.click("Play A");
    app.listen_for(0.05);
    assert_eq!(step(&mut app), 2);

    // A click, playing.
    app.press("Position A", 0.05);
    app.release("Position A", 0.05);
    app.listen_for(0.05);
    assert_eq!(step(&mut app), 0);

    // Dragging: the track follows the hand, and goes on when the hand is still.
    app.press("Position A", 0.3);
    app.listen_for(0.05);
    assert_eq!(step(&mut app), 1);
    app.hover("Position A", 0.8);
    app.listen_for(0.05);
    assert_eq!(step(&mut app), 3);
    app.hover("Position A", 0.55);
    app.listen_for(0.05);
    assert_eq!(step(&mut app), 2);
    app.update();
    app.listen_for(0.7);
    assert_eq!(step(&mut app), 3);
    app.release("Position A", 0.55);
    assert_eq!(step(&mut app), 3);
}

/// WAV-9
#[test]
fn the_whole_track_shows_the_position() {
    let mut app = start();
    app.load("A", &seconds_file(&[(MIDS_HZ, 0.8); 4]));
    let assert_position = |app: &TestApp, expected: f32| {
        let picture = app.picture("Position A");
        let line = picture.position.unwrap();
        assert!((line - expected).abs() < 0.02, "{line}");
        for tenth in 0..10 {
            let along = tenth as f32 / 10.0 + 0.05;
            if (along - line).abs() > 0.01 {
                let (played, to_come) = if along < line {
                    (dimmed(COLOURS[1]), COLOURS[1])
                } else {
                    (COLOURS[1], dimmed(COLOURS[1]))
                };
                let height = picture.height(along, played);
                assert!(height > 0.7, "{height} at {along}, line at {line}");
                assert_eq!(picture.height(along, to_come), 0.0);
            }
        }
    };
    assert_position(&app, 0.0);
    app.drag("Position A", 0.25);
    assert_position(&app, 0.25);
    app.click("Play A");
    app.play_along(1.0);
    assert_position(&app, 0.5);
    app.drag("Position A", 1.0);
    assert_position(&app, 1.0);
}

/// WAV-10
#[test]
fn a_new_track_replaces_the_waveforms() {
    let mut app = start();
    app.load("A", &seconds_file(&[(MIDS_HZ, 0.8); 4]));
    app.click("Play A");
    app.play_along(1.0);
    let assert_only = |app: &TestApp, band: usize, scrolling: f32, whole: f32| {
        for (name, along) in [("Waveform A", scrolling), ("Position A", whole)] {
            let picture = app.picture(name);
            for (index, colour) in COLOURS.into_iter().enumerate() {
                let height = picture.height(along, colour);
                assert_eq!(height > 0.5, index == band, "{name}, {index}: {height}");
            }
        }
    };
    assert_only(&app, 1, 0.6, 0.9);

    // A file that does not load leaves everything as it was.
    app.load("A", &new_path("missing.mp3"));
    assert_only(&app, 1, 0.6, 0.9);

    app.load("A", &seconds_file(&[(BASS_HZ, 0.8); 2]));
    assert_only(&app, 0, 0.6, 0.9);
    // From the beginning, and only as long as the new track.
    let picture = app.picture("Waveform A");
    assert_eq!(picture.level(0.45), 0.0);
    assert_eq!(picture.level(0.5 + 2.1 / 8.0), 0.0);
}
