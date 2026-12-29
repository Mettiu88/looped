//! Acceptance criteria in `docs/features/low-windows.md`.

use eframe::egui::{Key, Modifiers};
use looped::app::MIN_WINDOW_SIZE;
use looped::library::Places;

use crate::files::{AudioFile, new_path, song_file, tone_file};
use crate::scratch::pitch;
use crate::support::{CONSOLE, MONITOR, TestApp, assert_no_clicks, peak, tone};

const HZ: f32 = 1_000.0;
/// The lowest window with the usual layout.
const USUAL: [f32; 2] = [1160.0, 940.0];
const DECKS: [&str; 4] = ["A", "B", "C", "D"];

/// A folder with some copies of a track, each with a long name.
fn songs(count: usize) -> AudioFile {
    let folder = new_path("songs");
    std::fs::create_dir_all(&*folder).unwrap();
    let song = song_file(44_100, 120.0, 0.25);
    for index in 0..count {
        let name = format!("{index:02} {}.wav", "A very long title ".repeat(8));
        std::fs::copy(&*song, folder.join(name)).unwrap();
    }
    folder
}

/// Four tracks that play, with long titles, and the library that they come from.
fn full(app: &mut TestApp, folder: &std::path::Path) {
    let song = std::fs::read_dir(folder).unwrap().next().unwrap().unwrap();
    for deck in DECKS {
        app.click(&format!("Choose deck {deck}"));
        app.load_with_beats(deck, &song.path());
        app.click(&format!("Play {deck}"));
    }
    app.add_folder(Some(folder));
    app.play_along(0.2);
}

/// With the master at full, and only a tone on deck A in the mix.
fn one_tone(size: [f32; 2]) -> TestApp {
    let mut app = TestApp::start_with_console(&[]);
    app.console(&[[0xBE, 0x23, 127], [0xBF, 0x08, 0]]);
    app.resize(size);
    app.load("A", &tone_file(HZ));
    app
}

/// LOW-1
#[test]
fn everything_fits_in_a_low_window() {
    // A row cut in half would be found.
    let folder = songs(2);
    let mut app = TestApp::start_with_console(&[]);
    app.resize(MIN_WINDOW_SIZE);
    app.assert_everything_fits();
    full(&mut app, &folder);
    app.assert_everything_fits();
    assert_eq!(app.listed().len(), 2);
    app.click("Large library");
    app.assert_everything_fits();
    app.click("Large library");
    app.click("Grid C");
    app.click("Rec");
    app.play_along(0.2);
    app.assert_everything_fits();
    // At every height up to the usual layout, and with the largest wheels.
    for size in [[1280.0, 720.0], [1536.0, 784.0], [1160.0, 939.0]] {
        app.resize(size);
        app.assert_everything_fits();
        assert!(app.listed().len() >= 2);
    }
}

/// LOW-2
#[test]
fn no_control_disappears() {
    let mut app = TestApp::start_with_console(&[]);
    let song = song_file(44_100, 120.0, 0.0);
    for deck in ["A", "B"] {
        app.load_with_beats(deck, &song);
    }
    app.resize(USUAL);
    let usual = app.controls();
    app.resize(MIN_WINDOW_SIZE);
    assert_eq!(app.controls(), usual);

    // They work where they are drawn.
    for knob in ["Gain A", "High A", "Mid B", "Low B", "Filter A", "Wet/Dry"] {
        let before = app.knob(knob);
        app.turn(knob, 40.0);
        assert!(app.knob(knob) > before, "{knob}");
    }
    for fader in ["Volume A", "Tempo B", "Crossfader"] {
        app.drag(fader, 0.25);
        let low = app.knob(fader);
        app.drag(fader, 0.75);
        assert_ne!(app.knob(fader), low, "{fader}");
    }
    let tempo = app.tempo("B");
    app.click_there("Increase tempo B");
    assert!((app.tempo("B") - tempo - 0.1).abs() < 1e-6);
    for button in ["Reverb", "Effects A", "Cue B", "Key lock A", "Range 16% A"] {
        assert!(!app.is_selected(button), "{button}");
        app.click_there(button);
        assert!(app.is_selected(button), "{button}");
    }
    app.click_there("Longer effects");
    assert!(app.shows("2 beats"));
    app.click_there("Play A");
    app.play_along(0.5);
    app.click_there("Pause A");
    assert!(app.knob("Position A") > 0.4);
    // In pause it puts the cue point there.
    assert!(!app.is_selected("Cue point A"));
    app.click_there("Cue point A");
    app.play_along(0.1);
    assert!(app.is_selected("Cue point A"));
    app.click_there("Sync B");
    assert_eq!(app.tempo("B"), app.tempo("A"));
}

