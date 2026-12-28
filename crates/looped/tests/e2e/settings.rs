//! Acceptance criteria in `docs/features/settings.md`.

use std::fs;

use looped::library::Places;
use rusqlite::Connection;

use crate::console::light;
use crate::files::{AudioFile, TONE_A, TONE_B, fixture, new_path, song_file, tone_file};
use crate::recording::{NAME, read, whole};
use crate::support::{CONSOLE, MONITOR, TestApp, peak};

const HEADSET: &str = "Headset";
const ALL: [&str; 3] = [MONITOR, HEADSET, CONSOLE];
/// Asks the console where its controls are.
const WHERE_ARE_YOU: [u8; 7] = [0xF0, 0x00, 0x20, 0x7F, 0x03, 0x01, 0xF7];

fn places(folder: &AudioFile) -> Places {
    Places {
        serato: folder.join("serato"),
        data: folder.join("looped"),
    }
}

/// How far a track is, from 0 to 1.
fn position(app: &TestApp, deck: &str) -> f32 {
    let picture = app.picture(&format!("Position {deck}"));
    picture.position.expect("no track")
}

fn is_near(value: f64, expected: f64) -> bool {
    (value - expected).abs() < 0.01
}

/// Two tracks in time at different tempos, one of them with its pitch kept, and a paused one.
fn playing_together(files: &[AudioFile; 2]) -> TestApp {
    let mut app = TestApp::start_with_console(&[]);
    app.load_with_beats("A", &files[0]);
    app.load_with_beats("B", &files[1]);
    app.click("Choose deck C");
    app.load("C", &files[0]);
    app.click("Choose deck A");
    app.click("Play A");
    app.listen_for(1.0);
    app.click("Play B");
    app.click("Sync B");
    app.listen_for(2.0);
    app
}

fn songs() -> [AudioFile; 2] {
    [song_file(44_100, 120.0, 0.0), song_file(44_100, 124.0, 0.3)]
}

/// SET-1
#[test]
fn the_window_is_found_as_it_was_left() {
    let data = new_path("data");
    let places = places(&data);
    let mut app = TestApp::open(&ALL, &places, None);
    app.add_folder(Some(fixture("tone.mp3").parent().unwrap()));
    app.add_folder(Some(&places.data));
    let source = app.source();
    app.click("Title");
    app.click("Title A-Z");
    app.drag("Master", 0.8);
    app.turn("Cue/Mix", 60.0);
    app.turn("Headphones", -40.0);
    app.turn("Wet/Dry", 50.0);
    app.click("Flanger");
    app.click("Longer effects");
    app.click("Sampler");
    app.turn("Sampler volume", -80.0);
    app.click("Zoom in");
    app.click("Zoom in");
    app.click("Quantise");
    app.click("Remaining A -0:00");
    app.click("Key lock A");
    app.click("Range 16% A");
    app.click("Beat Jump B");
    app.click("Choose deck D");
    app.click("Range 50% D");
    let knobs = [
        "Master",
        "Cue/Mix",
        "Headphones",
        "Wet/Dry",
        "Sampler volume",
    ];
    let before = knobs.map(|name| app.knob(name));
    app.choose_device(HEADSET);
    drop(app);

    let mut app = TestApp::open(&ALL, &places, None);
    app.wait_for_library();
    assert_eq!(app.playing_on().as_deref(), Some(HEADSET));
    assert!(!app.shows("Warning"));
    assert_eq!(app.source(), source);
    for (name, before) in knobs.into_iter().zip(before) {
        assert!(is_near(app.knob(name), before), "{name}");
    }
    assert!(app.is_selected("Flanger") && !app.is_selected("Echo"));
    assert!(app.shows("2 beats"));
    assert!(!app.is_enabled("Zoom in"));
    assert!(!app.is_selected("Quantise"));
    assert!(app.is_selected("Remaining A -0:00"));
    assert!(app.is_selected("Key lock A") && app.is_selected("Range 16% A"));
    assert!(app.is_selected("Choose deck D") && app.is_selected("Range 50% D"));
    assert!(!app.is_selected("Key lock D"));
    app.click("Choose deck B");
    assert!(app.is_selected("Beat Jump B") && app.is_selected("Range 8% B"));

    // The order of the library.
    app.add_folder(Some(fixture("tone.mp3").parent().unwrap()));
    let listed = app.listed();
    assert!(listed.len() > 1);
    let titles: Vec<_> = listed.iter().map(|row| row.to_lowercase()).collect();
    assert!(titles.is_sorted_by(|a, b| a >= b), "{titles:?}");
}

