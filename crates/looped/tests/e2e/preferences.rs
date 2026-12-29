//! Acceptance criteria in `docs/features/preferences.md`.

use std::path::Path;

use eframe::egui::Key;
use looped::app::MIN_WINDOW_SIZE;
use looped::library::Places;

use crate::files::{AudioFile, Sound, new_path, sine};
use crate::night::{library, library_with_keys, load};
use crate::recording::NAME;
use crate::support::{CONSOLE, MONITOR, TestApp, assert_no_clicks, pass_minutes, tone};

const HZ: [f32; 2] = [440.0, 660.0];
const LEVEL: f32 = 0.2;
const OPEN: &str = "Open preferences";
const CLOSE: &str = "Close preferences";

/// A long tone, low enough for two of them to stay away from the limiter.
fn tone_file(hz: f32) -> AudioFile {
    Sound::new(44_100, 1, 30.0, |_, time| sine(hz, LEVEL, time)).write_wav("tone.wav")
}

/// A tone on each deck, both playing.
fn two_tones(mut app: TestApp) -> TestApp {
    app.drag("Master", 1.0);
    for (deck, hz) in ["A", "B"].into_iter().zip(HZ) {
        app.load(deck, &tone_file(hz));
        app.click(&format!("Play {deck}"));
    }
    app.listen_for(0.1);
    app
}

/// Level of the two tones in the master.
fn levels(app: &mut TestApp) -> [f32; 2] {
    app.listen_for(0.1);
    let heard = app.listen();
    HZ.map(|hz| tone(&heard[0], hz) / LEVEL)
}

fn are_near(levels: [f32; 2], expected: [f32; 2]) -> bool {
    levels
        .iter()
        .zip(expected)
        .all(|(level, expected)| (level - expected).abs() < 0.01)
}

fn click_times(app: &mut TestApp, button: &str, times: usize) {
    for _ in 0..times {
        app.click(button);
    }
}

fn places(folder: &Path) -> Places {
    Places {
        serato: folder.join("serato"),
        data: folder.join("looped"),
    }
}

/// PRE-1
#[test]
fn the_window_does_not_stop_the_music() {
    let mut app = TestApp::start_with_console(&[]);
    app.resize(MIN_WINDOW_SIZE);
    app.load("A", &tone_file(HZ[0]));
    app.drag("Crossfader", 0.0);
    app.drag("Master", 1.0);
    app.click("Play A");
    app.click("Rec");
    app.play_along(0.1);
    assert!(!app.shows("Restore"));

    let mut heard = Vec::new();
    app.click(OPEN);
    heard.extend(app.play_along(0.3));
    assert!(app.is_selected(OPEN) && app.shows("Restore crossfader curve"));
    assert!(app.shows("Recording 0:00"));
    app.press_key(Key::Escape);
    heard.extend(app.play_along(0.3));
    assert!(!app.shows("Restore"));
    // Esc only closes.
    app.press_key(Key::Escape);
    assert!(!app.shows("Restore"));

    app.click(OPEN);
    app.click(CLOSE);
    heard.extend(app.play_along(0.3));
    assert!(!app.shows("Restore"));

    // A click outside closes it, and does nothing else. The console still works.
    app.click(OPEN);
    app.click("Pause A");
    heard.extend(app.play_along(0.3));
    assert!(!app.shows("Restore") && app.is_enabled("Pause A"));
    app.click(OPEN);
    app.console(&[[0xBF, 0x08, 0]]);
    app.console(&[[0x90, 0x00, 0x7F]]);
    assert!(app.shows("Restore") && app.is_enabled("Play A"));
    app.click(CLOSE);
    assert!((tone(&heard, HZ[0]) - LEVEL).abs() < 0.002);
    assert_no_clicks(&heard, HZ[0], LEVEL);
    // In a lower window it scrolls: see `low_windows.rs`.
    app.resize([1160.0, 940.0]);
    app.assert_window_fits(OPEN);
}

