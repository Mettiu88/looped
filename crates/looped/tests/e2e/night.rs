//! Acceptance criteria in `docs/features/library-for-the-night.md`.

use std::fs;

use looped::app::{MIN_WINDOW_SIZE, WINDOW_SIZE};

use crate::files::{AudioFile, Sound, sine, song};
use crate::key_and_loudness::chords;
use crate::library::{FakeSerato, Song};
use crate::support::{TestApp, pass_minutes};

/// The browse knob, pressed, pressed with Shift, and turned by one.
const SHIFT_PRESS: [u8; 3] = [0x9F, 0x06, 0x7F];
const PRESS: [u8; 3] = [0x9F, 0x07, 0x7F];
const TURN: [u8; 3] = [0xBF, 0x00, 1];

const TITLES: [&str; 5] = ["One", "Two", "Three", "Four", "Five"];

/// Five tracks of a minute in the library of Serato, and a crate with two of them.
pub fn library() -> (FakeSerato, Vec<AudioFile>) {
    let serato = FakeSerato::new();
    let sound = Sound::new(8_000, 1, 60.0, |_, time| sine(300.0, 0.3, time));
    let files: Vec<_> = TITLES.iter().map(|_| sound.write_wav("tone.wav")).collect();
    let mut tracks = Vec::new();
    for (title, file) in TITLES.into_iter().zip(&files) {
        let song = Song {
            title,
            artist: "Zoe",
            ..Default::default()
        };
        tracks.push(serato.add(file, song));
    }
    serato.add_crate(20, "Party", 5, &[tracks[3], tracks[1]]);
    (serato, files)
}

/// As a track is listed.
fn row(title: &str) -> String {
    format!("{title}, Zoe")
}

/// The titles listed, in order.
fn listed(app: &TestApp) -> Vec<String> {
    let rows = app.listed().into_iter();
    let title = |row: String| row.split(", ").next().unwrap().to_owned();
    rows.map(title).collect()
}

/// Loads a track of the source that is open.
pub fn load(app: &mut TestApp, title: &str, deck: &str) {
    app.click(&row(title));
    app.click(&format!("Load {deck}"));
    app.wait_for_loading();
}

/// Plays a track on deck A until it counts, and pauses it.
pub fn play(app: &mut TestApp, title: &str) {
    load(app, title, "A");
    app.click("Play A");
    app.sleep(31.0);
    app.update();
    app.click("Pause A");
}

fn choose(app: &mut TestApp, title: &str, choice: &str) {
    app.right_click(&row(title));
    app.click(choice);
}

fn new_playlist(app: &mut TestApp, name: &str, create: &str) {
    app.click("New playlist");
    app.write("Playlist name", name);
    app.click(create);
}

/// NGT-1
#[test]
fn what_was_heard_is_marked() {
    let (serato, _files) = library();
    let mut app = TestApp::start_with_library(&serato.places());
    app.drag("Crossfader", 0.5);
    load(&mut app, "One", "A");
    app.click("Play A");
    app.play_along(28.0);
    assert!(!app.shows("was played"));
    app.play_along(3.0);
    assert!(app.shows("One was played at 21:00"));
    app.click("Pause A");

    // Only in the headphones, or not at all.
    load(&mut app, "Two", "B");
    app.click("Cue B");
    app.drag("Volume B", 0.0);
    app.click("Play B");
    app.sleep(40.0);
    app.drag("Volume B", 1.0);
    app.drag("Crossfader", 0.0);
    app.sleep(40.0);
    app.drag("Crossfader", 0.5);
    app.drag("Master", 0.0);
    app.sleep(40.0);
    app.drag("Master", 0.5);
    app.click("Pause B");
    // Held with Cue.
    app.console(&[[0x91, 0x01, 0x7F]]);
    assert!(app.shows("Pause B"));
    app.sleep(40.0);
    app.console(&[[0x81, 0x01, 0x00]]);
    app.update();
    assert!(!app.shows("Two was played"));
    // The seconds are added up, also after a pause.
    app.click("Play B");
    app.sleep(20.0);
    app.click("Pause B");
    app.sleep(20.0);
    assert!(!app.shows("Two was played"));
    app.click("Play B");
    app.sleep(11.0);
    app.update();
    assert!(app.shows("Two was played at 21:00"));

    // In every source, and it can be loaded again.
    app.click("Party (2)");
    assert!(app.shows("Two was played") && !app.shows("Four was played"));
    load(&mut app, "Two", "A");
    assert!(app.is_enabled("Play A"));
}

