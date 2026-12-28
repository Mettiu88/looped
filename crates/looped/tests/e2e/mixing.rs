//! Acceptance criteria in `docs/features/mixing.md`.

use crate::files::{TONE_A, TONE_B, tone_file};
use crate::support::{CONSOLE, MONITOR, TestApp, peak, tone};

const HALF_POWER: f32 = std::f32::consts::FRAC_1_SQRT_2;
/// Level of a deck with everything at full.
const FULL: f32 = 0.25;

/// Levels of deck A and deck B in the master.
fn decks(app: &mut TestApp) -> [f32; 2] {
    let left = &app.listen()[0];
    [tone(left, 220.0), tone(left, 330.0)]
}

fn assert_close(actual: f32, expected: f32) {
    assert!(
        (actual - expected).abs() < 0.02 * FULL,
        "{actual} instead of {expected}"
    );
}

/// A 220 Hz tone on deck A, a 330 Hz one on deck B.
fn loaded(devices: &[&str]) -> TestApp {
    let mut app = TestApp::start(devices);
    app.load("A", &tone_file(TONE_A));
    app.load("B", &tone_file(TONE_B));
    app
}

/// Both decks playing, master at full.
fn playing() -> TestApp {
    let mut app = loaded(&[CONSOLE]);
    app.drag("Master", 1.0);
    app.click("Play A");
    app.click("Play B");
    app.listen();
    app
}

/// MIX-1
#[test]
fn is_silent_at_startup() {
    let mut app = loaded(&[CONSOLE]);
    assert!(app.listen().iter().all(|channel| peak(channel) == 0.0));
}

/// MIX-2
#[test]
fn each_deck_plays_its_own_tone_on_the_master_only() {
    for (button, expected) in [("Play A", [1.0, 0.0]), ("Play B", [0.0, 1.0])] {
        let mut app = loaded(&[CONSOLE]);
        app.click(button);
        app.listen();

        // Crossfader in the centre, master at half.
        let level = FULL * HALF_POWER * 0.5;
        let channels = app.listen();
        assert_eq!(channels.len(), 4);
        for master in &channels[..2] {
            assert_close(tone(master, 220.0), level * expected[0]);
            assert_close(tone(master, 330.0), level * expected[1]);
        }
        for headphones in &channels[2..] {
            assert_eq!(peak(headphones), 0.0);
        }
    }
}

/// MIX-3
#[test]
fn pause_silences_only_that_deck() {
    let mut app = playing();
    app.click("Pause A");
    app.listen();

    let [a, b] = decks(&mut app);
    assert_close(a, 0.0);
    assert_close(b, FULL * HALF_POWER);
    assert!(app.shows("Play A") && app.shows("Pause B"));

    app.click("Pause B");
    app.listen();
    assert_eq!(peak(&app.listen()[0]), 0.0);
}

/// MIX-4
#[test]
fn a_volume_changes_only_its_deck() {
    let mut app = playing();
    app.drag("Volume A", 0.5);
    app.listen();
    let [a, b] = decks(&mut app);
    assert!(a > 0.4 * FULL * HALF_POWER && a < 0.6 * FULL * HALF_POWER);
    assert_close(b, FULL * HALF_POWER);

    app.drag("Volume A", 1.0);
    app.drag("Volume B", 0.0);
    app.listen();
    let [a, b] = decks(&mut app);
    assert_close(a, FULL * HALF_POWER);
    assert_close(b, 0.0);
}

/// MIX-5
#[test]
fn crossfader_ends_isolate_a_deck() {
    let mut app = playing();
    for (position, expected) in [(0.0, [FULL, 0.0]), (1.0, [0.0, FULL])] {
        app.drag("Crossfader", position);
        app.listen();
        let [a, b] = decks(&mut app);
        assert_close(a, expected[0]);
        assert_close(b, expected[1]);
    }
}

/// MIX-6
#[test]
fn crossfader_keeps_the_power_constant() {
    let mut app = playing();
    let mut previous = f32::INFINITY;
    for position in [0.0, 0.2, 0.4, 0.6, 0.8, 1.0] {
        app.drag("Crossfader", position);
        app.listen();
        let [a, b] = decks(&mut app);
        assert_close(a.hypot(b), FULL);
        assert!(a < previous, "deck A does not fade");
        previous = a;
    }
}

/// MIX-7
#[test]
fn master_changes_the_whole_mix() {
    let mut app = playing();
    let full = decks(&mut app);
    app.drag("Master", 0.5);
    app.listen();
    let half = decks(&mut app);
    let ratio = half[0] / full[0];
    assert!(ratio > 0.4 && ratio < 0.6, "{ratio}");
    assert_close(half[1], full[1] * ratio);

    app.drag("Master", 0.0);
    app.listen();
    assert_eq!(peak(&app.listen()[0]), 0.0);
}

/// MIX-8
#[test]
fn the_output_never_exceeds_the_maximum() {
    let mut app = playing();
    app.drag("Volume A", 1.0);
    app.drag("Volume B", 1.0);
    let level = peak(&app.listen()[0]);
    assert!(level > FULL && level <= 1.0, "{level}");
}

/// MIX-9
#[test]
fn meters_follow_the_sound() {
    let mut app = loaded(&[CONSOLE]);
    for meter in ["Level A", "Level B", "Mix level"] {
        assert_eq!(app.meter(meter), None);
    }

    app.click("Play A");
    app.drag("Master", 1.0);
    app.drag("Crossfader", 0.0);
    app.listen();
    app.update();
    // The meters have started to fall by the time they are read.
    let near = |db: Option<f32>| db.is_some_and(|db| (-15.0..=-12.0).contains(&db));
    assert!(near(app.meter("Level A")), "{:?}", app.meter("Level A"));
    assert!(near(app.meter("Mix level")));
    assert_eq!(app.meter("Level B"), None);

    app.drag("Volume A", 0.0);
    app.listen();
    app.wait_seconds(2);
    app.listen();
    app.update();
    assert!(near(app.meter("Level A")));
    assert_eq!(app.meter("Mix level"), None);

    app.click("Pause A");
    app.listen();
    app.wait_seconds(2);
    assert_eq!(app.meter("Level A"), None);
}

/// MIX-10
#[test]
fn play_is_disabled_without_a_device() {
    let mut app = loaded(&[]);
    assert!(!app.is_enabled("Play A") && !app.is_enabled("Play B"));

    app.set_devices(&[CONSOLE]);
    app.click("Refresh");
    assert!(app.is_enabled("Play A") && app.is_enabled("Play B"));
}

/// MIX-11
#[test]
fn positions_survive_a_device_change() {
    let mut app = loaded(&[MONITOR, CONSOLE]);
    app.drag("Master", 1.0);
    app.drag("Crossfader", 1.0);
    app.choose_device(MONITOR);
    app.click("Play A");
    app.click("Play B");
    app.listen();

    let [a, b] = decks(&mut app);
    assert_close(a, 0.0);
    assert_close(b, FULL);
}

/// MIX-12
#[test]
fn moves_are_not_lost_when_the_device_is_stuck() {
    let mut app = playing();
    // Nobody empties the queue while the device is stuck: more moves than it can hold.
    for _ in 0..150 {
        app.drag("Crossfader", 0.0);
        app.drag("Crossfader", 1.0);
    }
    app.click("Pause B");
    app.drag("Crossfader", 0.0);

    // It catches up in order, one queue at each redraw.
    for _ in 0..5 {
        app.listen_for(0.05);
        app.update();
    }
    let [a, b] = decks(&mut app);
    assert_close(a, FULL);
    assert_close(b, 0.0);
}
