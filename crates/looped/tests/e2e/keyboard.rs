//! Acceptance criteria in `docs/features/keyboard.md`.

use eframe::egui::{Key, Modifiers};
use rusqlite::Connection;

use crate::files::{new_path, song_file, tone_file};
use crate::scratch::pitch;
use crate::support::{CONSOLE, MONITOR, SAMPLE_RATE, TestApp, assert_no_clicks, peak, tone};
use looped::app::MIN_WINDOW_SIZE;
use looped::library::Places;

const HZ: [f32; 2] = [440.0, 1_000.0];

/// Two tones that play, with the master at full.
fn two_tones() -> TestApp {
    let mut app = TestApp::start(&[MONITOR]);
    app.drag("Master", 1.0);
    for (deck, hz) in ["A", "B"].into_iter().zip(HZ) {
        app.load(deck, &tone_file(hz));
        app.click(&format!("Play {deck}"));
    }
    app
}

/// Whether each of the two is heard.
fn heard(app: &mut TestApp) -> [bool; 2] {
    app.play_along(0.1);
    let sound = app.play_along(0.5);
    HZ.map(|hz| tone(&sound, hz) > 0.01)
}

/// KBD-1
#[test]
fn keys_do_what_the_buttons_do() {
    let mut app = TestApp::start(&[MONITOR]);
    // Without tracks nothing happens.
    for key in [Key::A, Key::S, Key::E, Key::D, Key::Num1, Key::L, Key::Z] {
        app.press_key(key);
    }
    assert!(app.shows("Play A") && app.shows("Play B"));
    app.load_with_beats("A", &song_file(44_100, 120.0, 0.0));
    app.load_with_beats("B", &song_file(44_100, 126.0, 0.0));
    app.press_key(Key::A);
    assert!(app.shows("Pause A") && app.shows("Play B"));
    app.press_key(Key::L);
    assert!(app.shows("Pause A") && app.shows("Pause B"));

    app.press_key(Key::E);
    assert!((app.tempo("A") - 5.0).abs() < 0.01, "{}", app.tempo("A"));
    app.play_along(0.2);
    app.press_key(Key::J);
    assert!(app.is_selected("Loop B") && !app.is_selected("Loop A"));
    app.press_key(Key::D);
    assert!(app.is_selected("Loop A"));
    app.press_key(Key::D);
    assert!(!app.is_selected("Loop A"));

    // The pads in their mode, on both sides, and with Shift the other four.
    app.click("Auto Loop A");
    app.press_key(Key::Num2);
    assert!(app.is_selected("Pad 2 A"));
    app.press_key_with(Modifiers::SHIFT, Key::Num2);
    assert!(app.is_selected("Pad 6 A"));
    app.click("Auto Loop B");
    app.press_key(Key::Num0);
    assert!(app.is_selected("Pad 4 B"));

    // The deck that is chosen.
    app.click("Choose deck C");
    app.load("C", &tone_file(HZ[0]));
    app.press_key(Key::A);
    assert!(app.shows("Pause C"));
    app.click("Choose deck A");
    assert!(app.shows("Pause A"));
}

/// KBD-2
#[test]
fn keys_can_be_held() {
    let mut app = TestApp::start(&[MONITOR]);
    app.drag("Master", 1.0);
    app.drag("Crossfader", -1.0);
    app.load("A", &tone_file(HZ[1]));
    app.key_down(Key::S);
    app.play_along(0.5);
    assert!(app.shows("Pause A"));
    // Kept pressed, the system repeats it.
    app.key_down(Key::S);
    app.key_down(Key::S);
    app.key_up(Key::S);
    app.play_along(0.1);
    assert!(app.shows("Play A"));
    assert_eq!(app.knob("Position A"), 0.0);
    // With Play it goes on.
    app.key_down(Key::S);
    app.key_down(Key::A);
    app.key_up(Key::A);
    app.key_up(Key::S);
    app.play_along(0.5);
    assert!(app.shows("Pause A") && app.knob("Position A") > 0.4);

    for (keys, expected) in [
        (&[Key::W][..], 1_040.0),
        (&[Key::Q], 960.0),
        // The last one counts.
        (&[Key::Q, Key::W], 1_040.0),
    ] {
        for key in keys {
            app.key_down(*key);
        }
        app.play_along(0.1);
        let pushed = pitch(&app.play_along(0.5));
        assert!((pushed - expected).abs() < 5.0, "{pushed}");
        for key in keys {
            app.key_up(*key);
        }
        app.play_along(0.1);
        assert!((pitch(&app.play_along(0.5)) - HZ[1]).abs() < 5.0);
    }

    // A hot cue on a paused deck. Shift goes up before its pad.
    app.press_key_with(Modifiers::SHIFT, Key::Num1);
    app.press_key(Key::A);
    app.key_down_with(Modifiers::SHIFT, Key::Num1);
    app.play_along(0.3);
    assert!(app.shows("Pause A"));
    app.key_up(Key::Num1);
    app.play_along(0.1);
    assert!(app.shows("Play A"));
}