/// SET-2
#[test]
fn nothing_surprising_is_remembered() {
    let data = new_path("data");
    let song = song_file(44_100, 120.0, 0.0);
    let mut app = TestApp::open(&[CONSOLE], &places(&data), None);
    let knobs = [
        "Volume A",
        "Gain A",
        "High A",
        "Mid A",
        "Low A",
        "Filter A",
        "Crossfader",
        "Tempo A",
    ];
    let usual = knobs.map(|name| app.knob(name));
    app.load_with_beats("A", &song);
    for name in ["Volume A", "Crossfader", "Tempo A"] {
        app.drag(name, 0.3);
    }
    for name in &knobs[1..6] {
        app.turn(name, -40.0);
    }
    app.click("Cue A");
    app.click("Effects A");
    app.click("Loop A");
    assert!(app.is_selected("Effects A") && app.is_selected("Loop A"));
    let changed = knobs.map(|name| app.knob(name));
    assert!(changed.iter().zip(usual).all(|(now, usual)| *now != usual));
    drop(app);

    let mut app = TestApp::open(&[CONSOLE], &places(&data), None);
    app.wait_for_loading();
    assert_eq!(knobs.map(|name| app.knob(name)), usual);
    for name in ["Cue A", "Effects A", "Loop A"] {
        assert!(!app.is_selected(name), "{name}");
    }
    assert!(app.shows("Play A"));
}

/// SET-3
#[test]
fn tracks_are_found_where_they_were() {
    let data = new_path("data");
    let (first, second) = (tone_file(TONE_A), tone_file(TONE_B));
    let mut app = TestApp::open(&[CONSOLE], &places(&data), None);
    app.load("A", &first);
    app.click("Choose deck D");
    app.load("D", &second);
    app.click("Play A");
    app.listen_for(4.0);
    app.click("Pause A");
    // Paused, Cue chooses the point.
    app.click("Cue point A");
    let cue_point = app.picture("Position A").cue_point.unwrap();
    assert!((0.15..0.25).contains(&cue_point));
    app.click("Play A");
    app.click("Play D");
    app.play_along(5.0);

    // As if the computer had been turned off now: only what is on the disk is left.
    let after = new_path("data");
    fs::create_dir_all(after.join("looped")).unwrap();
    for file in ["looped.sqlite", "looped.sqlite-wal"] {
        let from = data.join("looped").join(file);
        fs::copy(from, after.join("looped").join(file)).unwrap();
    }
    let before = ["A", "D"].map(|deck| position(&app, deck));
    app.play_along(1.0);
    let at_the_end = ["A", "D"].map(|deck| position(&app, deck));
    drop(app);

    let check = |data: &AudioFile, expected: [f32; 2], seconds: f32| {
        let mut app = TestApp::open(&[CONSOLE], &places(data), None);
        app.wait_for_loading();
        assert!(app.shows("Play A") && app.shows("Play D"));
        assert_eq!(peak(&app.listen()[0]), 0.0);
        app.update();
        for (deck, expected) in ["A", "D"].into_iter().zip(expected) {
            let late = (expected - position(&app, deck)) * 20.0;
            assert!((-0.05..seconds).contains(&late), "{late} s on {deck}");
        }
        let found = app.picture("Position A").cue_point.unwrap();
        assert!((found - cue_point).abs() < 0.001);
        // The engine is there too.
        app.click("Play A");
        app.listen_for(1.0);
        app.update();
        let gone = (position(&app, "A") - expected[0]) * 20.0;
        assert!((0.9 - seconds..1.6).contains(&gone), "{gone} s");
        app.click("Cue point A");
        app.listen_for(0.1);
        app.update();
        assert!((position(&app, "A") - cue_point).abs() < 0.001);
    };
    check(&after, before, 5.0);
    check(&data, at_the_end, 0.05);
}

