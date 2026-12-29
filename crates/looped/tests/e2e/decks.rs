//! Acceptance criteria in `docs/features/four-decks.md`.

use crate::console::light;
use crate::files::{song_file, steps_file, tone_file};
use crate::screens::Screen;
use crate::support::{TestApp, assert_no_clicks, peak, tone};

const DECKS: [&str; 4] = ["A", "B", "C", "D"];
const TONES: [f32; 4] = [300.0, 500.0, 700.0, 1_100.0];
const PLAY: u8 = 0x00;
const CHOOSE: u8 = 0x08;
const TOUCH: u8 = 0x06;
const LIT: Option<u8> = Some(0x7F);
const DIM: Option<u8> = Some(0x01);

/// What a control says while that of the console is somewhere else.
const HINT: &str = "On the console, move it here";

fn choose(app: &mut TestApp, deck: &str) {
    app.click(&format!("Choose deck {deck}"));
}

/// Four tones, one for each deck, all playing. C and D are chosen.
fn four_tones() -> TestApp {
    let mut app = TestApp::start_with_console(&[]);
    for (deck, hz) in DECKS.into_iter().zip(TONES) {
        choose(&mut app, deck);
        app.load(deck, &tone_file(hz));
        app.click(&format!("Play {deck}"));
    }
    app.listen_for(0.1);
    app
}

/// Which decks are heard.
fn heard(app: &mut TestApp) -> [bool; 4] {
    app.listen_for(0.1);
    let sound = app.listen_for(0.5)[0].clone();
    TONES.map(|hz| tone(&sound, hz) > 0.01)
}

/// DCK-1
#[test]
fn four_tracks_play_together() {
    let mut app = four_tones();
    assert_eq!(heard(&mut app), [true; 4]);
    for (index, deck) in DECKS.into_iter().enumerate() {
        choose(&mut app, deck);
        let mut expected = [true; 4];
        expected[index] = false;
        app.drag(&format!("Volume {deck}"), 0.0);
        assert_eq!(heard(&mut app), expected);
        app.drag(&format!("Volume {deck}"), 1.0);
        app.click(&format!("Pause {deck}"));
        assert_eq!(heard(&mut app), expected);
        app.click(&format!("Play {deck}"));
    }
    // Each with its own tempo.
    choose(&mut app, "C");
    app.drag("Tempo C", 1.0);
    app.listen_for(0.1);
    let sound = &app.listen_for(0.5)[0];
    let speed = 1.0 + app.tempo("C") as f32 / 100.0;
    assert!(speed != 1.0);
    for hz in [300.0, 500.0, 700.0 * speed, 1_100.0] {
        assert!(tone(sound, hz) > 0.01, "{hz}");
    }
}

/// DCK-2
#[test]
fn a_side_passes_from_a_deck_to_the_other() {
    let mut app = TestApp::start_with_console(&[]);
    let sent = app.sent_to_console();
    // The console is told before it is asked where its controls are.
    let place = |wanted: &[u8]| sent.iter().position(|message| message == wanted).unwrap();
    for status in [0x90, 0x91] {
        let asked = place(&[0xF0, 0x00, 0x20, 0x7F, 0x03, 0x01, 0xF7]);
        assert!(place(&[status, CHOOSE, 0x7F]) < asked);
    }

    app.load("A", &tone_file(400.0));
    app.drag("Volume A", 0.5);
    app.click("Play A");
    let mut sound = app.play_along(0.2);
    choose(&mut app, "C");
    assert_eq!(light(&app.sent_to_console(), 0x92, CHOOSE), LIT);
    assert!(app.shows("Play C") && app.shows("Play B") && !app.shows("Pause A"));
    assert!(app.shows("No track loaded"));
    sound.extend(app.play_along(0.2));
    assert!(app.meter("Level A").is_some());
    // A track goes where the side is.
    app.load("C", &steps_file());
    assert!(!app.shows("Pause C"));
    sound.extend(app.play_along(0.2));

    app.console(&[[0x90, CHOOSE, 0x7F]]);
    assert!(app.shows("Pause A") && !app.shows("Play C"));
    app.console(&[[0x80, CHOOSE, 0x00], [0x93, CHOOSE, 0x7F]]);
    assert!(app.shows("Pause A") && app.shows("Play D"));
    sound.extend(app.play_along(0.2));
    assert_no_clicks(&sound, 400.0, 0.25);
    assert!((app.knob("Volume A") - 0.5).abs() < 0.02);

    // It is left as it was found.
    let sent = app.quit();
    assert_eq!(light(&sent, 0x91, CHOOSE), LIT);
}

