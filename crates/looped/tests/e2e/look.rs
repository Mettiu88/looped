//! Acceptance criteria in `docs/features/look.md`.

use eframe::egui::Color32;
use looped::style::{DECKS as COLOURS, GREEN, RED, YELLOW};

use crate::files::{new_path, song_file, tone_file};
use crate::support::{CONSOLE, MONITOR, TestApp};

const DECKS: [&str; 4] = ["A", "B", "C", "D"];

fn choose(app: &mut TestApp, deck: &str) {
    app.click(&format!("Choose deck {deck}"));
}

/// Which decks the colours of a control are of.
fn decks_of(app: &TestApp, control: &str) -> Vec<&'static str> {
    let drawn = app.colours(control);
    let decks = DECKS.into_iter().zip(COLOURS);
    let mut decks: Vec<_> = decks.collect();
    decks.retain(|(_, colour)| drawn.contains(colour));
    decks.into_iter().map(|(deck, _)| deck).collect()
}

/// STY-1
#[test]
fn each_deck_has_its_colour() {
    let mut app = TestApp::start(&[CONSOLE]);
    let song = song_file(44_100, 120.0, 0.25);
    for deck in ["A", "B", "C", "D"] {
        choose(&mut app, deck);
        app.load_with_beats(deck, &song);
        // Off, they do not have it.
        for name in ["Cue", "Effects", "Key lock", "Gain", "Saved Loops", "Grid"] {
            let control = format!("{name} {deck}");
            assert!(decks_of(&app, &control).is_empty(), "{control}");
        }
        app.turn(&format!("Gain {deck}"), 30.0);
        for name in ["Cue", "Effects", "Key lock", "Saved Loops", "Grid"] {
            app.click(&format!("{name} {deck}"));
        }
        for name in [
            "Play",
            "Cue point",
            "Volume",
            "Tempo",
            "Gain",
            "Cue",
            "Effects",
            "Key lock",
            "Choose deck",
            "Range 8%",
            "Grid",
            "Waveform",
        ] {
            let control = format!("{name} {deck}");
            assert_eq!(decks_of(&app, &control), [deck], "{control}");
        }
        app.click(&format!("Play {deck}"));
        assert_eq!(decks_of(&app, &format!("Pause {deck}")), [deck]);
    }
    // The two sides of the crossfader are the chosen decks.
    assert_eq!(decks_of(&app, "Crossfader"), ["C", "D"]);
    choose(&mut app, "A");
    assert_eq!(decks_of(&app, "Crossfader"), ["A", "D"]);
    assert_eq!(decks_of(&app, "Volume A"), ["A"]);
}

/// STY-2
#[test]
fn icons_say_their_name() {
    let mut app = TestApp::start(&[CONSOLE]);
    app.load_with_beats("A", &song_file(44_100, 120.0, 0.25));
    app.click("Sampler");
    for name in [
        "Play A",
        "Cue point A",
        "Cue A",
        "Effects A",
        "Load A",
        "Key lock A",
        "Quantise",
        "Push A",
        "Slow down A",
        "Show recordings",
        "Refresh",
        "Sync A",
        "Rec",
        "Sampler",
        "Grid A",
        "Cue sampler",
        "Load sample 1",
        "Refresh library",
        "Analyse",
        "Add folder",
    ] {
        let hint = format!("{name}: ");
        assert!(!app.shows(&hint), "{name}");
        app.hover(name, 0.5);
        app.wait_seconds(1);
        assert!(app.shows(&hint), "{name}");
    }
    // No button is without a name.
    assert!(app.button_names().iter().all(|name| !name.is_empty()));
}

/// STY-3
#[test]
fn knobs_show_their_value() {
    let mut app = TestApp::start(&[CONSOLE]);
    // On both sides.
    assert_eq!((app.written("Gain"), app.written("0.0 dB")), (2, 0));
    app.hover_knob("Gain A");
    assert_eq!((app.written("Gain"), app.written("0.0 dB")), (1, 1));

    // The hand can go away from the knob while it holds it.
    app.hold_knob("Gain A", 100.0);
    assert_eq!((app.written("Gain"), app.written("+12.0 dB")), (1, 1));
    app.let_go();
    assert_eq!((app.written("Gain"), app.written("+12.0 dB")), (2, 0));

    app.hover_knob("Headphones");
    assert_eq!((app.written("Phones"), app.written("50%")), (0, 1));
}

/// STY-4
#[test]
fn the_crossfader_is_short() {
    let mut app = TestApp::start(&[CONSOLE]);
    assert!(app.is_left_of("Cue A", "Crossfader"));
    // The knobs of the headphones are below it, between their buttons and away from the levels.
    let knobs = ["Cue A", "Cue/Mix", "Headphones", "Cue B"];
    assert!(
        knobs
            .windows(2)
            .all(|pair| app.is_left_of(pair[0], pair[1]))
    );
    for above in ["Crossfader", "Level A", "Level B"] {
        assert!(app.is_above(above, "Cue/Mix") && app.is_above(above, "Headphones"));
    }
    app.drag("Crossfader", 0.0);
    assert_eq!(app.knob("Crossfader"), -1.0);
    // Its width has half a cap at each end.
    let width = 220.0;
    app.press("Crossfader", 10.0 / width);
    for (points, expected) in [(0.0, -1.0), (100.0, 0.0), (200.0, 1.0), (150.0, 0.5)] {
        app.hover("Crossfader", (10.0 + points) / width);
        let position = app.knob("Crossfader");
        assert!((position - expected).abs() < 0.01, "{position} at {points}");
    }
    app.release("Crossfader", 160.0 / width);
}