/// KBD-3
#[test]
fn keys_cut_the_sound() {
    let mut app = two_tones();
    assert_eq!(heard(&mut app), [true, true]);
    for (left, right) in [(Key::Z, Key::X), (Key::N, Key::M)] {
        app.key_down(right);
        assert_eq!(app.knob("Crossfader"), 1.0);
        assert_eq!(heard(&mut app), [false, true]);
        app.key_down(left);
        assert_eq!(heard(&mut app), [true, false]);
        app.key_up(left);
        assert_eq!(heard(&mut app), [false, true]);
        app.key_up(right);
        assert_eq!(app.knob("Crossfader"), 0.0);
        assert_eq!(heard(&mut app), [true, true]);
    }

    let mut app = TestApp::start(&[MONITOR]);
    app.drag("Master", 1.0);
    app.load("A", &tone_file(HZ[0]));
    app.click("Play A");
    app.play_along(0.2);
    let mut sound = Vec::new();
    for _ in 0..10 {
        app.key_down(Key::X);
        sound.extend(app.play_along(0.07));
        app.key_up(Key::X);
        sound.extend(app.play_along(0.07));
    }
    assert_no_clicks(&sound, HZ[0], 0.25);
}

/// KBD-4
#[test]
fn a_moved_crossfader_ends_the_cut() {
    let mut app = two_tones();
    app.key_down(Key::X);
    app.drag("Crossfader", 0.25);
    let moved = app.knob("Crossfader");
    assert!((moved + 0.5).abs() < 0.1);
    app.key_up(Key::X);
    assert_eq!(app.knob("Crossfader"), moved);

    let mut app = TestApp::start_with_console(&[]);
    app.key_down(Key::X);
    app.console(&[[0xBF, 0x08, 0]]);
    app.key_up(Key::X);
    assert_eq!(app.knob("Crossfader"), -1.0);
}

/// KBD-5
#[test]
fn a_track_is_loaded_with_the_keys() {
    let folder = new_path("keys");
    std::fs::create_dir_all(&*folder).unwrap();
    for name in ["Amber", "Birch", "Cedar"] {
        std::fs::copy(&*tone_file(HZ[0]), folder.join(format!("{name}.wav"))).unwrap();
    }
    let mut app = TestApp::start(&[MONITOR]);
    app.add_folder(Some(&folder));
    app.press_key(Key::ArrowDown);
    let first = app.selected();
    app.press_key(Key::ArrowDown);
    app.press_key(Key::ArrowDown);
    let last = app.selected();
    assert!(first.is_some() && first != last);
    app.press_key(Key::ArrowUp);
    assert_ne!(app.selected(), last);
    app.press_key_with(Modifiers::SHIFT, Key::ArrowLeft);
    app.wait_for_loading();
    assert!(app.is_enabled("Play A") && !app.is_enabled("Play B"));
    app.press_key_with(Modifiers::SHIFT, Key::ArrowRight);
    app.wait_for_loading();
    assert!(app.is_enabled("Play B"));

    // From the search to the list and to the deck.
    app.press_key_with(Modifiers::COMMAND, Key::F);
    app.write_text("Cedar");
    assert_eq!(app.field("Search"), "Cedar");
    assert_eq!(app.listed().len(), 1);
    app.press_key(Key::ArrowDown);
    app.press_key(Key::A);
    assert!(app.shows("Pause A"));
    assert_eq!(app.field("Search"), "Cedar");
    // Esc leaves it too.
    app.press_key_with(Modifiers::COMMAND, Key::F);
    app.press_key(Key::Escape);
    app.press_key(Key::A);
    assert!(app.shows("Play A"));
    assert_eq!(app.field("Search"), "Cedar");

    app.click("Open preferences");
    app.click("Protection");
    app.click("Close preferences");
    app.press_key(Key::A);
    app.play_along(0.1);
    app.press_key_with(Modifiers::SHIFT, Key::ArrowLeft);
    assert!(app.shows("Protected: pause it to load"));
}

