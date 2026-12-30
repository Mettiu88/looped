//! Acceptance criteria in `docs/features/library-at-a-glance.md`.

use std::fs::{self, File};
use std::path::Path;
use std::time::{Duration, SystemTime};

use eframe::egui::{Color32, Key, vec2};
use looped::app::MIN_WINDOW_SIZE;
use looped::library::Places;
use rusqlite::Connection;

use crate::files::{AudioFile, fixture, mp3_with_tags, new_path, tone_file};
use crate::library::{FakeSerato, Song};
use crate::support::{CONSOLE, TestApp};

/// The columns that can be hidden.
const COLUMNS: [&str; 7] = [
    "Artist", "Album", "Genre", "Length", "Year", "Comment", "Added",
];

/// The headings that are drawn, besides those that are always there.
fn headings(app: &TestApp) -> Vec<&'static str> {
    let buttons = app.button_names();
    let mut shown = COLUMNS.to_vec();
    shown.retain(|name| buttons.iter().any(|button| button.starts_with(name)));
    shown
}

fn left_edge(app: &TestApp, heading: &str) -> f32 {
    app.around(heading, 0.75, 1.0).x
}

/// Moves the left edge of a column.
fn drag_edge(app: &mut TestApp, heading: &str, by: f32) {
    let from = app.around(heading, 0.75, 1.0) - vec2(3.0, 0.0);
    app.mouse_down(from);
    for step in 1..=5 {
        app.move_mouse(from + vec2(by * step as f32 / 5.0, 0.0));
    }
    app.mouse_up(from + vec2(by, 0.0));
    app.update();
}

fn tagged(year: &str, comment: &str) -> AudioFile {
    let numbers = b"\0engiTunNORM\0 00000A 00000B";
    let comment = [b"\0eng\0", comment.as_bytes()].concat();
    mp3_with_tags(&[
        (b"TIT2", b"\0Tagged"),
        (b"TPE1", b"\0Zoe"),
        (b"TYER", &[b"\0", year.as_bytes()].concat()),
        (b"COMM", numbers),
        (b"COMM", &comment),
    ])
}

/// GLA-1
#[test]
fn columns_are_chosen_and_remembered() {
    let serato = FakeSerato::new();
    let files = [tone_file(220.0), tone_file(330.0), tone_file(440.0)];
    let songs = [
        ("One", "1999", 86_400),
        ("Two", "", 0),
        ("Three", "1984", 1),
    ];
    for (file, (title, year, added)) in files.iter().zip(songs) {
        let song = Song {
            title,
            artist: "Zoe",
            year,
            // Around noon, so that it is the same day almost everywhere.
            added: 1_700_050_000 + added,
            ..Default::default()
        };
        serato.add(file, song);
    }
    let mut app = TestApp::start_with_library(&serato.places());
    assert_eq!(headings(&app), ["Artist", "Genre", "Length"]);
    assert!(!app.shows("One is of 1999"));

    app.choose_columns(&["Year", "Added", "Genre"]);
    assert_eq!(headings(&app), ["Artist", "Length", "Year", "Added"]);
    assert!(app.shows("One is of 1999") && !app.shows("Two is of"));
    assert!(app.shows("One was added on 2023-11-16"));
    assert!(app.shows("Two was added on 2023-11-15"));
    // Title, BPM and Key cannot be hidden.
    app.right_click("Key");
    assert_eq!((app.written("BPM"), app.written("Key")), (1, 1));
    app.press_key(Key::Escape);

    // Without a year it stays at the end in both directions.
    let order = |app: &TestApp| app.listed().join(" ").replace(", Zoe", "");
    app.click("Year");
    assert_eq!(order(&app), "Three One Two");
    app.click("Year A-Z");
    assert_eq!(order(&app), "One Three Two");
    app.click("Added");
    assert_eq!(order(&app), "Two Three One");

    let (artist, length) = (left_edge(&app, "Artist"), left_edge(&app, "Length"));
    drag_edge(&mut app, "Artist", -50.0);
    assert!((left_edge(&app, "Artist") - artist + 50.0).abs() < 1.0);
    // It takes the room of the title, not that of the others.
    assert_eq!(left_edge(&app, "Length"), length);
    // An edge is not a click: the order is the same.
    assert_eq!(order(&app), "Two Three One");
    let artist = left_edge(&app, "Artist");
    drop(app);

    let mut app = TestApp::start_with_library(&serato.places());
    assert_eq!(headings(&app), ["Artist", "Length", "Year", "Added"]);
    assert_eq!(left_edge(&app, "Artist"), artist);
    assert_eq!(order(&app), "Two Three One");
    app.right_click("Key");
    app.click("Usual columns");
    assert_eq!(headings(&app), ["Artist", "Genre", "Length"]);
}