/// NGT-2
#[test]
fn the_history_is_kept() {
    let (serato, _files) = library();
    let mut app = TestApp::start_with_library(&serato.places());
    for title in ["Three", "One", "Three", "Two"] {
        play(&mut app, title);
        pass_minutes(5);
    }
    app.click("History (3)");
    assert_eq!(listed(&app), ["Three", "One", "Two"]);
    for text in ["Three was played at 21:00", "Two was played at 21:15"] {
        assert!(app.shows(text), "{text}");
    }
    drop(app);

    // Serato does not know these tracks any more: what was saved is enough.
    let elsewhere = FakeSerato::new();
    let places = looped::library::Places {
        serato: elsewhere.places().serato,
        data: serato.places().data,
    };
    pass_minutes(60 * 24);
    let mut app = TestApp::start_with_library(&places);
    assert!(app.shows("History (0)"));
    app.click("Night 2026-12-28 21:00 (3)");
    assert_eq!(listed(&app), ["Three", "One", "Two"]);
    assert!(app.shows("One was played at 21:05"));
    // The second time it can only be copied.
    app.right_click(&row("One"));
    assert!(!app.shows("Not played"));
}

/// NGT-3
#[test]
fn a_night_ends_after_six_hours() {
    let (serato, _files) = library();
    let mut app = TestApp::start_with_library(&serato.places());
    play(&mut app, "One");
    drop(app);
    pass_minutes(5 * 60);
    let mut app = TestApp::start_with_library(&serato.places());
    assert!(app.shows("One was played at 21:00"));
    play(&mut app, "Two");
    // Six hours are counted from the last track.
    pass_minutes(5 * 60);
    app.wait_seconds(3);
    assert!(app.shows("One was played") && app.shows("History (2)"));
    pass_minutes(2 * 60);
    app.wait_seconds(3);
    assert!(!app.shows("was played"));
    assert!(app.shows("History (0)") && app.shows("Night 2026-12-28 21:00 (2)"));
    play(&mut app, "One");
    drop(app);
    let app = TestApp::start_with_library(&serato.places());
    assert!(app.shows("One was played at 09:00") && !app.shows("Two was played"));
    assert!(app.shows("History (1)") && app.shows("Night 2026-12-28 21:00 (2)"));
}

/// NGT-12
#[test]
fn a_new_night_can_be_started_by_hand() {
    let (serato, _files) = library();
    let mut app = TestApp::start_with_library(&serato.places());
    app.click("History (0)");
    assert!(!app.is_enabled("New night"));
    app.click("Serato library (5)");
    choose(&mut app, "Five", "Add to Up next");
    play(&mut app, "One");
    load(&mut app, "Two", "A");
    app.click("Play A");
    app.sleep(31.0);
    app.click("History (2)");
    app.click("New night");
    assert!(app.shows("History (2)"));
    app.click("Yes, begin");
    assert!(!app.shows("was played") && app.listed().is_empty());
    assert!(app.shows("History (0)") && app.shows("Night 2026-12-28 21:00 (2)"));
    assert!(app.shows("Up next (1)"));
    // What is still playing counts for the new one too.
    app.sleep(31.0);
    app.update();
    assert_eq!(listed(&app), ["Two"]);
    app.click("Pause A");
    app.click("New night");
    app.click("Yes, begin");
    drop(app);

    let mut app = TestApp::start_with_library(&serato.places());
    assert!(app.shows("History (0)") && !app.shows("was played"));
    app.click("Serato library (5)");
    play(&mut app, "Three");
    drop(app);
    let app = TestApp::start_with_library(&serato.places());
    assert!(app.shows("History (1)") && app.shows("Three was played"));
    assert_eq!(app.count("Night 2026-12-28 21:00 ("), 2);
}

