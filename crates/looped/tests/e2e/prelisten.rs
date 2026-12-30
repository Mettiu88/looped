//! Acceptance criteria in `docs/features/prelisten.md`.

use std::path::Path;
use std::time::{Duration, Instant};

use crate::files::{STEPS, save, steps_file, tone_file};
use crate::library::{FakeSerato, Song};
use crate::recording::{NAME, read};
use crate::support::{CONSOLE, MONITOR, TestApp, assert_no_clicks, peak, tone};

/// Wide enough for the panel of the track, and for the button on the rows only.
const WIDE: [f32; 2] = [1_400.0, 1_080.0];
const NARROW: [f32; 2] = [1_160.0, 1_080.0];
const PLACE: &str = "Prelisten position";
/// Of the files of the tests.
const LEVEL: f32 = 0.25;

fn library(files: &[(&str, &Path)]) -> FakeSerato {
    let serato = FakeSerato::new();
    for (title, file) in files {
        let song = Song {
            title,
            ..Default::default()
        };
        serato.add(file, song);
    }
    serato
}

/// With headphones at full, and tracks that sound as they are.
fn start(serato: &FakeSerato) -> TestApp {
    let mut app = TestApp::start_with_library(&serato.places());
    app.resize(WIDE);
    app.turn("Headphones", 200.0);
    app.click("Auto gain");
    app
}

/// Waits until something is heard in the headphones, and goes on for half a second.
fn wait_to_hear(app: &mut TestApp) -> Vec<Vec<f32>> {
    let start = Instant::now();
    while peak(&app.listen_for(0.05)[2]) == 0.0 {
        assert!(
            start.elapsed() < Duration::from_secs(20),
            "nothing is heard"
        );
        std::thread::sleep(Duration::from_millis(1));
        app.update();
    }
    app.listen()
}

fn is_silent(app: &mut TestApp) -> bool {
    // First it has to fade out.
    app.listen_for(0.05);
    app.update();
    peak(&app.listen()[2]) == 0.0
}

/// Clicks on the wave of the panel.
fn jump(app: &mut TestApp, along: f32) {
    app.press(PLACE, along);
    app.release(PLACE, along);
}

/// PRE-1
#[test]
fn a_track_is_heard_only_in_the_headphones() {
    let (first, second) = (tone_file(220.0), tone_file(330.0));
    let serato = library(&[("One", &first), ("Two", &second)]);
    let mut app = start(&serato);
    app.load("A", &second);
    app.click("Play A");
    app.listen();
    let before = app.listen();
    app.click("One, ");
    app.click("Prelisten");
    let heard = wait_to_hear(&mut app);
    for side in 0..2 {
        assert!((tone(&heard[side], 330.0) - tone(&before[side], 330.0)).abs() < 1e-3);
        assert!(tone(&heard[side], 220.0) < 1e-3);
        assert!((tone(&heard[side + 2], 220.0) - LEVEL).abs() < 0.01);
        assert!(tone(&heard[side + 2], 330.0) < 1e-3);
    }
    // Together with the decks that are there.
    app.click("Cue A");
    let heard = app.listen();
    assert!(tone(&heard[2], 220.0) > 0.2 && tone(&heard[2], 330.0) > 0.2);
    assert!(tone(&heard[0], 220.0) < 1e-3);
    app.click("Cue A");
    app.turn("Headphones", -200.0);
    app.listen();
    assert_eq!(peak(&app.listen()[2]), 0.0);
    app.turn("Headphones", 200.0);

    // From the row, in a window without the panel. It chooses the track too.
    app.click("Prelisten");
    assert!(is_silent(&mut app));
    app.resize(NARROW);
    assert!(!app.shows("Prelisten"));
    app.move_mouse_over("Two, ");
    app.click("Prelisten Two");
    assert_eq!(app.selected().as_deref(), Some("Two, "));
    let heard = wait_to_hear(&mut app);
    assert!(tone(&heard[2], 330.0) > 0.2 && tone(&heard[2], 220.0) < 1e-3);
    // Its button stays there without the mouse.
    app.let_go();
    app.assert_everything_fits();
    assert!(app.is_selected("Prelisten Two"));
    assert!(!app.shows("Prelisten One"));
    app.click("Prelisten Two");
    assert!(is_silent(&mut app));
}

