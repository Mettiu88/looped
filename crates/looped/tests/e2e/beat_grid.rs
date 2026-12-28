//! Acceptance criteria in `docs/features/beat-grid.md`.

use std::path::Path;

use std::fs;

use looped::library::Places;
use looped::waveform_view::{BAR_COLOUR, BEAT_COLOUR};

use crate::files::{AudioFile, Sound, new_path, played_by_hand, sine, song_file, tone_file};
use crate::support::{CLOSE, CONSOLE, MONITOR, SAMPLE_RATE, TestApp, assert_no_clicks, peak};

fn places(folder: &AudioFile) -> Places {
    Places {
        serato: folder.join("serato"),
        data: folder.join("looped"),
    }
}

/// Lines on a waveform: where they are, and whether they begin a bar.
fn lines(app: &TestApp, deck: &str) -> Vec<(f32, bool)> {
    let grid = app.picture(&format!("Waveform {deck}")).grid;
    grid.into_iter()
        .map(|(along, colour)| {
            assert!([BAR_COLOUR, BEAT_COLOUR].contains(&colour));
            (along, colour == BAR_COLOUR)
        })
        .collect()
}

/// Puts a paused deck at a point of its track, from 0 to 1.
fn place(app: &mut TestApp, deck: &str, along: f32) {
    app.press(&format!("Position {deck}"), along);
    app.release(&format!("Position {deck}"), along);
    app.listen_for(0.05);
    app.update();
}

/// BPM-1
#[test]
fn bpm_and_beats_are_found() {
    let mut app = TestApp::start(&[MONITOR]);
    for (rate, bpm, start) in [
        (44_100, 70.0, 0.2),
        (48_000, 93.4, 0.31),
        (44_100, 128.0, 0.05),
        (22_050, 180.0, 0.12),
    ] {
        app.load_with_beats("A", &song_file(rate, bpm, start));
        assert!(app.shows(&format!("{bpm:.1} BPM")), "not {bpm}");
        // At the closest zoom the window is two seconds across.
        app.click("Zoom in");
        app.click("Zoom in");
        for along in [0.1, 0.9] {
            place(&mut app, "A", along);
            let position = f64::from(along) * 30.0;
            let beat = 60.0 / bpm;
            let first = lines(&app, "A")[0].0;
            let time = position + (f64::from(first) - 0.5) * 2.0;
            let beats = (time - start) / beat;
            let away = (beats - beats.round()) * beat;
            // The position on the small waveform is only as precise as a pixel.
            assert!(away.abs() < 0.01, "{away} s away at {bpm}, {along}");
        }
        app.click("Zoom out");
        app.click("Zoom out");
    }
}

/// BPM-2
#[test]
fn tracks_without_a_beat_have_no_grid() {
    let mut app = TestApp::start(&[MONITOR]);
    app.load("A", &tone_file(300.0));
    // It can be played at once.
    assert!(app.is_enabled("Play A"));
    app.wait_while("Looking for the beat...");
    assert!(app.shows("No regular beat found"));
    assert!(lines(&app, "A").is_empty());
    app.click("Grid A");
    for button in ["Double BPM A", "Decrease BPM A", "Beat 1 here A", "Tap A"] {
        assert!(!app.is_enabled(button), "{button}");
    }

    // A beat can still be given by hand.
    app.click("Play A");
    assert!(app.is_enabled("Tap A"));
    for _ in 0..4 {
        app.tap("Tap A");
        app.play_along(0.5);
    }
    assert!(!lines(&app, "A").is_empty());
    assert!(!app.shows("No regular beat found"));
}