/// DCK-3
#[test]
fn the_console_follows_the_chosen_deck() {
    let mut app = TestApp::start_with_console(&[]);
    app.load("A", &steps_file());
    app.console(&[[0x92, CHOOSE, 0x7F], [0x82, CHOOSE, 0x00]]);
    app.console(&[[0x9F, 0x04, 0x7F]]);
    assert!(app.shows("Select a track in the library first"));
    app.load("C", &tone_file(1_000.0));

    app.console(&[[0x92, PLAY, 0x7F], [0x82, PLAY, 0x00]]);
    assert!(app.shows("Pause C"));
    app.play_along(1.0);
    app.console(&[
        [0xB2, 0x1C, 64],
        [0xB2, 0x16, 127],
        [0xB2, 0x09, 0],
        [0xB2, 0x29, 0],
    ]);
    assert!((app.knob("Volume C") - 0.5).abs() < 0.01);
    assert_eq!(app.knob("Gain C"), 1.0);
    assert_eq!(app.tempo("C"), -8.0);
    // A pad, and back to it.
    app.console(&[[0x96, 0x14, 0x7F], [0x86, 0x14, 0x00]]);
    app.play_along(1.0);
    let before = app.knob("Position C");
    app.console(&[[0x96, 0x14, 0x7F], [0x86, 0x14, 0x00]]);
    app.play_along(0.1);
    assert!(app.knob("Position C") < before - 0.5);
    // The platter.
    app.console(&[[0x92, TOUCH, 0x7F]]);
    app.listen_for(0.6);
    assert_eq!(peak(&app.listen_for(0.3)[0]), 0.0);
    app.console(&[[0xB2, 0x06, 60]; 10]);
    assert!(peak(&app.listen_for(0.1)[0]) > 0.1);
    app.console(&[[0x92, TOUCH, 0x00]]);

    // None of this was for the other deck.
    app.console(&[[0x90, CHOOSE, 0x7F]]);
    assert!(app.shows("Play A"));
    assert_eq!(app.knob("Position A"), 0.0);
    assert_eq!((app.knob("Volume A"), app.tempo("A")), (1.0, 0.0));
}

/// DCK-4
#[test]
fn controls_wait_after_a_change() {
    let mut app = TestApp::start_with_console(&[]);
    let controls = [
        ("Volume", 0x1C, 1.0),
        ("Gain", 0x16, 0.0),
        ("High", 0x17, 0.0),
        ("Mid", 0x18, 0.0),
        ("Low", 0x19, 0.0),
        ("Filter", 0x1A, 0.0),
    ];
    // Those of the previous turns are waiting too.
    for (others, (name, number, neutral)) in controls.into_iter().enumerate() {
        let [on_a, on_c] = ["A", "C"].map(|deck| format!("{name} {deck}"));
        app.console(&[[0xB0, number, 20]]);
        let moved = app.knob(&on_a);
        app.console(&[[0x92, CHOOSE, 0x7F]]);
        assert_eq!(app.count(HINT), others + 1, "{name}");
        app.console(&[[0xB2, number, 30]]);
        assert_eq!(app.knob(&on_c), neutral, "{name}");
        // It gets there, or past it, and from then on it works.
        app.console(&[[0xB2, number, 127]]);
        assert_eq!(app.knob(&on_c), 1.0);
        assert_eq!(app.count(HINT), others, "{name}");
        app.console(&[[0xB2, number, 90]]);
        assert!(app.knob(&on_c) < 0.75);
        app.console(&[[0x90, CHOOSE, 0x7F]]);
        assert_eq!(app.knob(&on_a), moved);
        app.console(&[[0xB0, number, 80]]);
        assert_eq!(app.knob(&on_a), moved);
        app.console(&[[0xB0, number, 21], [0xB0, number, 40]]);
        assert!(app.knob(&on_a) > moved);
    }
    // The tempo comes in two messages.
    app.console(&[[0xB0, 0x09, 127], [0xB0, 0x29, 127], [0x92, CHOOSE, 0x7F]]);
    app.console(&[[0xB2, 0x09, 100], [0xB2, 0x29, 0]]);
    assert_eq!(app.tempo("C"), 0.0);
    app.console(&[[0xB2, 0x09, 60], [0xB2, 0x29, 0]]);
    assert_eq!(app.tempo("C"), -0.5);
    app.console(&[[0x90, CHOOSE, 0x7F]]);
    assert_eq!(app.tempo("A"), 8.0);
    app.console(&[[0xB0, 0x09, 70], [0xB0, 0x29, 0]]);
    assert_eq!(app.tempo("A"), 8.0);

    // A control that is already in the right place does not wait.
    let mut app = TestApp::start_with_console(&[[0xB0, 0x1C, 127]]);
    app.console(&[[0x92, CHOOSE, 0x7F], [0xB2, 0x1C, 100]]);
    assert!(app.knob("Volume C") < 0.8);
}