/// SET-3
#[test]
fn closing_while_tracks_come_back_does_not_lose_them() {
    let data = new_path("data");
    let track = tone_file(TONE_A);
    let mut app = TestApp::open(&[CONSOLE], &places(&data), None);
    app.load("A", &track);
    drop(app);
    for _ in 0..3 {
        drop(TestApp::open(&[CONSOLE], &places(&data), None));
    }
    let mut app = TestApp::open(&[CONSOLE], &places(&data), None);
    app.wait_for_loading();
    assert!(app.is_enabled("Play A"));
}

/// SET-4
#[test]
fn what_is_missing_is_reported() {
    let data = new_path("data");
    let (first, second) = (tone_file(TONE_A), tone_file(TONE_B));
    let mut app = TestApp::open(&[CONSOLE], &places(&data), None);
    app.load("A", &first);
    app.load("B", &second);
    app.drag("Master", 0.9);
    drop(app);
    fs::remove_file(&*first).unwrap();

    let mut app = TestApp::open(&[CONSOLE], &places(&data), None);
    app.wait_for_loading();
    assert!(app.shows("Cannot load"));
    assert!(!app.is_enabled("Play A") && app.is_enabled("Play B"));
    drop(app);

    let database = Connection::open(data.join("looped").join("looped.sqlite")).unwrap();
    let change = "UPDATE settings SET value = 'nonsense'";
    assert_eq!(database.execute(change, []).unwrap(), 1);
    drop(database);
    let mut app = TestApp::open(&[CONSOLE], &places(&data), None);
    assert!(app.shows("The settings cannot be read"));
    assert_eq!(app.knob("Master"), 0.5);
    app.load("A", &second);
    app.click("Play A");
    assert!(peak(&app.listen()[0]) > 0.05);
    drop(app);
    // From now on they can be read again.
    let mut app = TestApp::open(&[CONSOLE], &places(&data), None);
    app.wait_for_loading();
    assert!(!app.shows("cannot be read") && app.is_enabled("Play A"));
}

/// SET-5
#[test]
fn the_console_wins_over_the_settings() {
    let data = new_path("data");
    let mut app = TestApp::open(&[CONSOLE], &places(&data), None);
    app.drag("Master", 0.2);
    app.turn("Headphones", -60.0);
    app.click("Range 16% A");
    app.click("Choose deck C");
    drop(app);

    // Master up, tempo of the left side at the bottom.
    let positions = [[0xBE, 0x23, 127], [0xB0, 0x09, 127], [0xB0, 0x29, 127]];
    let mut app = TestApp::open(&[CONSOLE], &places(&data), Some(&positions));
    assert!(app.shows("Console controls: connected."));
    assert_eq!(app.knob("Master"), 1.0);
    // It did not say anything about this one.
    assert!(app.knob("Headphones") < 0.4);
    // The left side is still for the deck chosen in the window.
    assert!(app.is_selected("Choose deck C"));
    app.click("Choose deck A");
    assert!(app.is_selected("Range 16% A"));
}