/// BPM-8
#[test]
fn a_track_played_by_hand_has_a_rough_bpm() {
    let folder = new_path("by hand");
    std::fs::create_dir_all(&*folder).unwrap();
    let song = folder.join("song.wav");
    std::fs::copy(&*played_by_hand(128.0), &song).unwrap();
    let mut app = TestApp::start(&[MONITOR]);
    app.add_folder(Some(&folder));
    app.click("Analyse");
    app.wait_while("Analysing ");
    assert!(app.shows("song.wav is at about 128 BPM"));

    app.load("A", &song);
    assert!(app.shows("~128 BPM") && app.shows("Not steady, no grid"));
    assert!(lines(&app, "A").is_empty() && !app.is_enabled("Sync A"));
    app.drag("Tempo A", 1.0);
    assert!(!app.shows("~128 BPM"));
    // Given by hand, it is as good as any other.
    app.click("Grid A");
    app.click("Play A");
    app.click("Matches");
    assert!(!app.shows("Matches needs the BPM"));
    app.click("Matches");
    for _ in 0..4 {
        app.tap("Tap A");
        app.play_along(0.5);
    }
    assert!(!lines(&app, "A").is_empty() && !app.shows("~"));
    app.click("Reset grid A");
    assert!(app.shows("Not steady, no grid"));
}

/// BPM-3
#[test]
fn the_bpm_follows_the_tempo() {
    let mut app = TestApp::start(&[MONITOR]);
    app.load_with_beats("A", &song_file(44_100, 120.0, 0.2));
    assert!(app.shows("120.0 BPM") && app.shows("(120.00)"));
    app.click("Range 16% A");
    for _ in 0..50 {
        app.click("Increase tempo A");
    }
    assert!(app.shows("126.0 BPM") && app.shows("(120.00)"));
    app.click("Range 50% A");
    app.drag("Tempo A", 1.0);
    assert!(app.shows("60.0 BPM"));
}

/// BPM-4
#[test]
fn the_grid_is_drawn_on_the_beats() {
    let mut app = TestApp::start(&[MONITOR]);
    app.load_with_beats("A", &song_file(44_100, 120.0, 0.25));
    app.click("Range 50% A");
    place(&mut app, "A", 0.5);
    for tempo in [0.5, 0.0, 1.0] {
        app.drag("Tempo A", tempo);
        let speed = 1.0 + app.tempo("A") as f32 / 100.0;
        for _ in 0..4 {
            app.click("Zoom in");
        }
        for zoom in [2.0, 4.0, 8.0, 16.0, 32.0] {
            let across = zoom * speed;
            let lines = lines(&app, "A");
            assert!((lines.len() as f32 - across * 2.0).abs() <= 1.0);
            for (along, is_first) in lines {
                let time = 15.0 + (along - 0.5) * across - 0.25;
                let beats = time * 2.0;
                let away = (beats - beats.round()) / 2.0 / across;
                assert!(away.abs() < CLOSE, "{away} at {zoom}, {speed}");
                let is_bar = (beats.round() as i32).rem_euclid(4) == 0;
                assert_eq!(is_first, is_bar, "at {time}");
            }
            if zoom < 32.0 {
                app.click("Zoom out");
            }
        }
    }
}

/// BPM-5
#[test]
fn the_grid_can_be_corrected() {
    let mut app = TestApp::start(&[MONITOR]);
    app.load_with_beats("A", &song_file(44_100, 100.0, 0.25));
    let found = lines(&app, "A");
    app.click("Grid A");
    assert!(!app.is_enabled("Reset grid A"));

    for (button, bpm) in [
        ("Double BPM A", "(200.00)"),
        ("Halve BPM A", "(100.00)"),
        ("Halve BPM A", "(50.00)"),
        ("Double BPM A", "(100.00)"),
        ("Increase BPM A", "(100.01)"),
        ("Increase BPM A", "(100.02)"),
        ("Decrease BPM A", "(100.01)"),
    ] {
        app.click(button);
        assert!(app.shows(bpm), "{button} does not give {bpm}");
    }

    place(&mut app, "A", 0.43);
    app.click("Beat 1 here A");
    let in_the_centre = |app: &TestApp| {
        let lines = lines(app, "A");
        lines
            .into_iter()
            .find(|(along, _)| (along - 0.5).abs() < CLOSE)
    };
    assert_eq!(in_the_centre(&app).map(|line| line.1), Some(true));

    app.click("Reset grid A");
    assert!(app.shows("(100.00)") && !app.is_enabled("Reset grid A"));
    place(&mut app, "A", 0.0);
    assert_eq!(lines(&app, "A"), found);

    // Tapping at another tempo: a press every 0.4 seconds of music.
    app.click("Play A");
    for _ in 0..8 {
        app.tap("Tap A");
        app.play_along(0.4);
    }
    // The clock of the window and that of the sound differ slightly here.
    let is_close = ["(149.", "(150."].iter().any(|bpm| app.shows(bpm));
    assert!(is_close, "not the tempo of the taps");
}