/// LOW-3
#[test]
fn high_windows_do_not_change() {
    let mut app = TestApp::start_with_console(&[]);
    let mut heights = |size| {
        app.resize(size);
        ["Play A", "Cue point A", "Gain A", "Echo", "Pad 1 A"].map(|name| app.height(name))
    };
    let usual = [86.0, 56.0, 56.0, 30.0, 34.0];
    assert_eq!(heights(USUAL), usual);
    assert_eq!(heights([1160.0, 1080.0]), usual);
    let low = heights([1160.0, 939.0]);
    assert!(low.iter().zip(usual).all(|(low, usual)| *low < usual));
    assert_eq!(heights(USUAL), usual);
    // The library begins below the decks, where it always did.
    app.resize(USUAL);
    assert!(app.is_above("Range 8% A", "Search") && app.is_above("Cue point A", "Sync A"));
}

/// LOW-4
#[test]
fn changing_layout_does_not_touch_the_mix() {
    let mut app = one_tone(USUAL);
    app.turn("High A", -30.0);
    app.click("Play A");
    app.play_along(1.0);
    let values = |app: &TestApp| {
        let names = ["Volume A", "High A", "Filter A", "Tempo A", "Crossfader"];
        names.map(|name| app.knob(name))
    };
    let before = values(&app);
    let level = peak(&app.play_along(0.3));
    let mut heard = Vec::new();
    for size in [MIN_WINDOW_SIZE, [1536.0, 784.0], USUAL, MIN_WINDOW_SIZE] {
        app.resize(size);
        heard.extend(app.play_along(0.2));
        assert_eq!(values(&app), before);
    }
    assert_no_clicks(&heard, HZ, level);

    // Cue held during the change ends when the mouse lets go.
    app.click("Pause A");
    app.click("Cue point A");
    app.play_along(0.3);
    app.resize(USUAL);
    let point = app.around("Cue point A", 0.0, 0.0);
    app.mouse_down(point);
    assert!(peak(&app.play_along(0.3)) > 0.05);
    app.resize(MIN_WINDOW_SIZE);
    app.mouse_up(point);
    app.play_along(0.3);
    assert_eq!(peak(&app.play_along(0.3)), 0.0);
    assert!(app.shows("Play A"));
}

/// LOW-5
#[test]
fn the_library_can_be_enlarged() {
    let folder = songs(20);
    let data = new_path("data");
    let places = Places {
        serato: data.join("serato"),
        data: data.join("looped"),
    };
    let mut app = TestApp::open(&[CONSOLE], &places, Some(&[]));
    app.click("Auto gain");
    app.console(&[[0xBE, 0x23, 127], [0xBF, 0x08, 0]]);
    app.resize(MIN_WINDOW_SIZE);
    app.add_folder(Some(&folder));
    app.load("A", &tone_file(HZ));
    app.click("Play A");
    let few = app.listed().len();
    app.click_there("Large library");
    app.play_along(0.1);
    assert!(app.is_selected("Large library"));
    assert!(app.listed().len() >= few + 9, "{}", app.listed().len());
    assert!(!app.shows("Play A") && !app.shows("Pause A") && !app.shows("Crossfader"));
    assert!(app.shows("Waveform A") && app.shows("Pad 1 A"));

    // Music, keys and console go on, and so does what the panels of the decks usually do.
    app.play_along(0.3);
    assert!((pitch(&app.play_along(0.5)) - HZ).abs() < 5.0);
    app.key_down(Key::W);
    app.play_along(0.2);
    assert!(pitch(&app.play_along(0.5)) > HZ * 1.01);
    app.key_up(Key::W);
    app.console(&[[0x90, 0x00, 0x7F]]);
    app.play_along(0.2);
    assert_eq!(peak(&app.play_along(0.2)), 0.0);

    // A track is loaded with the mouse and with the keys.
    let track = app.listed()[7].clone();
    app.drag_track(&track, 0.75, "Position B");
    app.wait_for_loading();
    assert!(app.shows("On deck B"));
    app.press_key(Key::ArrowDown);
    app.press_key_with(Modifiers::SHIFT, Key::ArrowLeft);
    app.wait_for_loading();
    assert!(app.shows("On deck A"));

    app.click_there("Large library");
    assert!(app.is_enabled("Play A") && app.is_enabled("Play B"));
    app.click("Large library");
    drop(app);
    let app = TestApp::open(&[CONSOLE], &places, None);
    assert!(!app.is_selected("Large library") && app.shows("Crossfader"));
}

/// LOW-6
#[test]
fn sampler_and_warnings_fit_in_a_low_window() {
    let folder = songs(2);
    // With the longest messages: no console, and no headphones.
    for device in [CONSOLE, MONITOR] {
        let mut app = TestApp::start(&[device]);
        app.resize(MIN_WINDOW_SIZE);
        full(&mut app, &folder);
        app.assert_everything_fits();
        assert_eq!(app.listed().len(), 2);
        app.click("Rec");
        app.click("Sampler");
        app.play_along(0.2);
        app.assert_everything_fits();
        assert!(app.shows("All samples") && !app.shows("Large library"));
        // The search is not there: the keys are still for the decks.
        app.press_key_with(Modifiers::COMMAND, Key::F);
        app.press_key(Key::L);
        assert!(app.shows("Play D"));

        app.click("Sampler");
        assert_eq!(app.listed().len(), 2);
        app.click("Large library");
        app.click("Sampler");
        app.assert_everything_fits();
        assert!(app.shows("All samples") && app.listed().len() == 2);
        // With more room there are both.
        app.click("Large library");
        app.resize([1160.0, 784.0]);
        app.assert_everything_fits();
        assert!(app.shows("All samples") && app.listed().len() >= 2);
    }
}