/// KBD-6
#[test]
fn writing_does_not_touch_the_decks() {
    let mut app = two_tones();
    app.press_key_with(Modifiers::COMMAND, Key::F);
    for key in [Key::A, Key::L, Key::X] {
        app.key_down(key);
        app.key_up(key);
    }
    assert!(app.shows("Pause A") && app.shows("Pause B"));
    app.press_key(Key::Escape);

    app.click("Open preferences");
    app.press_key(Key::A);
    app.press_key(Key::Escape);
    assert!(app.shows("Pause A"));

    for modifiers in [Modifiers::CTRL, Modifiers::ALT] {
        app.press_key_with(modifiers, Key::A);
        app.press_key_with(modifiers, Key::L);
    }
    assert!(app.shows("Pause A") && app.shows("Pause B"));
    app.press_key(Key::A);
    assert!(app.shows("Play A"));
}

/// KBD-7
#[test]
fn no_key_stays_held() {
    let mut app = two_tones();
    app.key_down(Key::W);
    app.key_down(Key::X);
    assert_eq!(app.knob("Crossfader"), 1.0);
    app.set_behind(true);
    assert_eq!(app.knob("Crossfader"), 0.0);
    app.drag("Crossfader", -1.0);
    app.play_along(0.1);
    assert!((pitch(&app.play_along(0.5)) - HZ[0]).abs() < 3.0);
    app.set_behind(false);

    app.key_down(Key::W);
    app.click("Choose deck C");
    app.play_along(0.1);
    assert!((pitch(&app.play_along(0.5)) - HZ[0]).abs() < 3.0);
    // Its key going up is nothing to the deck chosen now.
    app.key_up(Key::W);
    assert!(app.shows("Play C"));
}

/// KBD-8
#[test]
fn keys_count_by_their_place() {
    let mut app = two_tones();
    // On a French keyboard the Q is where the A is here, and the other way round.
    app.key_at(Key::Q, Key::A);
    assert!(app.shows("Play A"));
    app.key_at(Key::A, Key::Q);
    assert!(app.shows("Play A"));
}

/// KBD-9
#[test]
fn buttons_say_their_key() {
    let mut app = two_tones();
    for (button, key) in [
        ("Pause A", "[A]"),
        ("Pause B", "[L]"),
        ("Cue point B", "[K]"),
        ("Sync A", "[E]"),
        ("Push B", "[P]"),
        ("Slow down A", "[Q]"),
        ("Loop B", "[J]"),
        ("Pad 1 A", "[1]"),
        ("Pad 8 B", "[Shift+0]"),
    ] {
        app.move_mouse_over(button);
        assert!(app.shows(key), "{button}");
        app.let_go();
    }
}

/// KBD-10
#[test]
fn shortcuts_can_be_turned_off() {
    let data = new_path("data");
    let folder = data.join("music");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::copy(&*tone_file(HZ[0]), folder.join("One.wav")).unwrap();
    let places = places(&data);
    let mut app = TestApp::open(&[CONSOLE], &places, None);
    app.add_folder(Some(&folder));
    app.load("A", &tone_file(HZ[0]));
    app.key_down(Key::X);
    app.click("Open preferences");
    app.click("Shortcuts");
    app.click("Close preferences");
    // One that was held is still let go.
    app.key_up(Key::X);
    assert_eq!(app.knob("Crossfader"), 0.0);
    drop(app);

    let mut app = TestApp::open(&[CONSOLE], &places, None);
    app.load("A", &tone_file(HZ[0]));
    app.press_key(Key::A);
    app.key_down(Key::X);
    assert!(app.shows("Play A"));
    assert_eq!(app.knob("Crossfader"), 0.0);
    app.move_mouse_over("Play A");
    assert!(!app.shows("[A]"));
    app.press_key(Key::ArrowDown);
    assert!(app.selected().is_some());
    app.click("Open preferences");
    app.click("Restore keyboard shortcuts");
    app.click("Close preferences");
    app.press_key(Key::A);
    assert!(app.shows("Pause A"));
    app.play_along(0.3);
    assert!(peak(&app.play_along(0.1)[..SAMPLE_RATE as usize / 20]) > 0.0);
}