/// GLA-2
#[test]
fn columns_give_way_in_a_narrow_window() {
    let serato = FakeSerato::new();
    let file = tone_file(220.0);
    let long = "A very long text ".repeat(8);
    let song = Song {
        title: &long,
        artist: &long,
        album: &long,
        genre: &long,
        year: "1999",
        comment: &long,
        added: 1_700_050_000,
        bpm: Some(120.0),
        key: Some("8A"),
        seconds: Some(3_700),
    };
    serato.add(&file, song);
    let mut app = TestApp::start_with_library(&serato.places());
    app.choose_columns(&["Album", "Year", "Comment", "Added"]);
    let mut before = COLUMNS.len();
    let mut fewest = before;
    for width in [1_920.0, 1_500.0, 1_300.0, MIN_WINDOW_SIZE[0]] {
        app.resize([width, 940.0]);
        app.assert_everything_fits();
        let shown = headings(&app);
        assert!(shown.len() <= before, "{shown:?}");
        assert!(app.shows("Artist") && app.shows("BPM") && app.shows("Key"));
        before = shown.len();
        fewest = fewest.min(before);
    }
    assert!(fewest < COLUMNS.len() && !headings(&app).contains(&"Comment"));
    app.resize([1_920.0, 940.0]);
    assert_eq!(headings(&app), COLUMNS);
}

/// GLA-3
#[test]
fn files_tell_their_length_year_and_comment() {
    let serato = FakeSerato::new();
    let file = tagged("1999", "Warm up only");
    let own = fixture("tone.mp3");
    serato.add(
        &file,
        Song {
            title: "Tagged",
            artist: "Zoe",
            ..Default::default()
        },
    );
    // What is written in Serato wins, and what is not a year is left out.
    serato.add(
        &own,
        Song {
            title: "Own",
            comment: "From Serato",
            year: "www.example.com",
            seconds: Some(500),
            ..Default::default()
        },
    );
    let mut app = TestApp::start_with_library(&serato.places());
    // There is room for all of them.
    app.resize([1_920.0, 940.0]);
    app.choose_columns(&["Year", "Comment", "Added"]);
    app.wait_until("Tagged is of 1999");
    // The file knows its length better.
    app.wait_until("Own lasts 0:02");
    for text in [
        "Tagged lasts 0:02",
        "Tagged has the comment Warm up only",
        "Own has the comment From Serato",
        // Serato does not say it: today, for the tests.
        "Tagged was added on 2027-01-15",
    ] {
        assert!(app.shows(text), "{text}");
    }
    assert!(!app.shows("Own is of") && !app.shows("iTunNORM"));
    app.search("warm");
    assert_eq!(app.listed(), ["Tagged, Zoe"]);
    app.search("");

    // The same in a playlist.
    app.right_click("Tagged, Zoe");
    app.click("Add to Up next");
    app.click("Up next (1)");
    assert!(app.shows("Tagged is of 1999") && app.shows("Tagged lasts 0:02"));
    drop(app);

    // As it was from the outside, so it is not opened again.
    let modified = fs::metadata(&*file).unwrap().modified().unwrap();
    replace(&file, &tagged("2001", "Warm up only"), modified);
    let mut app = TestApp::start_with_library(&serato.places());
    app.wait_seconds(2);
    std::thread::sleep(Duration::from_millis(200));
    app.update();
    assert!(app.shows("Tagged is of 1999"));
    drop(app);
    replace(&file, &file, modified + Duration::from_secs(5));
    let mut app = TestApp::start_with_library(&serato.places());
    app.wait_until("Tagged is of 2001");
}

/// Writes in a file what is in another one, and when it was changed.
fn replace(file: &Path, with: &Path, modified: SystemTime) {
    fs::write(file, fs::read(with).unwrap()).unwrap();
    let file = File::options().write(true).open(file).unwrap();
    file.set_modified(modified).unwrap();
}

/// GLA-3
#[test]
fn a_serato_without_some_columns_is_read_all_the_same() {
    let serato = FakeSerato::new();
    let file = tagged("1999", "Loud");
    let song = Song {
        title: "Tagged",
        added: 1_700_050_000,
        ..Default::default()
    };
    serato.add(&file, song);
    serato.forget_columns(&["year", "comments", "length_ms"]);
    let mut app = TestApp::start_with_library(&serato.places());
    app.choose_columns(&["Year", "Added"]);
    app.wait_until("Tagged is of 1999");
    assert!(app.shows("Tagged was added on 2023-11-15"));
}

/// GLA-9
#[test]
fn nothing_is_written_in_the_files() {
    let serato = FakeSerato::new();
    let folder = new_path("music");
    fs::create_dir_all(&*folder).unwrap();
    let song = folder.join("song.mp3");
    fs::copy(&*tagged("1999", "Loud"), &song).unwrap();
    serato.add(
        &song,
        Song {
            title: "Tagged",
            ..Default::default()
        },
    );
    let state = || {
        let mut files = Vec::new();
        for folder in [serato.places().serato, folder.to_path_buf()] {
            for file in fs::read_dir(folder).unwrap() {
                let path = file.unwrap().path();
                let modified = fs::metadata(&path).unwrap().modified().unwrap();
                files.push((path.clone(), fs::read(path).unwrap(), modified));
            }
        }
        files.sort();
        files
    };
    let before = state();
    assert_eq!(before.len(), 3);
    let mut app = TestApp::start_with_library(&serato.places());
    app.choose_columns(&["Year", "Comment", "Added"]);
    app.wait_until("Tagged is of 1999");
    app.click("Year");
    app.click("Tagged, ");
    app.click("Load A");
    app.wait_for_loading();
    app.wait_while("Looking for the beat...");
    drop(app);
    assert!(before == state());
}