/// PRE-2
#[test]
fn the_crossfader_can_be_sharp() {
    let mut app = two_tones(TestApp::start_with_console(&[]));
    let half = std::f32::consts::FRAC_1_SQRT_2;
    assert!(are_near(levels(&mut app), [half, half]));
    app.click(OPEN);
    assert!(app.is_selected("Smooth crossfader"));
    app.click("Sharp crossfader");
    assert!(app.is_selected("Sharp crossfader") && !app.is_selected("Smooth crossfader"));
    app.click(CLOSE);
    for (position, expected) in [
        (0.5, [1.0, 1.0]),
        (0.1, [1.0, 1.0]),
        (0.9, [1.0, 1.0]),
        (0.0, [1.0, 0.0]),
        (1.0, [0.0, 1.0]),
    ] {
        app.drag("Crossfader", position);
        let levels = levels(&mut app);
        assert!(are_near(levels, expected), "{position}: {levels:?}");
    }
    // From the console too, whose sound does not pass through the window.
    app.send_from_console(&[&[0xBF, 0x08, 100]]);
    assert!(are_near(levels(&mut app), [1.0, 1.0]));

    // Alone, and with a leap each time, the worst case.
    app.click("Pause B");
    app.listen_for(0.1);
    app.click(OPEN);
    let mut heard = Vec::new();
    for choice in ["Smooth crossfader", "Sharp crossfader"].repeat(2) {
        app.click(choice);
        heard.extend(&app.listen_for(0.1)[0]);
        for position in [127, 0, 64] {
            app.console(&[[0xBF, 0x08, position]]);
            heard.extend(&app.listen_for(0.1)[0]);
        }
    }
    assert_no_clicks(&heard, HZ[0], LEVEL);
}

/// PRE-3
#[test]
fn the_playing_deck_can_be_protected() {
    const LOAD_A: [u8; 3] = [0x9F, 0x02, 0x7F];
    const REFUSED: &str = "Protected: pause it to load";
    let (serato, files) = library();
    let mut app = TestApp::start_with_library(&serato.places());
    app.click(OPEN);
    app.click("Protection");
    app.click(CLOSE);
    // Nothing is heard yet.
    app.drag("Crossfader", 0.0);
    load(&mut app, "One", "A");
    assert!(!app.shows(REFUSED));
    app.click("Play A");
    app.listen_for(0.1);

    app.click("Two, Zoe");
    app.click("Load A");
    assert!(app.shows(REFUSED) && !app.is_loading());
    app.console(&[LOAD_A]);
    assert!(app.shows(REFUSED) && !app.is_loading());
    app.start_loading("A", &files[1]);
    assert!(app.shows(REFUSED) && !app.is_loading());
    app.drag_track("Two, Zoe", 0.25, "Pause A");
    assert!(app.shows(REFUSED) && !app.is_loading());
    assert!(app.is_enabled("Pause A"));

    // The other one can be prepared, also while only the headphones have it.
    load(&mut app, "Two", "B");
    app.click("Play B");
    load(&mut app, "Three", "B");
    // Paused, or once the protection is off, it is as before.
    app.click("Pause A");
    app.console(&[LOAD_A]);
    app.wait_for_loading();
    assert!(!app.shows(REFUSED));
    app.click("Play A");
    app.listen_for(0.1);
    app.click("Load A");
    assert!(app.shows(REFUSED));
    app.click(OPEN);
    app.click("Restore protect the playing deck");
    app.click(CLOSE);
    app.click("Load A");
    app.wait_for_loading();
    assert!(!app.shows(REFUSED) && app.is_enabled("Pause A"));
}