/// PRE-1
#[test]
fn auto_gain_works_on_the_prelisten_too() {
    let file = tone_file(1_000.0);
    let serato = library(&[("One", &file)]);
    let mut app = start(&serato);
    app.click("One, ");
    let mut levels = Vec::new();
    for _ in 0..2 {
        app.click("Prelisten");
        levels.push(tone(&wait_to_hear(&mut app)[2], 1_000.0));
        app.click("Prelisten");
        app.click("Auto gain");
        assert!(is_silent(&mut app));
    }
    // As much as on a deck.
    app.click("Auto gain");
    app.load("A", &file);
    app.click("Cue A");
    app.click("Play A");
    app.listen();
    let deck = tone(&app.listen()[2], 1_000.0);
    assert!((levels[0] - LEVEL).abs() < 0.01);
    assert!((levels[1] - deck).abs() < 0.01 && (deck - LEVEL).abs() > 0.02);
}

/// PRE-2
#[test]
fn the_prelisten_jumps() {
    let (steps, long) = (steps_file(), tone_file(220.0));
    let serato = library(&[("Steps", &steps), ("Long", &long)]);
    let mut app = start(&serato);
    app.click("Steps, ");
    app.click("Prelisten");
    wait_to_hear(&mut app);
    let count = STEPS.len() as f32;
    for step in [3, 1, 2] {
        // Just after the beginning of a second.
        jump(&mut app, (step as f32 + 0.2) / count);
        app.listen_for(0.05);
        let heard = app.listen();
        assert!(tone(&heard[2], STEPS[step]) > 0.2, "step {step}");
        app.update();
        let expected = (f64::from(step as f32) + 0.75) / f64::from(count);
        assert!((app.knob(PLACE) - expected).abs() < 0.01, "step {step}");
    }

    // Before it is playing, it begins from there.
    app.click("Long, ");
    assert_eq!(app.knob(PLACE), 0.0);
    jump(&mut app, 0.5);
    wait_to_hear(&mut app);
    app.update();
    assert!((app.knob(PLACE) - 0.5).abs() < 0.04);
    let mut heard = Vec::new();
    for along in [0.123, 0.123, 0.7, 0.31] {
        jump(&mut app, along);
        heard.extend(app.listen_for(0.1).swap_remove(2));
    }
    app.click("Prelisten");
    heard.extend(app.listen_for(0.1).swap_remove(2));
    app.click("Prelisten");
    let start = Instant::now();
    while heard.iter().rev().take(4_410).all(|sample| *sample == 0.0) {
        assert!(
            start.elapsed() < Duration::from_secs(20),
            "nothing is heard"
        );
        app.update();
        heard.extend(app.listen_for(0.05).swap_remove(2));
    }
    // While it jumps, one sound fades out and the other one in.
    assert_no_clicks(&heard, 220.0, LEVEL * 2.0);
}

/// PRE-3
#[test]
fn the_prelisten_stops() {
    let (first, second) = (tone_file(220.0), tone_file(330.0));
    let serato = library(&[("One", &first), ("Two", &second)]);
    serato.add_crate(20, "Party", 5, &[1]);
    let mut app = start(&serato);
    let begin = |app: &mut TestApp| {
        app.click("One, ");
        app.click("Prelisten");
        wait_to_hear(app);
        assert!(app.is_selected("Prelisten"));
    };
    begin(&mut app);
    app.click("Prelisten");
    assert!(is_silent(&mut app) && !app.is_selected("Prelisten"));

    begin(&mut app);
    jump(&mut app, 0.99);
    app.listen();
    app.update();
    assert!(!app.is_selected("Prelisten"));
    assert!(is_silent(&mut app));

    begin(&mut app);
    // A search that leaves it out does not choose another one.
    app.search("Two");
    assert!(!is_silent(&mut app));
    app.search("");
    app.console(&[[0xBF, 0x00, 1]]);
    assert_eq!(app.selected().as_deref(), Some("Two, "));
    assert!(is_silent(&mut app));

    begin(&mut app);
    app.click("Party (1)");
    assert!(is_silent(&mut app));
    app.click("Serato library (2)");

    // Another track on a deck changes nothing.
    begin(&mut app);
    app.load("A", &second);
    assert!(!is_silent(&mut app));
    app.click("Load B");
    app.wait_for_loading();
    assert!(is_silent(&mut app) && !app.is_selected("Prelisten"));
    // One that is already on a deck can still be heard.
    begin(&mut app);
    assert!(!is_silent(&mut app));
}