/// BPM-6
#[test]
fn the_grid_is_remembered() {
    let folder = new_path("music");
    let song = song_file(44_100, 128.0, 0.3);
    let silent = tone_file(300.0);
    let mut app = TestApp::start_with_library(&places(&folder));
    app.load_with_beats("A", &song);
    app.load_with_beats("B", &silent);
    let found = lines(&app, "A");
    drop(app);

    // It is there at once, without looking for it again.
    let mut app = TestApp::start_with_library(&places(&folder));
    app.load("A", &song);
    assert!(app.shows("(128.00)") && !app.shows("Looking for the beat..."));
    assert_eq!(lines(&app, "A"), found);
    app.load("B", &silent);
    assert!(app.shows("No regular beat found"));
    app.click("Grid A");
    app.click("Halve BPM A");
    app.click("Increase BPM A");
    drop(app);

    let mut app = TestApp::start_with_library(&places(&folder));
    // The same track on both decks is corrected on both.
    app.load("A", &song);
    app.load("B", &song);
    assert!(app.shows("(64.01)"));
    app.click("Grid A");
    app.click("Grid B");
    app.click("Reset grid B");
    assert!(app.shows("(128.00)") && !app.shows("(64.01)"));
    app.click("Increase BPM A");
    assert!(app.shows("(128.01)") && !app.shows("(128.00)"));
    app.click("Reset grid A");
    drop(app);

    let mut app = TestApp::start_with_library(&places(&folder));
    app.load("A", &song);
    app.click("Grid A");
    assert!(app.shows("(128.00)") && !app.is_enabled("Reset grid A"));
    drop(app);

    // A database that cannot be used is reported, and the rest works.
    let data = places(&folder).data;
    for file in fs::read_dir(&data).unwrap() {
        fs::write(
            file.unwrap().path(),
            b"not a database, and longer than its header",
        )
        .unwrap();
    }
    let mut app = TestApp::start_with_library(&places(&folder));
    assert!(app.shows("Nothing will be saved"));
    app.load_with_beats("A", &song);
    assert!(app.shows("(128.00)"));
}