/// PRE-4
#[test]
fn recordings_go_where_chosen() {
    fn record(app: &mut TestApp) {
        app.click("Rec");
        app.listen_for(0.2);
        app.update();
    }
    fn stop(app: &mut TestApp) {
        app.click("Rec");
        app.listen_for(0.01);
        app.wait_while("Saving the recording");
    }
    let folder = new_path("mine");
    std::fs::create_dir_all(&*folder).unwrap();
    let file = format!("{NAME}.wav");
    let mut app = TestApp::start(&[MONITOR]);
    // The one being made stays where it is.
    record(&mut app);
    app.click(OPEN);
    app.choose_folder("Choose folder", None);
    assert!(!app.is_enabled("Restore folder of the recordings"));
    app.choose_folder("Choose folder", Some(&folder));
    assert!(app.is_enabled("Restore folder of the recordings"));
    assert!(app.shows(&folder.display().to_string()));
    app.click(CLOSE);
    stop(&mut app);
    assert!(app.disk.folder.join(&file).exists() && !folder.join(&file).exists());

    record(&mut app);
    stop(&mut app);
    assert!(app.shows(&format!("Saved {file}")));
    assert!(folder.join(&file).exists());
    assert_eq!(std::fs::read_dir(&app.disk.folder).unwrap().count(), 1);
    app.click("Show recordings");
    assert_eq!(app.shown_folders(), [folder.to_path_buf()]);

    // Taken away, as a disk that was unplugged.
    std::fs::remove_dir_all(&*folder).unwrap();
    app.click("Rec");
    // As long as the sound goes on, as it always does.
    for _ in 0..1_000 {
        app.listen_for(0.01);
        app.update();
        if app.shows("Cannot record: the folder") {
            break;
        }
    }
    assert!(app.shows("is not there"));
    app.click("Show recordings");
    assert!(app.shows("Cannot show the recordings"));
    assert_eq!(app.shown_folders().len(), 1);
    assert!(!folder.exists());
    assert_eq!(std::fs::read_dir(&app.disk.folder).unwrap().count(), 1);

    // Back to the usual one, also by choosing it.
    app.click(OPEN);
    app.click("Restore folder of the recordings");
    let usual = app.disk.folder.clone();
    app.choose_folder("Choose folder", Some(&usual));
    assert!(!app.is_enabled("Restore folder of the recordings"));
    app.click(CLOSE);
    app.listen_for(0.1);
    app.update();
    record(&mut app);
    stop(&mut app);
    assert_eq!(std::fs::read_dir(&usual).unwrap().count(), 2);
}

/// PRE-5
#[test]
fn the_night_follows_the_preferences() {
    let (serato, _files) = library();
    let mut app = TestApp::start_with_library(&serato.places());
    let change = |app: &mut TestApp, button: &str, times: usize| {
        app.click(OPEN);
        click_times(app, button, times);
        app.click(CLOSE);
        app.update();
    };
    let start = |app: &mut TestApp, title: &str| {
        load(app, title, "A");
        app.click("Play A");
    };
    change(&mut app, "Less: counts as played after", 2);
    start(&mut app, "One");
    app.sleep(9.0);
    assert!(!app.shows("One was played"));
    app.sleep(2.0);
    assert!(app.shows("One was played"));
    app.click("Pause A");
    change(&mut app, "More: counts as played after", 11);
    assert!(app.shows("One was played"));
    start(&mut app, "Two");
    app.sleep(110.0);
    assert!(!app.shows("Two was played"));
    app.sleep(11.0);
    assert!(app.shows("Two was played"));
    app.click("Pause A");
    // What was heard already is enough for the new value.
    start(&mut app, "Three");
    app.sleep(50.0);
    assert!(!app.shows("Three was played"));
    change(&mut app, "Less: counts as played after", 8);
    assert!(app.shows("Three was played"));
    app.click("Pause A");

    pass_minutes(3 * 60);
    app.wait_seconds(3);
    assert!(app.shows("One was played"));
    change(&mut app, "Less: a night ends after", 4);
    assert!(!app.shows("One was played") && app.shows("History (0)"));
    start(&mut app, "Four");
    app.sleep(41.0);
    app.click("Pause A");
    change(&mut app, "More: a night ends after", 10);
    pass_minutes(11 * 60 + 50);
    app.wait_seconds(3);
    assert!(app.shows("Four was played"));
    pass_minutes(20);
    app.wait_seconds(3);
    assert!(!app.shows("Four was played"));

    let (serato, playing) = library_with_keys();
    let mut app = TestApp::start_with_library(&serato.places());
    app.load_with_beats("A", &playing);
    app.click("Play A");
    app.click("Matches");
    let has = |app: &TestApp, title: &str| app.listed().iter().any(|row| row.contains(title));
    assert!(has(&app, "Fast enough") && !has(&app, "Too fast"));
    change(&mut app, "Less: matches accepts a bpm within", 4);
    assert!(has(&app, "Same") && !has(&app, "Fast enough"));
    change(&mut app, "More: matches accepts a bpm within", 8);
    assert!(has(&app, "Fast enough") && has(&app, "Too fast"));
}