/// PRE-4
#[test]
fn one_track_at_a_time_is_heard() {
    let files = [220.0, 330.0, 440.0].map(tone_file);
    let titles = ["One", "Two", "Three"];
    let tracks: Vec<_> = titles.into_iter().zip(files.iter().map(|f| &**f)).collect();
    let tracks: Vec<(&str, &Path)> = tracks;
    let serato = library(&tracks);
    let mut app = start(&serato);
    app.move_mouse_over("One, ");
    app.click("Prelisten One");
    wait_to_hear(&mut app);
    app.move_mouse_over("Two, ");
    app.click("Prelisten Two");
    // Without waiting for the second.
    app.move_mouse_over("Three, ");
    app.click("Prelisten Three");
    app.listen_for(0.05);
    let heard = wait_to_hear(&mut app);
    assert!(tone(&heard[2], 440.0) > 0.2);
    assert!(tone(&heard[2], 220.0) < 1e-3 && tone(&heard[2], 330.0) < 1e-3);
    assert!(!app.shows("Prelisten One") && app.is_selected("Prelisten Three"));

    // Given up while it is being read.
    app.click("Prelisten Three");
    app.click("Prelisten");
    app.click("Prelisten");
    for _ in 0..50 {
        std::thread::sleep(Duration::from_millis(5));
        app.update();
    }
    assert!(is_silent(&mut app));
}

/// PRE-5
#[test]
fn the_prelisten_needs_four_outputs() {
    let file = tone_file(220.0);
    let serato = library(&[("One", &file), ("Gone", &serato_gone())]);
    let mut app = TestApp::open(&[MONITOR], &serato.places(), None);
    app.wait_for_library();
    app.resize(WIDE);
    app.click("One, ");
    assert!(!app.is_enabled("Prelisten") && !app.shows(PLACE));
    app.move_mouse_over("Prelisten");
    assert!(app.shows("Prelisten: the headphones need a sound card with 4 channels"));
    drop(app);

    let mut app = start(&serato);
    app.click("Gone, ");
    assert!(!app.is_enabled("Prelisten"));
    app.move_mouse_over("Prelisten");
    assert!(app.shows("Prelisten: the file is not there"));
    app.click("One, ");
    app.click("Prelisten");
    wait_to_hear(&mut app);
    app.unplug();
    assert!(!app.is_enabled("Prelisten") && !app.is_selected("Prelisten"));
    // It comes back, but not the prelisten.
    app.set_devices(&[CONSOLE]);
    app.wait_seconds(5);
    assert!(app.is_enabled("Prelisten") && !app.is_selected("Prelisten"));
    assert!(is_silent(&mut app));
    app.click("Prelisten");
    wait_to_hear(&mut app);
}

/// The path of a file that does not exist.
fn serato_gone() -> std::path::PathBuf {
    std::env::temp_dir().join("looped is not here.mp3")
}

/// PRE-6
#[test]
fn the_prelisten_leaves_no_trace() {
    let file = tone_file(220.0);
    let serato = library(&[("One", &file)]);
    let mut app = start(&serato);
    app.click("One, ");
    app.click("Prelisten");
    wait_to_hear(&mut app);
    app.click("Rec");
    app.listen_for(1.0);
    app.click("Rec");
    app.listen_for(0.01);
    app.wait_while("Saving the recording");
    let recorded = read(&app.disk.folder.join(format!("{NAME}.wav")));
    assert!(recorded.len() > 40_000);
    assert!(recorded.iter().all(|frame| *frame == [0, 0]));
    // Longer than what makes a track count.
    app.sleep(40.0);
    app.update();
    assert!(app.is_selected("Prelisten"));
    assert!(!app.shows("was played") && app.shows("History (0)"));
}

/// PRE-7
#[test]
fn a_broken_file_is_not_heard() {
    let (file, broken) = (tone_file(330.0), save("broken.mp3", b"not music at all"));
    let serato = library(&[("One", &file), ("Broken", &broken)]);
    let mut app = start(&serato);
    app.load("A", &file);
    app.click("Play A");
    app.click("Broken, ");
    app.click("Prelisten");
    app.wait_until("Cannot hear broken.mp3: ");
    assert!(!app.is_selected("Prelisten"));
    let heard = app.listen();
    assert!(tone(&heard[0], 330.0) > 0.05 && peak(&heard[2]) == 0.0);
    // The next one works, and the message goes away.
    app.click("One, ");
    app.click("Prelisten");
    wait_to_hear(&mut app);
    assert!(!app.shows("Cannot hear"));
}