fn places(folder: &std::path::Path) -> Places {
    Places {
        serato: folder.join("serato"),
        data: folder.join("looped"),
    }
}

const PLAY_A: &str = "Key of Play and pause, left deck";
const CUE_A: &str = "Key of Cue point, left deck";
const RESTORE: &str = "Restore keys";

/// Opens the list of the keys.
fn open_keys(app: &mut TestApp) {
    app.click("Open preferences");
    app.click("Choose keys");
}

/// Gives another key to something, from the list.
fn choose_key(app: &mut TestApp, place: &str, key: Key) {
    app.click(place);
    app.press_key(key);
}

/// Whether the list waits for a key.
fn waits(app: &TestApp) -> bool {
    app.shows("Press a key for")
}

/// CHK-1
#[test]
fn a_key_can_be_changed() {
    let mut app = two_tones();
    open_keys(&mut app);
    choose_key(&mut app, PLAY_A, Key::G);
    assert!(!waits(&app));
    choose_key(
        &mut app,
        "Key of Crossfader to the right, first key",
        Key::Space,
    );
    // Nothing happens to the decks meanwhile.
    app.press_key(Key::G);
    assert!(app.shows("Pause A"));
    app.click("Close preferences");

    app.press_key(Key::A);
    assert!(app.shows("Pause A"));
    app.press_key(Key::G);
    assert!(app.shows("Play A") && app.shows("Pause B"));
    app.press_key(Key::L);
    assert!(app.shows("Play B"));
    app.key_down(Key::X);
    assert_eq!(app.knob("Crossfader"), 0.0);
    app.key_down(Key::Space);
    assert_eq!(app.knob("Crossfader"), 1.0);
    app.key_up(Key::Space);
    assert_eq!(app.knob("Crossfader"), 0.0);
}

/// CHK-2
#[test]
fn keys_in_use_are_swapped() {
    let mut app = two_tones();
    open_keys(&mut app);
    choose_key(&mut app, PLAY_A, Key::S);
    assert!(app.shows("S is Cue point, left deck."));
    app.click("Cancel");
    assert!(!app.is_enabled(RESTORE));
    // Esc answers no, and leaves the window open.
    choose_key(&mut app, PLAY_A, Key::S);
    app.press_key(Key::Escape);
    assert!(app.shows(PLAY_A) && !app.is_enabled(RESTORE));

    choose_key(&mut app, PLAY_A, Key::S);
    app.click("Swap");
    app.click("Close preferences");
    app.press_key(Key::S);
    assert!(app.shows("Play A"));
    app.key_down(Key::A);
    assert!(app.shows("Pause A"));
    app.key_up(Key::A);
    assert!(app.shows("Play A"));

    // Its own key is no trouble.
    open_keys(&mut app);
    choose_key(&mut app, PLAY_A, Key::S);
    assert!(!app.shows("Swap") && !waits(&app));
}

/// CHK-3
#[test]
fn a_key_can_be_taken_away() {
    let mut app = two_tones();
    open_keys(&mut app);
    app.click(PLAY_A);
    assert!(waits(&app));
    app.press_key(Key::Escape);
    assert!(!waits(&app) && app.shows(PLAY_A));
    app.click(PLAY_A);
    let elsewhere = app.around("Left deck and right deck", 0.0, 0.0);
    app.mouse_down(elsewhere);
    app.mouse_up(elsewhere);
    app.update();
    assert!(!waits(&app) && !app.is_enabled(RESTORE));

    choose_key(&mut app, PLAY_A, Key::Delete);
    assert!(app.is_enabled(RESTORE));
    // Without one it takes that of another, which is left with none.
    choose_key(&mut app, PLAY_A, Key::S);
    app.click("Swap");
    app.click("Close preferences");
    app.press_key(Key::A);
    assert!(app.shows("Pause A"));
    app.move_mouse_over("Cue point A");
    assert!(app.shows("while held") && !app.shows("["));
    app.press_key(Key::S);
    assert!(app.shows("Play A"));
}

