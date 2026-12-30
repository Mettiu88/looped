//! Acceptance criteria in `docs/features/mixtrack-pro-fx.md`. The messages are those known from
//! Mixxx: nobody has recorded them from a real console.

use crate::console::light;
use crate::files::{new_path, steps_file, tone_file};
use crate::support::{CONSOLE, MONITOR, PRO_FX, TestApp, peak, tone};

const HZ: f32 = 1_000.0;
const PLAY: u8 = 0x00;
const TOUCH: u8 = 0x06;
/// Shift with Scratch. The console always says it with the number of its side.
const CHANGE: [u8; 3] = [0x90, 0x08, 0x7F];
const LIT: Option<u8> = Some(0x7F);
const DIM: Option<u8> = Some(0x01);
const IS_PRO_FX: &str = "Console controls: connected. It is the Mixtrack Pro FX.";
const IS_PLATINUM_FX: &str = "Console controls: connected. It is the Mixtrack Platinum FX.";

fn level(app: &mut TestApp, channel: usize) -> f32 {
    app.listen_for(0.3);
    tone(&app.listen_for(0.5)[channel], HZ)
}

/// With the master at full and only the left side in the mix.
fn start() -> TestApp {
    let mut app = TestApp::start_with_model(PRO_FX);
    app.console(&[[0xBE, 0x23, 127], [0xBF, 0x08, 0]]);
    app
}

/// PFX-1
#[test]
fn the_pro_fx_is_found() {
    let mut app = start();
    assert!(app.shows(IS_PRO_FX));
    assert_eq!(app.playing_on().as_deref(), Some(PRO_FX));
    // It is told to end its light show, and asked for its positions.
    let sent = app.sent_to_console();
    assert_eq!(sent[0], [0xF0, 0x7E, 0x00, 0x06, 0x01, 0xF7]);
    assert!(sent.contains(&vec![0xF0, 0x00, 0x20, 0x7F, 0x03, 0x01, 0xF7]));

    // Pulled out, and another model in its place.
    app.set_console(false);
    app.wait_seconds(2);
    assert!(app.shows("Console controls: disconnected."));
    app.set_console(true);
    app.wait_seconds(2);
    assert!(app.shows(IS_PRO_FX));
    app.set_model(CONSOLE);
    app.wait_seconds(3);
    assert!(app.shows(IS_PLATINUM_FX));

    // Plugged in later.
    let mut app = TestApp::start(&[MONITOR]);
    app.set_model(PRO_FX);
    app.set_console(true);
    app.wait_seconds(2);
    assert!(app.shows(IS_PRO_FX));
}

/// PFX-2
#[test]
fn other_mixtracks_are_only_sound_cards() {
    for name in ["Speakers (MixTrack Pro 3)", "Speakers (MixTrack Platinum)"] {
        let mut app = TestApp::start_with_model(name);
        app.wait_seconds(2);
        assert!(app.shows("Console controls: not found."), "{name}");
        assert_eq!(app.playing_on().as_deref(), Some(name));
        assert_eq!(app.sent_to_console(), Vec::<Vec<u8>>::new());
    }
}

