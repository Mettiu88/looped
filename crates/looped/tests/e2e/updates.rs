//! Acceptance criteria in `docs/features/updates.md`.

use std::sync::atomic::Ordering::Relaxed;

use looped::app::MIN_WINDOW_SIZE;
use looped::library::Places;

use crate::files::{AudioFile, new_path, song_file};
use crate::support::{CONSOLE, FakeUpdates, TestApp, updates};

const OPEN: &str = "Open preferences";
const CLOSE: &str = "Close preferences";
const INSTALL: &str = "Install and restart";

/// An installed copy, with a newer version on GitHub.
fn with_new_version() {
    let updates = updates();
    updates.is_installed.store(true, Relaxed);
    *updates.version.lock().unwrap() = Some("9.8.7".into());
}

fn counts(updates: &FakeUpdates) -> [u32; 3] {
    [&updates.checks, &updates.downloads, &updates.installs].map(|count| count.load(Relaxed))
}

fn start() -> TestApp {
    let mut app = TestApp::start(&[CONSOLE]);
    app.wait_until("Update to 9.8.7");
    app
}

fn open(data: &AudioFile) -> TestApp {
    let places = Places {
        serato: data.join("serato"),
        data: data.join("looped"),
    };
    TestApp::open(&[CONSOLE], &places, None)
}

/// UPD-1
#[test]
fn a_new_version_is_announced() {
    with_new_version();
    let mut app = start();
    assert!(app.shows("looped 9.8.7 is available. It is installed from the preferences"));
    app.resize(MIN_WINDOW_SIZE);
    app.assert_everything_fits();
    // Seen once, the message leaves its place. The mark on the gear stays.
    app.click(OPEN);
    app.click(CLOSE);
    assert!(!app.shows("is available") && app.shows("Update to 9.8.7"));
    app.click(OPEN);
    assert!(app.is_enabled(INSTALL));
    app.click(CLOSE);
    // In a lower window the preferences scroll.
    app.resize([1160.0, 940.0]);
    app.assert_window_fits(OPEN);
    assert!(app.is_enabled(INSTALL));
}

/// UPD-2
#[test]
fn nothing_is_installed_without_asking() {
    with_new_version();
    let updates = updates();
    let mut app = start();
    app.wait_seconds(5);
    app.click(OPEN);
    app.wait_seconds(5);
    assert_eq!(counts(&updates), [1, 0, 0]);
    assert!(!app.is_closing());

    updates.is_slow.store(true, Relaxed);
    app.click(INSTALL);
    assert!(app.shows("Downloading looped 9.8.7...") && !app.shows(INSTALL));
    assert!(!app.is_enabled("Check now"));
    updates.is_slow.store(false, Relaxed);
    app.wait_until("Closing to install the update");
    assert_eq!(counts(&updates), [1, 1, 1]);
}

/// UPD-3
#[test]
fn the_music_is_never_stopped_by_an_update() {
    with_new_version();
    let updates = updates();
    let mut app = start();
    app.load("A", &song_file(44_100, 120.0, 0.0));
    let music = |app: &mut TestApp, button: &str| {
        app.click(CLOSE);
        app.click(button);
        app.listen_for(0.1);
        app.update();
        app.click(OPEN);
    };
    app.click(OPEN);
    music(&mut app, "Play A");
    assert!(!app.is_enabled(INSTALL));
    music(&mut app, "Pause A");
    assert!(app.is_enabled(INSTALL));
    music(&mut app, "Rec");
    assert!(!app.is_enabled(INSTALL));
    app.click(CLOSE);
    app.click("Rec");
    app.listen_for(0.01);
    app.wait_while("Saving the recording");
    app.click(OPEN);

    // The music starts while it is being downloaded: the user will ask again.
    updates.is_slow.store(true, Relaxed);
    app.click(INSTALL);
    music(&mut app, "Play A");
    updates.is_slow.store(false, Relaxed);
    app.wait_until("looped 9.8.7 is ready to be installed");
    app.wait_seconds(2);
    assert!(!app.is_enabled(INSTALL) && !app.is_closing());
    assert_eq!(counts(&updates), [1, 1, 0]);
    music(&mut app, "Pause A");
    assert_eq!(counts(&updates), [1, 1, 0]);
    app.click(INSTALL);
    // Not downloaded twice.
    assert_eq!(counts(&updates), [1, 1, 1]);
}

/// UPD-4
#[test]
fn without_the_check_there_is_no_connection() {
    with_new_version();
    let updates = updates();
    let data = new_path("data");
    let mut app = open(&data);
    // This first start does look for it.
    app.wait_until("Update to 9.8.7");
    app.click(OPEN);
    app.click("Check at startup");
    drop(app);
    let before = counts(&updates);
    assert_eq!(before, [1, 0, 0]);

    let mut app = open(&data);
    app.wait_seconds(5);
    app.click(OPEN);
    assert!(!app.is_selected("Check at startup") && app.shows("Not checked yet"));
    assert_eq!(counts(&updates), before);
    // By hand it still works.
    app.click("Check now");
    app.wait_until("looped 9.8.7 is available");
    app.click("Restore new versions");
    assert!(app.is_selected("Check at startup"));
}

/// UPD-5
#[test]
fn a_failed_check_is_said_only_to_who_asked() {
    with_new_version();
    let updates = updates();
    updates.is_offline.store(true, Relaxed);
    let mut app = TestApp::start(&[CONSOLE]);
    app.click(OPEN);
    app.wait_while("Looking for a new version");
    assert!(app.shows("Not checked yet") && !app.shows("no network"));
    app.click("Check now");
    app.wait_until("Cannot look for updates: no network");

    updates.is_offline.store(false, Relaxed);
    app.click("Check now");
    app.wait_until("looped 9.8.7 is available");
    updates.is_offline.store(true, Relaxed);
    app.click(INSTALL);
    app.wait_until("Cannot download the update: no network");
    assert!(!app.is_closing());
    assert_eq!(counts(&updates)[2], 0);

    updates.is_offline.store(false, Relaxed);
    *updates.version.lock().unwrap() = None;
    app.click("Check now");
    app.wait_until("This is the latest version");
}

/// UPD-6
#[test]
fn a_copy_that_was_not_installed_says_so() {
    let mut app = TestApp::start(&[CONSOLE]);
    app.wait_seconds(2);
    app.click(OPEN);
    assert!(app.shows("This copy was not installed") && !app.is_enabled("Check now"));
    assert_eq!(counts(&updates()), [0, 0, 0]);
}