/// NGT-4
#[test]
fn a_mark_can_be_removed() {
    let (serato, _files) = library();
    let mut app = TestApp::start_with_library(&serato.places());
    play(&mut app, "One");
    play(&mut app, "Two");
    choose(&mut app, "One", "Not played");
    assert!(!app.shows("One was played") && app.shows("Two was played"));
    app.click("History (1)");
    choose(&mut app, "Two", "Not played");
    assert!(app.listed().is_empty());
    drop(app);
    let mut app = TestApp::start_with_library(&serato.places());
    app.click("Serato library (5)");
    assert!(app.shows("History (0)") && !app.shows("was played"));
    // It can be played after all.
    play(&mut app, "One");
    assert!(app.shows("History (1)"));
}

/// NGT-5
#[test]
fn the_queue_is_filled_and_remembered() {
    let (serato, _files) = library();
    let mut app = TestApp::start_with_library(&serato.places());
    choose(&mut app, "Four", "Add to Up next");
    app.drag_track(&row("Two"), 0.1, "Up next (1)");
    // Without a selection there is nothing to add.
    app.click("Party (2)");
    app.console(&[SHIFT_PRESS]);
    assert!(app.shows("Up next (2)"));
    app.click("Serato library (5)");
    app.console(&[PRESS, SHIFT_PRESS]);
    for message in [TURN, TURN, SHIFT_PRESS] {
        app.wait_seconds(1);
        app.console(&[message]);
    }
    for text in [
        "Four is number 1 in Up next",
        "Two is number 2 in Up next",
        "One is number 3 in Up next",
        "Three is number 4 in Up next",
    ] {
        assert!(app.shows(text), "{text}");
    }
    // Once more takes it out, and the others move up.
    app.click(&row("Two"));
    app.console(&[SHIFT_PRESS]);
    assert!(app.shows("One is number 2 in Up next") && !app.shows("Two is number"));
    drop(app);

    let mut app = TestApp::start_with_library(&serato.places());
    app.click("Up next (3)");
    assert_eq!(listed(&app), ["Four", "One", "Three"]);
    // From the console alone: the next one is selected at each removal.
    app.console(&[PRESS, SHIFT_PRESS, SHIFT_PRESS]);
    assert_eq!(listed(&app), ["Three"]);
    assert_eq!(app.selected(), Some(row("Three")));
    app.click("Empty");
    app.click("Yes, empty it");
    assert!(app.listed().is_empty() && !app.is_enabled("Empty"));
}

/// NGT-6
#[test]
fn played_tracks_leave_the_queue() {
    let (serato, _files) = library();
    let mut app = TestApp::start_with_library(&serato.places());
    for title in ["One", "Two"] {
        choose(&mut app, title, "Add to Up next");
    }
    app.click("Up next (2)");
    load(&mut app, "One", "A");
    app.click("Play A");
    app.sleep(20.0);
    app.update();
    assert_eq!(listed(&app), ["One", "Two"]);
    app.sleep(11.0);
    app.update();
    assert_eq!(listed(&app), ["Two"]);
    // It can go back there, and leaves again when it is played again.
    app.click("Pause A");
    app.click("Serato library (5)");
    choose(&mut app, "One", "Add to Up next");
    assert!(app.shows("One is number 2 in Up next"));
    play(&mut app, "One");
    assert!(app.shows("Up next (1)") && app.shows("One was played"));
}