/// PFX-3
#[test]
fn a_mix_works_from_the_pro_fx() {
    // A track is chosen and loaded.
    let folder = new_path("pro fx");
    std::fs::create_dir_all(&*folder).unwrap();
    std::fs::copy(&*tone_file(HZ), folder.join("tone.wav")).unwrap();
    let mut app = start();
    app.add_folder(Some(&folder));
    app.console(&[[0xBF, 0x00, 1]]);
    assert!(app.selected().is_some());
    app.console(&[[0x9F, 0x02, 0x7F], [0x8F, 0x02, 0x00]]);
    app.wait_for_loading();

    app.console(&[[0x90, PLAY, 0x7F], [0x80, PLAY, 0x00]]);
    assert!(app.shows("Pause A") && app.shows("Play B"));
    assert!((level(&mut app, 0) - 0.25).abs() < 0.005);

    // Mixer and tempo, of both sides.
    for (channel, deck) in [(0, "A"), (1, "B")] {
        for (number, name) in [
            (0x16, "Gain"),
            (0x17, "High"),
            (0x18, "Mid"),
            (0x19, "Low"),
            (0x1A, "Filter"),
        ] {
            app.console(&[[0xB0 | channel, number, 127]]);
            assert_eq!(app.knob(&format!("{name} {deck}")), 1.0, "{name}");
            app.console(&[[0xB0 | channel, number, 64]]);
        }
        app.console(&[[0xB0 | channel, 0x09, 127], [0xB0 | channel, 0x29, 127]]);
        assert_eq!(app.tempo(deck), 8.0);
        app.console(&[[0xB0 | channel, 0x09, 64], [0xB0 | channel, 0x29, 0]]);
        app.console(&[[0xB0 | channel, 0x1C, 0]]);
        assert_eq!(app.knob(&format!("Volume {deck}")), 0.0);
        app.console(&[[0xB0 | channel, 0x1C, 127]]);
    }
    assert!((level(&mut app, 0) - 0.25).abs() < 0.005);

    // A pad marks a hot cue, and goes back to it.
    app.console(&[[0x94, 0x14, 0x7F], [0x84, 0x14, 0x00]]);
    let marked = app.knob("Position A");
    app.play_along(1.0);
    app.console(&[[0x94, 0x14, 0x7F], [0x84, 0x14, 0x00]]);
    app.play_along(0.1);
    assert!((app.knob("Position A") - marked).abs() < 0.3);

    // The low pass, all of it, takes the tone away while the lever is on.
    app.console(&[[0x98, 0x01, 0x7F], [0x88, 0x01, 0x00], [0xB8, 0x04, 127]]);
    app.console(&[[0xB8, 0x03, 1]]);
    app.listen_for(3.0);
    assert!(level(&mut app, 0) < 0.05);
    app.console(&[[0xB8, 0x03, 0]]);
    assert!((level(&mut app, 0) - 0.25).abs() < 0.005);

    // A hand on the platter holds the track, and moves it.
    app.console(&[[0x90, TOUCH, 0x7F]]);
    app.listen_for(0.6);
    assert_eq!(peak(&app.listen_for(0.3)[0]), 0.0);
    app.console(&[[0xB0, 0x06, 60]; 10]);
    assert!(peak(&app.listen_for(0.1)[0]) > 0.1);
    app.console(&[[0x90, TOUCH, 0x00]]);
    assert!((level(&mut app, 0) - 0.25).abs() < 0.005);
}

/// PFX-4
#[test]
fn the_headphone_knobs_of_the_pro_fx_work() {
    let mut app = start();
    for (number, name) in [(0x27, "Cue/Mix"), (0x2F, "Headphones")] {
        for (value, position) in [(127, 1.0), (0, 0.0)] {
            app.console(&[[0xBE, number, value]]);
            assert_eq!(app.knob(name), position, "{name}");
        }
    }
    app.load("A", &tone_file(HZ));
    app.click("Play A");
    app.console(&[[0xBE, 0x2F, 127]]);
    assert!(level(&mut app, 2) < 0.001);
    app.console(&[[0xBE, 0x27, 127]]);
    assert!(level(&mut app, 2) > 0.2);
}

/// PFX-5
#[test]
fn the_pro_fx_has_lights_but_no_screens() {
    let mut app = start();
    let mut everything = app.sent_to_console();
    assert_eq!(light(&everything, 0x90, PLAY), DIM);
    assert_eq!(light(&everything, 0x99, 0x03), LIT);

    app.load("A", &tone_file(HZ));
    app.click("Play A");
    app.play_along(0.5);
    let sent = app.sent_to_console();
    assert_eq!(light(&sent, 0x90, PLAY), LIT);
    assert_eq!(light(&sent, 0xB0, 0x1F), Some(36));
    everything.extend(sent);
    everything.extend(app.quit());

    let allowed: [&[u8]; 4] = [
        &[0xF0, 0x7E, 0x00, 0x06, 0x01, 0xF7],
        &[0xF0, 0x00, 0x20, 0x7F, 0x03, 0xF7],
        &[0xF0, 0x00, 0x20, 0x7F, 0x03, 0x01, 0xF7],
        &[0xF0, 0x00, 0x20, 0x7F, 0x02, 0xF7],
    ];
    assert_eq!(everything.last().unwrap(), allowed[3]);
    assert_eq!(light(&everything, 0x90, PLAY), DIM);
    for message in everything {
        let is_light = match message[..] {
            // Buttons, pads and effects of two decks, without elapsed time and choice of deck.
            [0x90 | 0x91, number, _] => ![0x46, 0x08].contains(&number),
            [0x94 | 0x95 | 0x98 | 0x99, ..] => true,
            [0xB0 | 0xB1, 0x1F, _] => true,
            _ => false,
        };
        assert!(
            is_light || allowed.contains(&&message[..]),
            "{message:02X?}"
        );
    }
}