/// SET-6
#[test]
fn the_chosen_card_is_taken_when_it_appears() {
    let data = new_path("data");
    let mut app = TestApp::open(&ALL, &places(&data), None);
    app.choose_device(HEADSET);
    drop(app);

    // Without it the console, and nothing plays.
    let without = [MONITOR, CONSOLE];
    let mut app = TestApp::open(&without, &places(&data), None);
    assert_eq!(app.playing_on().as_deref(), Some(CONSOLE));
    assert!(app.shows("Headset not found"));
    app.set_devices(&ALL);
    app.wait_seconds(2);
    assert_eq!(app.playing_on().as_deref(), Some(HEADSET));
    assert!(!app.shows("Headset not found"));
    drop(app);

    // Something is playing.
    let mut app = TestApp::open(&without, &places(&data), None);
    app.load("A", &tone_file(TONE_A));
    app.click("Play A");
    app.set_devices(&ALL);
    app.wait_seconds(3);
    assert_eq!(app.playing_on().as_deref(), Some(CONSOLE));
    assert!(app.shows("Pause A") && app.shows("Headset is connected. Press Refresh"));
    app.click("Refresh");
    assert_eq!(app.playing_on().as_deref(), Some(HEADSET));
    assert!(!app.shows("is connected. Press Refresh"));

    // The same for the console that is turned on later, without having chosen anything.
    let mut app = TestApp::start(&[MONITOR]);
    app.load("A", &tone_file(TONE_A));
    app.click("Play A");
    app.set_devices(&without);
    app.set_console(true);
    app.wait_seconds(2);
    assert_eq!(app.playing_on().as_deref(), Some(MONITOR));
    assert!(app.shows("Console controls: connected."));
    app.click("Pause A");
    app.wait_seconds(2);
    assert_eq!(app.playing_on().as_deref(), Some(CONSOLE));

    // One that does not open does not take the place of one that works.
    let mut app = TestApp::start(&[MONITOR]);
    app.set_devices(&without);
    app.set_broken(true);
    app.wait_seconds(5);
    assert!(app.shows("device busy"));
    app.set_broken(false);
    app.click("Refresh");
    assert_eq!(app.playing_on().as_deref(), Some(CONSOLE));

    // Nor is there any need of Refresh if there was no sound card at all.
    let mut app = TestApp::start(&[]);
    app.set_devices(&[MONITOR]);
    app.wait_seconds(2);
    assert_eq!(app.playing_on().as_deref(), Some(MONITOR));
}

/// SET-7
#[test]
fn music_goes_on_after_a_loose_cable() {
    let files = songs();
    let mut undisturbed = playing_together(&files);
    let expected = undisturbed.listen_for(3.0);

    let mut app = playing_together(&files);
    app.unplug();
    assert!(app.shows("Audio stopped: device not available"));
    assert!(app.shows("Waiting for") && app.shows("within 30 seconds"));
    let stopped = ["A", "B"].map(|deck| position(&app, deck));
    app.wait_seconds(20);
    assert_eq!(["A", "B"].map(|deck| position(&app, deck)), stopped);
    app.set_devices(&[MONITOR, CONSOLE]);
    app.wait_seconds(2);
    assert_eq!(app.playing_on().as_deref(), Some(CONSOLE));
    assert!(!app.shows("Waiting for"));
    assert!(app.shows("Pause A") && app.shows("Pause B"));

    // Once the sound has faded in, it is the same as if nothing had happened, by less than
    // half a sample: the two tracks are still in time.
    let heard = app.listen_for(3.0);
    let half = 22_050;
    let error = |heard: &[f32], expected: &[f32]| {
        let pairs = heard.iter().zip(expected);
        pairs.fold(0.0_f32, |worst, (a, b)| worst.max((a - b).abs()))
    };
    for (heard, expected) in heard.iter().zip(&expected).take(2) {
        let slipped = error(&heard[half..], &expected[half + 1..]);
        let error = error(&heard[half..], &expected[half..]);
        assert!(
            error < slipped / 2.0,
            "{error}, but {slipped} a sample later"
        );
    }
    assert!(peak(&heard[0][half..]) > 0.05);
    app.click("Choose deck C");
    assert!(app.shows("Play C"));
}

/// SET-8
#[test]
fn after_a_while_decks_stay_paused() {
    let files = songs();
    let mut app = playing_together(&files);
    app.unplug();
    app.wait_seconds(31);
    assert!(app.shows("Waiting for") && !app.shows("within 30 seconds"));
    let stopped = position(&app, "A");
    app.set_devices(&[MONITOR, CONSOLE]);
    app.wait_seconds(2);
    assert_eq!(app.playing_on().as_deref(), Some(CONSOLE));
    assert!(app.shows("Play A") && app.shows("Play B"));
    assert_eq!(peak(&app.listen()[0]), 0.0);
    app.update();
    assert!((position(&app, "A") - stopped).abs() < 0.001);
    app.click("Play A");
    assert!(peak(&app.listen()[0]) > 0.05);

    // Nor when the computer wakes up, even if the sound card is back at once.
    let mut app = playing_together(&files);
    app.sleep(3_600.0);
    app.unplug();
    app.set_devices(&[MONITOR, CONSOLE]);
    app.wait_seconds(2);
    assert_eq!(app.playing_on().as_deref(), Some(CONSOLE));
    assert!(app.shows("Play A") && app.shows("Play B"));

    // Nor does a track that was loaded meanwhile start by itself.
    let mut app = playing_together(&files);
    app.unplug();
    app.load("A", &tone_file(TONE_A));
    app.set_devices(&[MONITOR, CONSOLE]);
    app.wait_seconds(2);
    assert!(app.shows("Play A") && app.shows("Pause B"));
}