/// NGT-7
#[test]
fn playlists_are_made_and_changed() {
    let (serato, _files) = library();
    let mut app = TestApp::start_with_library(&serato.places());
    new_playlist(&mut app, "Warm up", "Create empty");
    assert_eq!(app.source(), "Warm up (0)");
    app.click("Serato library (5)");
    for title in ["Three", "One", "Two", "One"] {
        let place = if title == "Three" { 0 } else { 1 };
        if place == 0 {
            app.drag_track(&row(title), 0.1, "Warm up (0)");
        } else {
            choose(&mut app, title, "Add to Warm up");
        }
    }
    app.click("Warm up (3)");
    assert_eq!(listed(&app), ["Three", "One", "Two"]);

    // In order by dragging: the first to the end, and then the last to the top.
    app.drag_track(&row("Three"), 0.5, &row("Two"));
    let after_one = listed(&app);
    assert!(after_one != ["Three", "One", "Two"], "{after_one:?}");
    app.drag_track(&row("Three"), 0.5, &row("One"));
    let own = listed(&app);
    assert_ne!(own, after_one);
    // A click on a column changes only what is shown, until the third one.
    app.click("Title");
    assert_eq!(listed(&app), ["One", "Three", "Two"]);
    app.drag_track(&row("Two"), 0.5, &row("One"));
    assert_eq!(listed(&app), ["One", "Three", "Two"]);
    app.click("Title A-Z");
    app.click("Title Z-A");
    assert_eq!(listed(&app), own);

    choose(&mut app, "One", "Remove from this playlist");
    let own = listed(&app);
    assert_eq!(own.len(), 2);
    app.click("Rename");
    assert_eq!(app.field("Playlist name"), "Warm up");
    app.write("Playlist name", " late");
    app.click("Save name");
    assert_eq!(app.source(), "Warm up late (2)");
    new_playlist(&mut app, "  ", "Create empty");
    drop(app);

    let mut app = TestApp::start_with_library(&serato.places());
    assert_eq!(app.source(), "Playlist (0)");
    app.click("Warm up late (2)");
    assert_eq!(listed(&app), own);
    app.resize(MIN_WINDOW_SIZE);
    app.assert_everything_fits();
    app.resize(WINDOW_SIZE);
    app.click("Delete");
    assert!(app.shows("Delete Warm up late?"));
    app.click("Yes, delete it");
    assert!(!app.shows("Warm up late (2)"));
    drop(app);
    let app = TestApp::start_with_library(&serato.places());
    assert!(!app.shows("Warm up") && app.shows("Playlist (0)"));
}

/// NGT-8
#[test]
fn a_source_is_copied_to_a_playlist() {
    let (serato, files) = library();
    let mut app = TestApp::start_with_library(&serato.places());
    app.click("Party (2)");
    new_playlist(&mut app, "From Serato", "With the 2 tracks listed");
    assert_eq!(app.source(), "From Serato (2)");
    assert_eq!(listed(&app), ["Four", "Two"]);

    app.add_folder(files[0].parent());
    new_playlist(&mut app, "From a folder", "With the 1 tracks listed");
    assert_eq!(app.source(), "From a folder (1)");
    let folder = files[0].parent().unwrap().file_name().unwrap();
    app.click(&format!("Folder {} (1)", folder.to_str().unwrap()));
    app.click("Remove folder");
    assert!(app.shows("From a folder (1)"));
}

/// NGT-13
#[test]
fn a_crate_says_why_it_cannot_be_reordered() {
    let (serato, _files) = library();
    let mut app = TestApp::start_with_library(&serato.places());
    let notice = "Serato crate: to reorder it, make a playlist";
    let drag = |app: &mut TestApp, from: &str, to: &str| {
        let [from, to] = [from, to].map(|title| app.around(&row(title), 0.0, 0.0));
        app.mouse_down(from);
        app.move_mouse(from + (to - from) / 4.0);
        app.move_mouse(to);
        app.update();
        let is_told = app.draws(notice);
        app.mouse_up(to);
        app.update();
        is_told
    };
    app.click("Party (2)");
    assert!(drag(&mut app, "Four", "Two"));
    assert_eq!(listed(&app), ["Four", "Two"]);
    assert!(!app.draws(notice));
    // The whole library is not a list that somebody has put in order.
    app.click("Serato library (5)");
    assert!(!drag(&mut app, "One", "Three"));
    // In a playlist there is nothing to explain: the track moves.
    app.click("Party (2)");
    new_playlist(&mut app, "Mine", "With the 2 tracks listed");
    assert!(!drag(&mut app, "Two", "Four"));
}

/// NGT-8
#[test]
fn a_past_night_is_copied_to_a_playlist() {
    let (serato, _files) = library();
    let mut app = TestApp::start_with_library(&serato.places());
    play(&mut app, "Five");
    play(&mut app, "One");
    app.click("History (2)");
    app.click("New night");
    app.click("Yes, begin");
    app.click("Night 2026-12-28 21:00 (2)");
    new_playlist(&mut app, "Again", "With the 2 tracks listed");
    assert_eq!(app.source(), "Again (2)");
    assert_eq!(listed(&app), ["Five", "One"]);
}