/// PFX-6
#[test]
fn a_side_of_the_pro_fx_can_pass_to_another_deck() {
    for in_window in [false, true] {
        let mut app = start();
        app.load("A", &steps_file());
        app.sent_to_console();
        let change = |app: &mut TestApp, deck: &str| {
            if in_window {
                app.click(&format!("Choose deck {deck}"));
            } else {
                app.console(&[CHANGE, [0x80, 0x08, 0x00]]);
            }
        };
        change(&mut app, "C");
        assert!(app.shows("Play C") && app.shows("Play B"));
        app.load("C", &tone_file(HZ));

        app.console(&[[0x90, PLAY, 0x7F], [0x80, PLAY, 0x00]]);
        assert!(app.shows("Pause C"));
        assert_eq!(light(&app.sent_to_console(), 0x90, PLAY), LIT);
        assert!((level(&mut app, 0) - 0.25).abs() < 0.005);
        app.console(&[[0xB0, 0x1C, 64], [0x94, 0x14, 0x7F], [0x84, 0x14, 0x00]]);
        assert!((app.knob("Volume C") - 0.5).abs() < 0.01);
        assert_eq!(light(&app.sent_to_console(), 0x94, 0x14), LIT);

        // The wheel, also while the window is busy.
        app.send_from_console(&[&[0x90, TOUCH, 0x7F]]);
        app.listen_for(0.6);
        assert_eq!(peak(&app.listen_for(0.3)[0]), 0.0);
        app.send_from_console(&[&[0x90, TOUCH, 0x00]]);
        app.update();

        // The first deck was left as it was, and its lights come back with it.
        change(&mut app, "A");
        assert!(app.shows("Play A"));
        assert_eq!(app.knob("Position A"), 0.0);
        assert_eq!(app.knob("Volume A"), 1.0);
        let sent = app.sent_to_console();
        assert_eq!(light(&sent, 0x90, PLAY), DIM);
        assert_eq!(light(&sent, 0x94, 0x14), DIM);
        // Its fader waits until it is where the volume is.
        app.console(&[[0xB0, 0x1C, 70]]);
        assert_eq!(app.knob("Volume A"), 1.0);
        app.console(&[[0xB0, 0x1C, 127], [0xB0, 0x1C, 100]]);
        assert!((app.knob("Volume A") - 100.0 / 127.0).abs() < 0.01);
    }

    // The other side, and Load goes there.
    let mut app = start();
    app.console(&[[0x91, 0x08, 0x7F]]);
    assert!(app.shows("Play A") && app.shows("Play D"));
    // The console comes back while D is chosen.
    app.set_console(false);
    app.wait_seconds(2);
    app.set_console(true);
    app.wait_seconds(2);
    app.load("D", &tone_file(HZ));
    app.console(&[[0x91, PLAY, 0x7F]]);
    assert!(app.shows("Pause D"));
}

/// PFX-7
#[test]
fn the_platter_of_the_pro_fx_is_released_by_the_change() {
    for in_window in [false, true] {
        let mut app = start();
        app.load("A", &tone_file(HZ));
        app.click("Play A");
        app.console(&[[0x90, TOUCH, 0x7F]]);
        app.listen_for(0.6);
        assert_eq!(peak(&app.listen_for(0.3)[0]), 0.0);
        if in_window {
            app.click("Choose deck C");
        } else {
            app.console(&[CHANGE]);
        }
        assert!((level(&mut app, 0) - 0.25).abs() < 0.005);
        // The hand still there does nothing to A, and leaves nothing held.
        app.console(&[[0xB0, 0x06, 60]; 10]);
        assert!((level(&mut app, 0) - 0.25).abs() < 0.005);
        app.console(&[[0x90, TOUCH, 0x00]]);
        app.console(&[CHANGE]);
        assert!((level(&mut app, 0) - 0.25).abs() < 0.005);
    }
}