/// PRE-6
#[test]
fn preferences_are_remembered() {
    const RESTORE: [&str; 6] = [
        "Restore crossfader curve",
        "Restore protect the playing deck",
        "Restore folder of the recordings",
        "Restore counts as played after",
        "Restore a night ends after",
        "Restore matches accepts a bpm within",
    ];
    let data = new_path("data");
    let folder = new_path("mine");
    std::fs::create_dir_all(&*folder).unwrap();
    let mine = folder.display().to_string();
    let places = places(&data);
    let mut app = TestApp::open(&[CONSOLE], &places, None);
    app.click(OPEN);
    let usual = ["30 seconds", "6 hours", "6%"];
    assert!(usual.iter().all(|text| app.written(text) == 1));
    assert!(RESTORE.iter().all(|button| !app.is_enabled(button)));
    app.click("Sharp crossfader");
    app.click("Protection");
    app.choose_folder("Choose folder", Some(&folder));
    // As far as they go.
    for (button, times) in [
        ("More: counts as played after", 9),
        ("Less: a night ends after", 4),
        ("More: matches accepts a bpm within", 4),
    ] {
        click_times(&mut app, button, times);
        assert!(!app.is_enabled(button));
    }
    drop(app);

    let mut app = TestApp::open(&[CONSOLE], &places, None);
    // The tones are to be heard as they are.
    app.click("Auto gain");
    let mut app = two_tones(app);
    assert!(!app.shows("Restore"));
    app.click(OPEN);
    assert!(app.is_selected("Sharp crossfader") && app.is_selected("Protection"));
    for text in ["120 seconds", "2 hours", "10%", &mine] {
        assert_eq!(app.written(text), 1, "{text}");
    }
    // The engine knows too, from the start.
    assert!(are_near(levels(&mut app), [1.0, 1.0]));
    for button in RESTORE {
        assert!(app.is_enabled(button), "{button}");
        app.click(button);
        assert!(!app.is_enabled(button), "{button}");
    }
    assert!(app.is_selected("Smooth crossfader") && !app.is_selected("Protection"));
    assert!(usual.iter().all(|text| app.written(text) == 1));
    assert!(!app.shows(&mine));
    drop(app);

    let mut app = TestApp::open(&[CONSOLE], &places, None);
    app.click(OPEN);
    assert!(RESTORE.iter().all(|button| !app.is_enabled(button)));
}

/// PRE-7
#[test]
fn version_and_licences_are_shown() {
    let mut app = TestApp::start(&[CONSOLE]);
    app.click(OPEN);
    for text in [
        concat!("looped ", env!("CARGO_PKG_VERSION")),
        "GPL-3.0-or-later",
        "SIL Open Font License",
        "Sandermotions",
        "CC0",
    ] {
        assert!(app.shows(text), "{text}");
    }
    assert!(!app.shows("symphonia"));
    app.click("Libraries");
    for text in [
        "MPL-2.0: symphonia",
        "Apache-2.0 OR MIT: ",
        "egui",
        "SQLite",
    ] {
        assert!(app.shows(text), "{text}");
    }
    app.click("Libraries");
    assert!(!app.shows("symphonia"));
}
