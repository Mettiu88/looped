//! Acceptance criteria in `docs/features/output-device.md`.

use crate::files::{TONE_A, tone_file};
use crate::support::{CONSOLE, MONITOR, TestApp, peak};

/// OUT-1
#[test]
fn picks_the_console_over_the_default_device() {
    let app = TestApp::start(&[MONITOR, CONSOLE]);
    assert_eq!(app.playing_on().as_deref(), Some(CONSOLE));
    assert!(!app.shows("console not found"));
}

/// OUT-2
#[test]
fn without_the_console_it_warns_and_uses_the_default_device() {
    let mut app = TestApp::start(&[MONITOR, "Headset"]);
    assert_eq!(app.playing_on().as_deref(), Some(MONITOR));
    assert!(app.shows("console not found"));

    app.set_devices(&[MONITOR, "Headset", CONSOLE]);
    app.click("Refresh");
    assert_eq!(app.playing_on().as_deref(), Some(CONSOLE));
    assert!(!app.shows("console not found"));
}

/// OUT-3
#[test]
fn opens_without_any_device() {
    let app = TestApp::start(&[]);
    assert_eq!(app.playing_on(), None);
    assert!(app.shows("console not found"));
}

/// OUT-4
#[test]
fn unplugging_the_device_is_reported_and_refresh_recovers() {
    let mut app = TestApp::start(&[MONITOR, CONSOLE]);
    app.load("A", &tone_file(TONE_A));
    app.click("Play A");
    app.unplug();
    assert_eq!(app.playing_on(), None);
    assert!(app.shows("Audio stopped: device not available"));
    assert!(!app.shows("Pause A"));

    app.click("Refresh");
    assert_eq!(app.playing_on().as_deref(), Some(MONITOR));
    assert!(!app.shows("Audio stopped"));
}

/// OUT-5
#[test]
fn changing_device_moves_the_output_and_pauses_the_decks() {
    let mut app = TestApp::start(&[MONITOR, CONSOLE]);
    app.load("A", &tone_file(TONE_A));
    app.click("Play A");
    app.choose_device(MONITOR);

    assert_eq!(app.playing_on().as_deref(), Some(MONITOR));
    assert!(app.shows("Play A"));
    assert_eq!(peak(&app.listen()[0]), 0.0);
}

/// OUT-6
#[test]
fn a_device_that_does_not_open_shows_the_reason() {
    let app = TestApp::start_with_broken_devices(&[CONSOLE]);
    assert!(app.shows("device busy"));
    assert_eq!(app.playing_on(), None);
}

/// OUT-7
#[test]
fn dropouts_are_shown() {
    let mut app = TestApp::start(&[CONSOLE]);
    assert!(app.shows("0 dropouts"));
    app.report_dropout();
    assert!(app.shows("1 dropouts"));
}