/// STY-5
#[test]
fn levels_change_colour() {
    let mut app = TestApp::start(&[CONSOLE]);
    let lit = |app: &TestApp, meter: &str| {
        let drawn = app.colours(meter);
        [GREEN, YELLOW, RED].map(|colour| drawn.contains(&colour))
    };
    app.load("A", &tone_file(300.0));
    assert_eq!(lit(&app, "Level A"), [false; 3]);
    app.click("Play A");
    app.drag("Master", 0.0);
    app.turn("Gain A", -100.0);
    app.play_along(0.3);
    assert!(app.meter("Level A").unwrap() < -12.0);
    assert_eq!(lit(&app, "Level A"), [true, false, false]);

    app.turn("Gain A", 188.0);
    app.play_along(0.3);
    assert!((-3.0..0.0).contains(&app.meter("Level A").unwrap()));
    assert_eq!(lit(&app, "Level A"), [true, true, false]);

    app.turn("Gain A", 100.0);
    app.turn("Mid A", 100.0);
    app.play_along(0.3);
    assert!(app.meter("Level A").unwrap() > 0.0);
    assert_eq!(lit(&app, "Level A"), [true; 3]);

    // That of the mix, when the limiter works.
    assert!(!lit(&app, "Mix level")[2] && !app.shows("limiting"));
    app.drag("Master", 1.0);
    app.play_along(0.3);
    assert!(lit(&app, "Mix level")[2] && app.shows("limiting"));
}

/// STY-6
#[test]
fn the_grid_has_its_own_panel() {
    let mut app = TestApp::start(&[MONITOR]);
    app.load_with_beats("A", &tone_file(300.0));
    app.click("Play A");
    let is_open = |app: &TestApp| app.shows("Tap A") && !app.shows("Hot Cue A");
    assert!(!is_open(&app) && app.shows("Hot Cue A"));
    app.click("Grid A");
    assert!(is_open(&app) && !app.shows("Tap B"));

    assert!(app.shows("No regular beat found"));
    for _ in 0..4 {
        app.tap("Tap A");
        app.play_along(0.5);
        assert!(is_open(&app));
    }
    assert!(app.shows(" BPM") && !app.shows("No regular beat found"));
    // The pads can still be used.
    app.click("Pad 1 A");
    assert!(is_open(&app));
    app.click("Grid A");
    assert!(!is_open(&app));
}

/// STY-7
#[test]
fn loaded_tracks_are_marked() {
    let folder = new_path("marks");
    std::fs::create_dir_all(&*folder).unwrap();
    for name in ["one.wav", "two.wav"] {
        std::fs::copy(&*tone_file(300.0), folder.join(name)).unwrap();
    }
    let mut app = TestApp::start(&[MONITOR]);
    app.add_folder(Some(&folder));
    let rows = |app: &TestApp, deck: &str| {
        let mark = format!("On deck {deck}");
        ["one.wav, ", "two.wav, "].map(|track| app.is_beside(&mark, track))
    };
    assert!(!app.shows("On deck"));
    app.load("A", &folder.join("one.wav"));
    assert_eq!(rows(&app, "A"), [true, false]);
    assert_eq!(decks_of(&app, "On deck A"), ["A"]);
    app.load("A", &folder.join("two.wav"));
    assert_eq!(rows(&app, "A"), [false, true]);

    // The same track on more than one deck, also a hidden one.
    choose(&mut app, "D");
    app.load("D", &folder.join("two.wav"));
    choose(&mut app, "B");
    assert_eq!(
        [rows(&app, "A"), rows(&app, "D")],
        [[false, true], [false, true]]
    );
    assert!(!app.shows("On deck B"));
}

/// The lowest one where nothing is made lower. For the others see `low_windows.rs`.
const SMALL_WINDOW: [f32; 2] = [1160.0, 940.0];

/// STY-8
#[test]
fn everything_fits_in_a_small_window() {
    let folder = new_path("long");
    std::fs::create_dir_all(&*folder).unwrap();
    let song = song_file(44_100, 120.0, 0.25);
    let long = folder.join(format!("{}.wav", "A very long title ".repeat(8)));
    std::fs::copy(&*song, &long).unwrap();
    // With the longest messages: no console, and no headphones.
    for device in [CONSOLE, MONITOR] {
        let mut app = TestApp::start(&[device]);
        app.resize(SMALL_WINDOW);
        app.assert_everything_fits();
        for deck in DECKS {
            choose(&mut app, deck);
            app.load_with_beats(deck, &long);
            app.click(&format!("Play {deck}"));
        }
        app.add_folder(Some(&folder));
        app.play_along(0.2);
        app.assert_everything_fits();
        app.click("Grid C");
        app.click("Sampler");
        app.click("Rec");
        app.play_along(0.2);
        app.assert_everything_fits();
        // The library is small, but it can still be used.
        assert_eq!(app.listed().len(), 1);
        choose(&mut app, "A");
        app.assert_everything_fits();
    }
}

/// The colour of a deck is never that of another one, or of a level.
#[test]
fn colours_are_all_different() {
    let mut colours: Vec<Color32> = COLOURS.into_iter().chain([GREEN, YELLOW, RED]).collect();
    colours.sort_by_key(|colour| colour.to_array());
    colours.dedup();
    assert_eq!(colours.len(), 7);
}