/// What version 0.2.0 made, at its version 7.
const OLD_DATABASE: &str = "
    CREATE TABLE track (path TEXT PRIMARY KEY, analysed INTEGER NOT NULL DEFAULT 0,
        found_bpm REAL, found_first_beat REAL, bpm REAL, first_beat REAL,
        has_points INTEGER NOT NULL DEFAULT 0, has_key INTEGER NOT NULL DEFAULT 0,
        found_key TEXT, key TEXT, rough_bpm REAL);
    CREATE TABLE point (path TEXT NOT NULL, kind INTEGER NOT NULL, slot INTEGER NOT NULL,
        start REAL NOT NULL, end REAL, name TEXT NOT NULL, colour INTEGER NOT NULL,
        PRIMARY KEY (path, kind, slot));
    CREATE TABLE sample (slot INTEGER PRIMARY KEY, path TEXT NOT NULL, name TEXT NOT NULL,
        volume REAL NOT NULL, mode INTEGER NOT NULL);
    CREATE TABLE settings (id INTEGER PRIMARY KEY CHECK (id = 1), value TEXT NOT NULL);
    CREATE TABLE playlist (id INTEGER PRIMARY KEY, name TEXT NOT NULL);
    CREATE TABLE playlist_track (playlist INTEGER NOT NULL, place INTEGER NOT NULL,
        path TEXT NOT NULL, title TEXT NOT NULL, artist TEXT NOT NULL, album TEXT NOT NULL,
        genre TEXT NOT NULL, bpm REAL, key TEXT, PRIMARY KEY (playlist, place));
    CREATE TABLE night (id INTEGER PRIMARY KEY, ended INTEGER NOT NULL DEFAULT 0);
    CREATE TABLE played (id INTEGER PRIMARY KEY, night INTEGER NOT NULL, track TEXT NOT NULL,
        seconds INTEGER NOT NULL, time TEXT NOT NULL, path TEXT NOT NULL, title TEXT NOT NULL,
        artist TEXT NOT NULL, album TEXT NOT NULL, genre TEXT NOT NULL, bpm REAL, key TEXT);
    INSERT INTO settings VALUES (1, '(master:0.25)');
    INSERT INTO playlist VALUES (1, 'Party');
    INSERT INTO night VALUES (1, 1);
    PRAGMA user_version = 7;";

/// GLA-11
#[test]
fn the_data_of_an_older_version_stays() {
    let folder = new_path("old");
    let places = Places {
        serato: folder.join("serato"),
        data: folder.join("looped"),
    };
    fs::create_dir_all(&places.data).unwrap();
    let file = fixture("tone.mp3");
    let path = file.to_string_lossy();
    let database = Connection::open(places.data.join("looped.sqlite")).unwrap();
    database.execute_batch(OLD_DATABASE).unwrap();
    let key = looped::database::key(&file);
    for (insert, values) in [
        (
            "INSERT INTO track VALUES (?1, 1, 120, 0.1, 124, 0.1, 1, 1, '8A', '8A', NULL)",
            vec![&*key],
        ),
        (
            "INSERT INTO point VALUES (?1, 0, 0, 0.5, NULL, 'Drop', 255)",
            vec![&*key],
        ),
        (
            "INSERT INTO playlist_track VALUES (1, 0, ?1, 'Old', 'Zoe', '', '', NULL, NULL)",
            vec![&*path],
        ),
        (
            "INSERT INTO played VALUES
                (1, 1, ?1, 1700000000, '2023-11-14 22:13', ?2, 'Old', 'Zoe', '', '', NULL, NULL)",
            vec![&*key, &*path],
        ),
    ] {
        let values = rusqlite::params_from_iter(values);
        database.execute(insert, values).unwrap();
    }
    drop(database);

    let mut app = TestApp::open(&[CONSOLE], &places, None);
    app.wait_for_library();
    assert_eq!(app.knob("Master"), 0.25);
    app.click("Party (1)");
    assert_eq!(app.listed(), ["Old, Zoe"]);
    assert!(app.shows("Party (1)") && app.shows("Night 2023-11-14 22:13 (1)"));
    assert!(app.shows("Old is in 8A"));
    // And what is new works on them.
    app.wait_until("Old lasts 0:02");
    app.click("Old, Zoe");
    app.click("Load A");
    app.wait_for_loading();
    assert!(app.shows("124.0 BPM"));
    let blue = Color32::from_rgb(0, 0, 255);
    assert!(app.colours("Pad 1 A").contains(&blue));
}