/// DCK-5
#[test]
fn the_console_shows_four_decks() {
    let mut app = TestApp::start_with_console(&[]);
    let sent = app.sent_to_console();
    for deck in 0..4 {
        assert_eq!(light(&sent, 0x90 + deck, PLAY), DIM);
        assert_eq!(light(&sent, 0x94 + deck, 0x00), LIT);
    }
    let mut screens: [Screen; 4] = Default::default();
    for (deck, screen) in (0..).zip(&mut screens) {
        screen.read(deck, &sent);
    }
    app.load_with_beats("A", &song_file(44_100, 120.0, 0.0));
    app.click("Play A");
    choose(&mut app, "C");
    app.load_with_beats("C", &song_file(44_100, 126.0, 0.0));
    app.play_along(1.0);
    let sent = app.sent_to_console();
    for (deck, screen) in (0..).zip(&mut screens) {
        screen.read(deck, &sent);
    }
    let [a, b, c, d] = &screens;
    // The hidden one goes on.
    assert!(a.time.unwrap() > 0.9);
    assert_eq!((a.bpm, c.bpm), (Some(120.0), Some(126.0)));
    assert_eq!((c.time, c.duration), (Some(0.0), Some(30.0)));
    // The only one that plays is the one to follow.
    assert_eq!((c.slower, c.faster), (Some(true), Some(false)));
    assert_eq!((b.bpm, d.bpm), (Some(0.0), Some(0.0)));
    assert_eq!(light(&sent, 0x90, PLAY), LIT);
    assert_eq!(light(&sent, 0x92, PLAY), None);
    assert!(light(&sent, 0xB0, 0x1F).unwrap() > 0);
    assert_eq!(light(&sent, 0xB2, 0x1F), None);
    app.console(&[[0x92, PLAY, 0x7F]]);
    app.play_along(0.2);
    let sent = app.sent_to_console();
    assert_eq!(light(&sent, 0x92, PLAY), LIT);
    assert!(light(&sent, 0xB2, 0x1F).unwrap() > 0);
}

/// DCK-6
#[test]
fn the_crossfader_has_two_decks_on_each_side() {
    let mut app = four_tones();
    app.drag("Crossfader", -1.0);
    assert_eq!(heard(&mut app), [true, false, true, false]);
    app.drag("Crossfader", 1.0);
    assert_eq!(heard(&mut app), [false, true, false, true]);
}

/// DCK-7
#[test]
fn sync_chooses_the_right_deck() {
    let mut app = TestApp::start_with_console(&[]);
    let bpm = [120.0, 124.0, 128.0, 118.0];
    for (deck, bpm) in DECKS.into_iter().zip(bpm) {
        choose(&mut app, deck);
        app.load_with_beats(deck, &song_file(44_100, bpm, 0.0));
    }
    // Which one is in front of A, which ones play, and which one A follows.
    for (opposite, playing, expected) in [
        ("B", "", 1),
        ("D", "", 3),
        ("B", "B", 1),
        ("B", "D", 3),
        ("D", "BD", 3),
        ("D", "BC", 1),
        ("B", "C", 2),
        ("B", "AC", 2),
        ("B", "CD", 2),
        ("B", "A", 1),
    ] {
        let press_play = |app: &mut TestApp| {
            for deck in (0..4).filter(|deck| playing.contains(DECKS[usize::from(*deck)])) {
                app.console(&[[0x90 + deck, PLAY, 0x7F]]);
            }
        };
        choose(&mut app, "A");
        choose(&mut app, opposite);
        press_play(&mut app);
        app.console(&[[0x90, 0x02, 0x7F]]);
        let wanted = (bpm[expected] / 120.0 - 1.0) * 100.0;
        let case = format!("{opposite} in front, {playing} playing");
        assert!((app.tempo("A") - wanted).abs() < 0.02, "{case}");
        press_play(&mut app);
        app.console(&[[0x90, 0x03, 0x7F]]);
        assert_eq!(app.tempo("A"), 0.0);
    }
}