/// BPM-7
#[test]
fn a_source_can_be_analysed() {
    let folder = new_path("music");
    let music = folder.join("songs");
    fs::create_dir_all(&music).unwrap();
    for (index, bpm) in [90.0, 105.0, 120.0, 135.0].into_iter().enumerate() {
        fs::copy(
            &*song_file(44_100, bpm, 0.2),
            music.join(format!("{index}.wav")),
        )
        .unwrap();
    }
    fs::write(music.join("broken.wav"), b"not music").unwrap();

    let mut app = TestApp::start_with_library(&places(&folder));
    app.add_folder(Some(&music));
    app.load("A", &tone_file(300.0));
    app.drag("Master", 1.0);
    app.drag("Crossfader", 0.0);
    app.click("Play A");
    app.listen_for(0.1);

    // Stopped at once, it goes on from there the next time.
    app.click("Analyse");
    assert!(app.shows("Analysing ") && app.shows(" of 5"));
    app.click("Stop");
    assert!(!app.shows("Analysing "));
    app.click("Analyse");
    while app.shows("Analysing ") {
        // The music goes on.
        assert!(peak(&app.play_along(0.1)) > 0.2);
        if !app.shows("Pause A") {
            app.click("Play A");
            app.listen_for(0.1);
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert!(app.shows("0 dropouts"));

    // The column can be put in order, whichever track was the first to finish.
    app.click("BPM");
    app.click("BPM A-Z");
    let expected = ["3.wav, ", "2.wav, ", "1.wav, ", "0.wav, ", "broken.wav, "];
    assert_eq!(app.listed(), expected);
    // Nothing is left but the file that cannot be read.
    app.click("Analyse");
    assert!(app.shows(" of 1") || !app.shows("Analysing "));
}

/// BPM-7
#[test]
fn analyse_says_how_it_ended() {
    let folder = new_path("analysed");
    std::fs::create_dir_all(&*folder).unwrap();
    std::fs::copy(&*song_file(44_100, 120.0, 0.25), folder.join("one.wav")).unwrap();
    let mut app = TestApp::start(&[MONITOR]);
    app.add_folder(Some(&folder));
    app.click("Analyse");
    app.wait_while("Analysing ");
    assert!(app.shows("Analysis finished"));
    app.click("Analyse");
    assert!(app.shows("Nothing left to analyse") && !app.shows("Analysis finished"));
    // It was about that source.
    app.click("Up next (0)");
    assert!(!app.shows("Nothing left to analyse"));

    // A file that cannot be read is tried again each time.
    std::fs::write(folder.join("broken.wav"), "not a sound").unwrap();
    app.click("Refresh library");
    app.wait_for_library();
    app.click(&format!(
        "Folder {} (2)",
        folder.file_name().unwrap().to_str().unwrap()
    ));
    for _ in 0..2 {
        app.click("Analyse");
        app.wait_while("Analysing ");
        assert!(app.shows("Analysis finished, 1 file could not be read"));
    }
}

/// Deck A only in the headphones, deck B only in the master, so that each can be heard alone.
fn separate_decks(a: &AudioFile, b: &AudioFile) -> TestApp {
    let mut app = TestApp::start_with_console(&[]);
    app.choose_device(CONSOLE);
    app.drag("Master", 1.0);
    app.drag("Crossfader", 1.0);
    app.click("Cue A");
    app.load_with_beats("A", a);
    app.load_with_beats("B", b);
    app
}

/// When each kick begins, in seconds.
fn kicks(sound: &[f32]) -> Vec<f64> {
    let loud = peak(sound) * 0.3;
    let mut last = -1.0;
    let mut kicks = Vec::new();
    for (index, sample) in sound.iter().enumerate() {
        let time = index as f64 / f64::from(SAMPLE_RATE);
        if sample.abs() > loud {
            if time - last > 0.12 {
                kicks.push(time);
            }
            last = time;
        }
    }
    kicks
}

/// The largest distance between the kicks of deck A and the closest ones of deck B, or the
/// opposite if deck A has more of them.
fn worst_distance(sound: &[Vec<f32>]) -> f64 {
    let (a, b) = (kicks(&sound[2]), kicks(&sound[0]));
    let (few, many) = if a.len() < b.len() { (a, b) } else { (b, a) };
    assert!(few.len() >= 3, "{few:?}");
    // Those at the ends may have been cut.
    few[1..few.len() - 1]
        .iter()
        .map(|kick| {
            let distances = many.iter().map(|other| (kick - other).abs());
            distances.fold(f64::MAX, f64::min)
        })
        .fold(0.0, f64::max)
}

/// SYN-1
#[test]
fn sync_matches_tempo_and_beats() {
    for (a, b, tempo) in [
        (124.0, 128.0, 128.0 / 124.0),
        (87.0, 174.0, 1.0),
        (170.0, 88.0, 176.0 / 170.0),
        (100.0, 140.0, 1.4),
    ] {
        let (first, second) = (song_file(44_100, a, 0.1), song_file(48_000, b, 0.27));
        for from_console in [false, true] {
            let mut app = separate_decks(&first, &second);
            let sync = |app: &mut TestApp| {
                if from_console {
                    app.console(&[[0x90, 0x02, 0x7F], [0x80, 0x02, 0x00]]);
                } else {
                    app.click("Sync A");
                }
            };
            place(&mut app, "A", 0.2);
            place(&mut app, "B", 0.1);
            // Paused, only the tempo changes.
            let before = lines(&app, "B");
            let position = app.knob("Position A");
            sync(&mut app);
            app.listen_for(0.1);
            app.update();
            let percent = (tempo - 1.0) * 100.0;
            assert!(
                (app.tempo("A") - percent).abs() < 0.01,
                "{}",
                app.tempo("A")
            );
            assert_eq!(app.tempo("B"), 0.0);
            assert_eq!(lines(&app, "B"), before);
            assert!((app.knob("Position A") - position).abs() < 1e-6);

            app.click("Play A");
            app.click("Play B");
            app.play_along(0.33);
            sync(&mut app);
            app.listen_for(0.1);
            let away = worst_distance(&app.listen_for(5.0));
            assert!(away < 0.012, "{away} s away, from {a} to {b}");
            // The window shows it too: the lines of one are on those of the other.
            app.play_along(1.0);
            let (a, b) = (lines(&app, "A"), lines(&app, "B"));
            let (few, many) = if a.len() < b.len() { (a, b) } else { (b, a) };
            for (line, _) in few.iter().filter(|line| (0.1..0.9).contains(&line.0)) {
                let mut distances = many.iter().map(|other| (line - other.0).abs());
                assert!(distances.any(|away| away < CLOSE), "{line} is alone");
            }
            // Both stay free.
            app.click("Increase tempo B");
            assert!((app.tempo("A") - percent).abs() < 0.01);
            assert!((app.tempo("B") - 0.1).abs() < 1e-9);
            sync(&mut app);
            let expected = (tempo * 1.001 - 1.0) * 100.0;
            assert!((app.tempo("A") - expected).abs() < 0.01);
        }
    }
    // The range grows as much as needed: 40% is above.
    let app = {
        let mut app = separate_decks(
            &song_file(44_100, 100.0, 0.1),
            &song_file(44_100, 112.0, 0.1),
        );
        app.click("Sync A");
        app
    };
    assert!((app.tempo("A") - 12.0).abs() < 0.01);
    assert!(!app.is_enabled("Range 8% A") && app.is_enabled("Range 16% A"));
}

/// A tone that grows louder on every beat, without ever having a corner.
fn pulsing_file(bpm: f64, seconds: f32) -> AudioFile {
    let beat = 60.0 / bpm;
    let wave = |_, time: f64| {
        let since = time.rem_euclid(beat);
        let pulse = (since / 0.01).min(1.0) * (-(since - 0.01).max(0.0) * 15.0).exp();
        sine(400.0, (0.05 + 0.2 * pulse) as f32, time)
    };
    Sound::new(22_050, 1, seconds, wave).write_wav("pulses.wav")
}

/// SYN-2
#[test]
fn sync_is_clean_and_stays_in_time() {
    let mut app = separate_decks(&pulsing_file(100.0, 20.0), &pulsing_file(104.0, 20.0));
    app.click("Play A");
    app.click("Play B");
    let mut heard = app.listen_for(0.3)[2].clone();
    for _ in 0..4 {
        app.click("Sync A");
        heard.extend(&app.listen_for(0.37)[2]);
        app.click("Increase tempo B");
        heard.extend(&app.listen_for(0.2)[2]);
        app.press("Push A", 0.5);
        heard.extend(&app.listen_for(0.7)[2]);
        app.release("Push A", 0.5);
    }
    let level = peak(&heard);
    assert!(level > 0.05);
    // As steep as the tone and its pulses can be.
    assert_no_clicks(&heard, 400.0 * 1.15, level);

    // Two minutes, with a tempo that no whole number of steps of the fader can give.
    let (a, b) = (long_song_file(123.0), long_song_file(127.0));
    let mut app = separate_decks(&a, &b);
    app.click("Play A");
    app.click("Play B");
    app.play_along(0.4);
    app.click("Sync A");
    app.listen_for(0.1);
    assert!(worst_distance(&app.listen_for(4.0)) < 0.005);
    app.listen_for(110.0);
    let away = worst_distance(&app.listen_for(5.0));
    assert!(away < 0.005, "{away} s away after two minutes");
}

/// Two minutes and a half with a kick on every beat.
fn long_song_file(bpm: f64) -> AudioFile {
    let beat = 60.0 / bpm;
    let wave = |_, time: f64| {
        let since = time.rem_euclid(beat);
        sine(100.0, 0.6, since) * (-since * 25.0).exp() as f32
    };
    Sound::new(22_050, 1, 150.0, wave).write_wav("long.wav")
}

/// SYN-3
#[test]
fn the_fader_takes_over_after_sync() {
    let fader = |position: f64| -> [[u8; 3]; 2] {
        let value = ((position + 1.0) * 8_191.5) as u16;
        [
            [0xB0, 0x09, (value >> 7) as u8],
            [0xB0, 0x29, (value & 0x7F) as u8],
        ]
    };
    let song = song_file(44_100, 120.0, 0.1);
    let faster = song_file(44_100, 126.0, 0.1);
    let mut app = separate_decks(&song, &faster);
    app.console(&fader(-0.5));
    assert!((app.tempo("A") + 4.0).abs() < 0.01);
    app.click("Sync A");
    assert!((app.tempo("A") - 5.0).abs() < 0.01);
    for position in [-0.45, 0.0, 0.4, 0.6] {
        app.console(&fader(position));
        assert!((app.tempo("A") - 5.0).abs() < 0.01, "moved by {position}");
    }
    // It reaches the tempo: 5% is at 0.625 of 8%.
    app.console(&fader(0.63));
    assert!((app.tempo("A") - 5.04).abs() < 0.01, "{}", app.tempo("A"));
    app.console(&fader(0.0));
    assert_eq!(app.tempo("A"), 0.0);

    // Without SYNC it always wins.
    app.drag("Tempo A", 0.0);
    app.console(&fader(0.25));
    assert!((app.tempo("A") - 2.0).abs() < 0.01);
}

/// SYN-4
#[test]
fn sync_needs_two_grids() {
    let mut app = separate_decks(&song_file(44_100, 120.0, 0.1), &tone_file(300.0));
    let is_disabled = |app: &mut TestApp| {
        assert!(!app.is_enabled("Sync A") && !app.is_enabled("Sync B"));
        app.console(&[[0x90, 0x02, 0x7F]]);
        assert_eq!(app.tempo("A"), 0.0);
    };
    is_disabled(&mut app);
    app.load_with_beats("B", &song_file(44_100, 126.0, 0.1));
    assert!(app.is_enabled("Sync A") && app.is_enabled("Sync B"));
    app.load_with_beats("A", &tone_file(300.0));
    is_disabled(&mut app);
}

/// SYN-5
#[test]
fn the_tempo_goes_back_to_the_fader() {
    let (slow, fast) = (song_file(44_100, 100.0, 0.1), song_file(44_100, 130.0, 0.1));
    let synced = |positions: &[[u8; 3]]| {
        let mut app = TestApp::start_with_console(positions);
        app.load_with_beats("A", &fast);
        app.load_with_beats("B", &slow);
        app.click("Sync A");
        // Another press must not make it forget where it was.
        app.console(&[[0x90, 0x02, 0x7F], [0x80, 0x02, 0x00]]);
        assert!((app.tempo("A") + 23.08).abs() < 0.02);
        assert!(!app.is_enabled("Range 8% A"));
        app
    };
    let ways: [fn(&mut TestApp, &Path); 2] = [
        |app, file| app.load("A", file),
        |app, _| app.console(&[[0x90, 0x03, 0x7F], [0x80, 0x03, 0x00]]),
    ];
    for back in ways {
        // Halfway down: 4% with the range of before.
        let mut app = synced(&[[0xB0, 0x09, 96], [0xB0, 0x29, 0]]);
        // Too far from the tempo to take over.
        app.console(&[[0xB0, 0x09, 64], [0xB0, 0x29, 0]]);
        app.console(&[[0xB0, 0x09, 96], [0xB0, 0x29, 0]]);
        assert!((app.tempo("A") + 23.08).abs() < 0.02);
        back(&mut app, &slow);
        assert!((app.tempo("A") - 4.0).abs() < 1e-9, "{}", app.tempo("A"));
        assert!(app.is_enabled("Range 8% A"));
        // And the fader works at once.
        app.console(&[[0xB0, 0x09, 64], [0xB0, 0x29, 0]]);
        assert_eq!(app.tempo("A"), 0.0);

        // If the fader never said where it is, where the tempo was before.
        let mut app = synced(&[]);
        back(&mut app, &slow);
        assert_eq!(app.tempo("A"), 0.0);

        // Without SYNC nothing moves.
        app.click("Increase tempo A");
        back(&mut app, &fast);
        assert!((app.tempo("A") - 0.1).abs() < 1e-9);
    }
}