/// CHK-4
#[test]
fn some_keys_cannot_be_chosen() {
    let mut app = two_tones();
    open_keys(&mut app);
    app.click(PLAY_A);
    for key in [Key::Enter, Key::ArrowUp, Key::Backspace, Key::Home] {
        app.press_key(key);
        assert!(app.shows("That key cannot be chosen"), "{key:?}");
    }
    app.press_key_with(Modifiers::CTRL, Key::G);
    assert!(app.shows("That key cannot be chosen"));
    app.press_key(Key::F5);
    assert!(!app.shows("cannot be chosen"));
    app.click("Close preferences");
    app.press_key(Key::F5);
    assert!(app.shows("Play A"));
}

/// CHK-5
#[test]
fn chosen_keys_have_their_own_name() {
    let mut app = two_tones();
    open_keys(&mut app);
    // As on an Italian keyboard, beside the L.
    app.click(PLAY_A);
    app.key_that_writes(Key::Semicolon, "ò");
    app.click(CUE_A);
    app.key_that_writes(Key::Semicolon, "ò");
    assert!(app.shows("Ò is Play and pause, left deck."));
    app.click("Cancel");
    app.click("Close preferences");
    app.move_mouse_over("Pause A");
    assert!(app.shows("[Ò]"));
    // Whatever it writes now.
    app.key_that_writes(Key::Semicolon, ";");
    assert!(app.shows("Play A"));
}

/// CHK-6
#[test]
fn chosen_keys_are_remembered() {
    let data = new_path("data");
    let places = places(&data);
    let mut app = TestApp::open(&[CONSOLE], &places, None);
    open_keys(&mut app);
    choose_key(&mut app, PLAY_A, Key::G);
    choose_key(&mut app, CUE_A, Key::Delete);
    drop(app);

    let mut app = TestApp::open(&[CONSOLE], &places, None);
    app.load("A", &tone_file(HZ[0]));
    app.press_key(Key::G);
    assert!(app.shows("Pause A"));
    open_keys(&mut app);
    app.click(RESTORE);
    app.click("Cancel");
    assert!(app.is_enabled(RESTORE));
    app.click(RESTORE);
    app.click("Yes, restore");
    assert!(!app.is_enabled(RESTORE));
    app.click("Back to preferences");
    assert!(app.shows("Restore crossfader curve"));
    app.click("Close preferences");
    app.press_key(Key::G);
    assert!(app.shows("Pause A"));
    app.press_key(Key::A);
    assert!(app.shows("Play A"));
}

/// CHK-7
#[test]
fn wrong_keys_are_ignored() {
    let data = new_path("data");
    let places = places(&data);
    drop(TestApp::open(&[CONSOLE], &places, None));
    // The same key twice, one that cannot be chosen, and something unknown.
    let keys = r#"{"play, left":"G G","cue, left":"G G","sync, left":"Escape","dance":"H H"}"#;
    let preferences = format!("(sharp_crossfader:true,keys:{keys})");
    let settings = format!("(has_sounds:true,preferences:{preferences})");
    let database = Connection::open(places.data.join("looped.sqlite")).unwrap();
    let change = "UPDATE settings SET value = ?";
    assert_eq!(database.execute(change, [settings]).unwrap(), 1);
    drop(database);
    let mut app = TestApp::open(&[CONSOLE], &places, None);
    app.load("A", &tone_file(HZ[0]));
    app.press_key(Key::G);
    assert!(app.shows("Pause A"));
    app.move_mouse_over("Cue point A");
    assert!(app.shows("[S]"));
    app.move_mouse_over("Sync A");
    assert!(app.shows("[E]"));
    // Everything else was read.
    app.click("Open preferences");
    assert!(app.is_selected("Sharp crossfader"));
}

/// CHK-8
#[test]
fn the_list_of_keys_does_not_stop_the_music() {
    let mut app = TestApp::start_with_console(&[]);
    app.resize(MIN_WINDOW_SIZE);
    app.console(&[[0xBE, 0x23, 127], [0xBF, 0x08, 0]]);
    app.load("A", &tone_file(HZ[0]));
    app.click("Play A");
    app.click("Open preferences");
    app.assert_window_fits("Choose keys");
    app.click(PLAY_A);
    let sound = app.play_along(0.5);
    assert!(tone(&sound, HZ[0]) > 0.1);
    app.console(&[[0x90, 0x00, 0x7F]]);
    assert!(app.is_enabled("Play A"));
}