/// SET-9
#[test]
fn it_waits_for_the_same_card() {
    let mut app = TestApp::start(&[MONITOR, CONSOLE]);
    app.load("A", &tone_file(TONE_A));
    app.click("Play A");
    app.unplug();
    app.wait_seconds(5);
    assert_eq!(app.playing_on(), None);
    assert!(app.shows("Waiting for"));
    app.choose_device(MONITOR);
    assert_eq!(app.playing_on().as_deref(), Some(MONITOR));
    assert!(!app.shows("Waiting for") && app.shows("Play A"));
    app.click("Play A");
    // The other one is no longer wanted.
    app.set_devices(&[MONITOR, CONSOLE]);
    app.wait_seconds(3);
    app.click("Pause A");
    app.wait_seconds(3);
    assert_eq!(app.playing_on().as_deref(), Some(MONITOR));
}

/// SET-10
#[test]
fn the_console_connects_again() {
    const PLAY_LIGHT: (u8, u8) = (0x90, 0x00);
    let mut app = playing_together(&songs());
    // Only its controls.
    app.set_console(false);
    app.play_along(2.0);
    assert!(app.shows("Console controls: disconnected."));
    app.sent_to_console();
    app.set_console(true);
    let heard = app.play_along(2.0);
    assert!(heard.chunks(22_050).all(|part| peak(part) > 0.05));
    assert!(app.shows("Console controls: connected.") && app.shows("Pause A"));
    let sent = app.sent_to_console();
    assert!(sent.contains(&WHERE_ARE_YOU.to_vec()));
    assert_eq!(light(&sent, PLAY_LIGHT.0, PLAY_LIGHT.1), Some(0x7F));
    app.console(&[[0x90, 0x00, 0x7F]]);
    assert!(app.shows("Play A"));

    // The whole cable, so quickly that nobody has noticed that the controls were gone.
    app.unplug();
    app.set_devices(&[MONITOR, CONSOLE]);
    app.sent_to_console();
    app.wait_seconds(2);
    assert!(app.shows("Pause B"));
    let sent = app.sent_to_console();
    assert!(sent.contains(&WHERE_ARE_YOU.to_vec()));
    assert_eq!(light(&sent, 0x91, 0x00), Some(0x7F));
}

/// SET-11
#[test]
fn the_recording_goes_on_in_a_new_file() {
    let mut app = playing_together(&songs());
    app.click("Rec");
    let first = whole(&app.listen_for(1.0));
    app.unplug();
    app.wait_while("Saving the recording");
    assert!(!app.shows("Recording"));
    app.set_devices(&[MONITOR, CONSOLE]);
    app.wait_seconds(2);
    assert!(app.shows("Recording"));
    let second = whole(&app.listen_for(1.0));
    app.click("Rec");
    app.listen_for(0.01);
    app.wait_while("Saving the recording");
    let file = |end: &str| read(&app.disk.folder.join(format!("{NAME}{end}.wav")));
    assert!(file("") == first && file(" (2)") == second);

    // If the decks stay paused there is nothing to record.
    app.click("Rec");
    app.unplug();
    app.wait_seconds(31);
    app.set_devices(&[MONITOR, CONSOLE]);
    app.wait_seconds(2);
    assert_eq!(app.playing_on().as_deref(), Some(CONSOLE));
    assert!(!app.shows("Recording"));
}