/// DCK-8
#[test]
fn nothing_stays_pressed_after_a_change() {
    let hz = 1_000.0;
    let mut app = TestApp::start_with_console(&[]);
    app.load("A", &tone_file(hz));
    app.click("Play A");
    // Pushed, held still, and both at once.
    for held in [vec![[0x90, 0x0B, 0x7F]], vec![[0x90, TOUCH, 0x7F]]] {
        for in_window in [false, true] {
            app.console(&held);
            app.play_along(0.5);
            assert!(tone(&app.play_along(0.2), hz) < 0.05);
            if in_window {
                choose(&mut app, "C");
            } else {
                app.console(&[[0x92, CHOOSE, 0x7F]]);
            }
            app.play_along(0.5);
            assert!(tone(&app.play_along(0.2), hz) > 0.08);
            // The hand goes away on the other deck.
            app.console(&[[0x82, 0x0B, 0x00], [0x92, TOUCH, 0x00]]);
            app.console(&[[0x90, CHOOSE, 0x7F]]);
            app.play_along(0.2);
            // The edge pushes, and does not scratch.
            app.console(&[[0xB0, 0x06, 20]; 20]);
            assert!(tone(&app.play_along(0.05), hz) < 0.08);
            app.play_along(1.0);
        }
    }
    // Pushed in the window, by a hand that does not pass to the other deck.
    app.press("Push A", 0.5);
    app.play_along(0.2);
    app.console(&[[0x92, CHOOSE, 0x7F]]);
    app.play_along(0.2);
    assert!(tone(&app.play_along(0.2), hz) > 0.08);
    app.release("Push C", 0.5);

    // Cue goes back.
    app.load("B", &steps_file());
    app.console(&[[0x91, 0x01, 0x7F]]);
    app.play_along(0.5);
    app.console(&[[0x93, CHOOSE, 0x7F]]);
    app.play_along(0.2);
    app.console(&[[0x91, CHOOSE, 0x7F]]);
    assert!(app.shows("Play B"));
    assert_eq!(app.knob("Position B"), 0.0);

    // A roll ends.
    app.load_with_beats("B", &song_file(44_100, 120.0, 0.0));
    app.click("Play B");
    app.console(&[[0x95, 0x0D, 0x7F], [0x85, 0x0D, 0x00], [0x95, 0x1E, 0x7F]]);
    assert_eq!(light(&app.sent_to_console(), 0x95, 0x40), LIT);
    app.console(&[[0x93, CHOOSE, 0x7F]]);
    app.update();
    assert_eq!(light(&app.sent_to_console(), 0x95, 0x40), DIM);
}

/// DCK-9
#[test]
fn two_decks_are_as_simple_as_before() {
    let mut app = TestApp::start_with_console(&[]);
    app.load("A", &tone_file(300.0));
    choose(&mut app, "D");
    assert!(!app.shows("Waveform C") && !app.shows("Waveform D"));
    let before = app.height("Waveform A");
    app.load("D", &tone_file(300.0));
    for deck in DECKS {
        let height = app.height(&format!("Waveform {deck}"));
        assert!((height / before - 0.5).abs() < 0.05, "{height}");
    }
    // The panels do not move.
    assert!(app.is_left_of("Play A", "Play D"));
}

/// DCK-10
#[test]
fn the_level_of_a_hidden_deck_says_whose_it_is() {
    let mut app = TestApp::start_with_console(&[]);
    app.load("A", &tone_file(300.0));
    app.click("Play A");
    app.play_along(0.2);
    assert!(app.shows("Level A") && !app.shows("Level C"));
    for hidden in DECKS {
        assert!(!app.shows(&format!("Deck {hidden} is out of sight")));
    }

    choose(&mut app, "C");
    app.play_along(0.2);
    assert!(app.is_beside("Deck A is out of sight", "Deck C"));
    assert!(app.is_left_of("Deck A is out of sight", "Level A"));
    let blue = looped::style::DECKS[0];
    assert!(app.colours("Deck A is out of sight").contains(&blue));
    // The one that plays is A, and C is silent.
    assert!(app.meter("Level A").is_some());
    assert_eq!(app.meter("Level C"), None);

    choose(&mut app, "A");
    assert!(!app.shows("Deck C is out of sight"));
    assert!(!app.shows("Deck A is out of sight"));
}