/// Tracks whose BPM and key Serato knows, and one that looped finds to be at 120 BPM in 8A.
pub fn library_with_keys() -> (FakeSerato, AudioFile) {
    let serato = FakeSerato::new();
    let beat = song(120.0, 0.0);
    let wave = |channel, time| beat(channel, time) * 0.5 + chords(9, true, 0.5, time);
    let playing = Sound::new(22_050, 1, 40.0, wave).write_wav("playing.wav");
    for (title, bpm, key) in [
        ("Same", Some(120.0), Some("8A")),
        ("Fast enough", Some(127.0), Some("9A")),
        ("Too fast", Some(130.0), Some("8A")),
        ("Half", Some(61.0), Some("8B")),
        ("Double", Some(236.0), Some("7A")),
        ("Wrong key", Some(120.0), Some("2B")),
        ("No key", Some(120.0), None),
        ("No BPM", None, Some("8A")),
    ] {
        let song = Song {
            title,
            artist: "Zoe",
            bpm,
            key,
            ..Default::default()
        };
        serato.add(&serato.folder.join(format!("{title}.mp3")), song);
    }
    (serato, playing)
}

/// NGT-9
#[test]
fn matches_are_found() {
    let (serato, playing) = library_with_keys();
    let mut app = TestApp::start_with_library(&serato.places());
    app.load_with_beats("A", &playing);
    assert!(app.shows("8A Am") && app.shows("(120.00)"));
    app.click("Key lock A");
    app.click("Range 16% A");
    app.click("Play A");
    app.click("Matches");
    let all = ["Same", "Fast enough", "Half", "Double"];
    let titles = |app: &TestApp| -> Vec<String> {
        let title = |title: String| title.replace("(file not found) ", "");
        listed(app).into_iter().map(title).collect()
    };
    assert_eq!(titles(&app), all);
    assert!(app.shows("2 without BPM or key") && app.shows("4 tracks"));
    app.search("double");
    assert_eq!(titles(&app), ["Double"]);
    app.search("");

    // Faster, about 128 BPM: the list waits for the fader to stand still.
    app.drag("Tempo A", 0.3);
    assert!((6.0..7.5).contains(&app.tempo("A")));
    assert_eq!(titles(&app), all);
    app.wait_seconds(2);
    assert_eq!(titles(&app), ["Fast enough", "Too fast", "Half"]);

    app.click("Matches");
    assert_eq!(app.listed().len(), 8);
}

/// NGT-10
#[test]
fn matches_need_a_playing_deck() {
    let (serato, playing) = library_with_keys();
    let noise = Sound::new(22_050, 1, 20.0, |_, time| sine(300.0, 0.3, time));
    let noise = noise.write_wav("tone.wav");
    let mut app = TestApp::start_with_library(&serato.places());
    app.click("Matches");
    assert!(app.shows("Matches needs a deck that is playing"));
    assert_eq!(app.listed().len(), 8);
    app.load_with_beats("B", &noise);
    app.click("Play B");
    assert!(app.shows("Matches needs the BPM of deck B"));
    assert_eq!(app.listed().len(), 8);
    // The last one started counts, and it is followed at once.
    app.load_with_beats("A", &playing);
    app.click("Play A");
    assert_eq!(app.listed().len(), 4);
    app.click("Pause A");
    app.listen_for(0.1);
    app.update();
    assert_eq!(app.listed().len(), 8);
}

/// NGT-11
#[test]
fn serato_files_stay_as_they_were() {
    let (serato, _files) = library();
    let state = || {
        let files = fs::read_dir(serato.places().serato).unwrap();
        let mut files: Vec<_> = files
            .map(|file| {
                let path = file.unwrap().path();
                let modified = fs::metadata(&path).unwrap().modified().unwrap();
                (path.clone(), fs::read(path).unwrap(), modified)
            })
            .collect();
        files.sort();
        files
    };
    let before = state();
    let mut app = TestApp::start_with_library(&serato.places());
    choose(&mut app, "Two", "Add to Up next");
    app.click("Party (2)");
    new_playlist(&mut app, "Mine", "With the 2 tracks listed");
    choose(&mut app, "Four", "Remove from this playlist");
    app.click("Delete");
    app.click("Yes, delete it");
    app.click("Serato library (5)");
    play(&mut app, "One");
    app.click("Matches");
    app.click("Refresh library");
    app.wait_for_library();
    // What belongs to looped is still there.
    assert!(app.shows("Up next (1)") && app.shows("History (1)"));
    drop(app);
    assert!(before == state());
}