/// LOW-7
#[test]
fn the_preferences_scroll_in_a_low_window() {
    let mut app = one_tone(MIN_WINDOW_SIZE);
    app.click("Open preferences");
    app.click_there("Sharp crossfader");
    assert!(app.is_selected("Sharp crossfader"));
    app.move_mouse_over("Check at startup");
    for _ in 0..20 {
        app.turn_wheel(-1.0);
    }
    app.click_there("Libraries");
    assert!(app.is_selected("Libraries"));
    // After a click the mouse of the tests is nowhere.
    app.move_mouse_over("Matches accepts a BPM within");
    for _ in 0..200 {
        app.turn_wheel(5.0);
    }
    app.wait_seconds(1);
    app.click_there("Choose keys");
    app.move_mouse_over("Key of Pad 4, with Shift 8, right deck");
    for _ in 0..20 {
        app.turn_wheel(-1.0);
    }
    app.click_there("Key of Crossfader to the right, second key");
    app.press_key(Key::G);
    assert!(app.is_enabled("Restore keys"));
    app.click_there("Close preferences");
    assert!(!app.shows("Restore keys"));
}

/// LOW-8
#[test]
fn low_windows_have_wheels_too() {
    for size in [[1400.0, 640.0], [1536.0, 784.0]] {
        let mut app = one_tone(size);
        assert!(app.height("Jog A") >= 170.0 && app.height("Jog B") >= 170.0);
        app.assert_everything_fits();
        app.click("Play A");
        app.play_along(3.0);
        app.mouse_down(app.around("Jog A", 0.0, 0.7));
        app.play_along(0.9);
        assert_eq!(peak(&app.play_along(0.3)), 0.0);
        let from = app.knob("Position A");
        // A quarter of a turn, of 1.8 seconds.
        for step in 1..=10 {
            app.move_mouse(app.around("Jog A", f64::from(step) / 40.0, 0.7));
        }
        app.play_along(0.5);
        app.update();
        let moved = app.knob("Position A") - from;
        assert!((moved - 0.45).abs() < 0.001, "{moved}");
        app.mouse_up(app.around("Jog A", 0.25, 0.7));
        app.play_along(0.5);
        assert!((pitch(&app.play_along(0.5)) - HZ).abs() < 5.0);
    }
}

/// LOW-9
#[test]
fn narrow_windows_scratch_on_the_waveform() {
    for size in [MIN_WINDOW_SIZE, [1399.0, 1080.0]] {
        let mut app = one_tone(size);
        assert!(app.is_selected("Scratch A") && !app.shows("Scratch C"));
        app.click("Play A");
        app.play_along(5.0);
        app.press("Waveform A", 0.5);
        app.play_along(0.9);
        assert_eq!(peak(&app.play_along(0.3)), 0.0);
        // To the right goes back: an eighth of 8 seconds.
        app.update();
        let from = app.knob("Position A");
        app.hover("Waveform A", 0.625);
        app.play_along(0.5);
        app.update();
        let moved = app.knob("Position A") - from;
        assert!((moved + 1.0).abs() < 0.001, "{moved}");
        app.release("Waveform A", 0.625);
        app.play_along(0.5);
        assert!((pitch(&app.play_along(0.5)) - HZ).abs() < 5.0);

        // The button does not touch the waveform behind it, and is that of the console.
        app.click_there("Scratch A");
        assert!(!app.is_selected("Scratch A"));
        app.console(&[[0x90, 0x07, 0x7F]]);
        assert!(app.is_selected("Scratch A"));
        app.console(&[[0x90, 0x07, 0x7F]]);
        app.press("Waveform A", 0.5);
        app.hover("Waveform A", 0.7);
        app.play_along(0.2);
        assert!(tone(&app.play_along(0.3), HZ) > 0.1);
        app.release("Waveform A", 0.7);

        // It goes with the chosen deck.
        app.click("Choose deck C");
        app.load("C", &tone_file(HZ));
        assert!(app.is_selected("Scratch C") && !app.shows("Scratch A"));
    }
}

/// LOW-10
#[test]
fn the_window_is_not_higher_than_the_screen() {
    let open = |screen| TestApp::start_with_console(&[]).set_screen(screen);
    assert_eq!(open([1920.0, 1200.0]), None);
    assert_eq!(open([1536.0, 864.0]), Some(784.0));
    assert_eq!(open([1280.0, 720.0]), Some(640.0));
    // Only once: later it is the user who decides.
    let mut app = TestApp::start_with_console(&[]);
    assert_eq!(app.set_screen([1536.0, 864.0]), Some(784.0));
    assert_eq!(app.set_screen([1280.0, 720.0]), None);
}
