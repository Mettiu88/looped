//! Acceptance criteria in `docs/features/library.md`.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use looped::library::Places;
use rusqlite::{Connection, params};

use crate::files::{AudioFile, fixture, new_path, tone_file};
use crate::support::{CONSOLE, TestApp, peak};

/// The part of Serato's database that looped reads.
const SCHEMA: &str = "
    CREATE TABLE space (id INTEGER PRIMARY KEY, name TEXT);
    CREATE TABLE connection (location_id INTEGER PRIMARY KEY, database_uri TEXT);
    CREATE TABLE asset (id INTEGER PRIMARY KEY, location_id INTEGER, portable_id TEXT,
        type TEXT, name TEXT, artist TEXT, album TEXT, genre TEXT, bpm REAL,
        key TEXT, is_missing INTEGER, year TEXT, comments TEXT, time_added INTEGER,
        length_ms INTEGER, length_sec INTEGER, dj_play_count INTEGER);
    CREATE TABLE container (id INTEGER PRIMARY KEY, parent_id INTEGER, name TEXT,
        type INTEGER, list_order INTEGER, space_id INTEGER);
    CREATE TABLE location_container (id INTEGER PRIMARY KEY, container_id INTEGER,
        location_id INTEGER);
    CREATE TABLE container_asset (id INTEGER PRIMARY KEY, asset_id INTEGER,
        location_container_id INTEGER, list_order INTEGER);
    INSERT INTO space VALUES (4, 'Prepare'), (5, 'Serato Library');
    INSERT INTO container VALUES (0, NULL, 'root', 0, 0, NULL),
        (5, 0, 'Serato Library root', 0, 5, 5), (14, 4, 'Prepare', 1, 1, 4);";

/// A folder with a library of Serato, and room for the data of looped.
pub struct FakeSerato {
    // Closed before its folder is deleted: fields are dropped in this order.
    database: Connection,
    pub folder: AudioFile,
}

#[derive(Clone, Copy, Default)]
pub struct Song<'a> {
    pub title: &'a str,
    pub artist: &'a str,
    pub album: &'a str,
    pub genre: &'a str,
    pub bpm: Option<f64>,
    pub key: Option<&'a str>,
    pub year: &'a str,
    pub comment: &'a str,
    /// In seconds since 1970. 0 if it is not known.
    pub added: i64,
    pub seconds: Option<i64>,
    pub plays: Option<i64>,
}

impl FakeSerato {
    pub fn new() -> Self {
        let folder = new_path("library");
        fs::create_dir_all(folder.join("serato")).unwrap();
        let database = Connection::open(folder.join("serato/master.sqlite")).unwrap();
        // Whoever tries to open the original, and not a copy, finds it locked.
        database
            .pragma_update(None, "locking_mode", "exclusive")
            .unwrap();
        // As Serato does: the last changes stay in a second file.
        database.pragma_update(None, "journal_mode", "wal").unwrap();
        database.execute_batch(SCHEMA).unwrap();
        let drive = folder.ancestors().last().unwrap().display().to_string();
        let uri = format!(
            "{}/_Serato_/Library/location.sqlite",
            drive.trim_end_matches(['/', '\\'])
        );
        let insert = "INSERT INTO connection VALUES (1, ?)";
        database.execute(insert, [uri]).unwrap();
        Self { folder, database }
    }

    pub fn places(&self) -> Places {
        Places {
            serato: self.folder.join("serato"),
            data: self.folder.join("looped"),
        }
    }

    /// Returns the number of the track.
    pub fn add(&self, file: &Path, song: Song) -> i64 {
        let relative: PathBuf = file
            .components()
            .skip_while(|c| !matches!(c, std::path::Component::Normal(_)))
            .collect();
        let relative = relative.display().to_string().replace('\\', "/");
        let insert = "INSERT INTO asset (location_id, portable_id, type, name, artist, album, genre, bpm, key, is_missing,
                year, comments, time_added, length_sec, dj_play_count)
            VALUES (1, ?, 'audio', ?, ?, ?, ?, ?, ?, 1, ?, ?, ?, ?, ?)";
        let values = params![
            relative,
            song.title,
            song.artist,
            song.album,
            song.genre,
            song.bpm,
            song.key,
            song.year,
            song.comment,
            song.added,
            song.seconds,
            song.plays
        ];
        self.database.execute(insert, values).unwrap();
        self.database.last_insert_rowid()
    }

    /// How many times Serato says that a file was played.
    pub fn set_plays(&self, file: &Path, plays: i64) {
        let name = file.file_name().unwrap().to_string_lossy();
        let folder = file
            .parent()
            .unwrap()
            .file_name()
            .unwrap()
            .to_string_lossy();
        let change = "UPDATE asset SET dj_play_count = ?1 WHERE portable_id LIKE '%' || ?2";
        let end = format!("{folder}/{name}");
        let changed = self.database.execute(change, params![plays, end]).unwrap();
        assert_eq!(changed, 1);
    }

    /// Many tracks, each with its file and its number.
    pub fn add_all<'a>(&self, tracks: impl Iterator<Item = (&'a Path, usize)>) {
        self.database.execute_batch("BEGIN").unwrap();
        for (file, number) in tracks {
            let title = format!("Track {number}");
            let song = Song {
                title: &title,
                ..Default::default()
            };
            self.add(file, song);
        }
        self.database.execute_batch("COMMIT").unwrap();
    }

    /// As if this version of Serato did not have them.
    pub fn forget_columns(&self, names: &[&str]) {
        for name in names {
            let change = format!("ALTER TABLE asset DROP COLUMN {name}");
            self.database.execute(&change, []).unwrap();
        }
    }

    pub fn add_crate(&self, number: i64, name: &str, inside: i64, tracks: &[i64]) {
        let insert = "INSERT INTO container VALUES (?1, ?2, ?3, 1, ?1, 5)";
        self.database
            .execute(insert, params![number, inside, name])
            .unwrap();
        let insert = "INSERT INTO location_container VALUES (?1, ?1, 1)";
        self.database.execute(insert, [number]).unwrap();
        for (order, track) in tracks.iter().enumerate() {
            let insert = "INSERT INTO container_asset (asset_id, location_container_id, list_order) VALUES (?, ?, ?)";
            self.database
                .execute(insert, params![track, number, order as i64])
                .unwrap();
        }
    }
}

/// Three real tracks, and one whose file is not there.
fn small_library() -> (FakeSerato, [AudioFile; 3]) {
    let serato = FakeSerato::new();
    let files = [tone_file(220.0), tone_file(330.0), fixture("tone.mp3")];
    let songs = [
        Song {
            title: "Perché no",
            artist: "Zoe",
            album: "First",
            genre: "House",
            bpm: Some(124.0),
            ..Default::default()
        },
        Song {
            title: "Another day",
            artist: "Élan",
            album: "Second",
            genre: "Techno",
            ..Default::default()
        },
        Song {
            artist: "bob",
            bpm: Some(99.5),
            ..Default::default()
        },
    ];
    let mut tracks: Vec<_> = files
        .iter()
        .zip(songs)
        .map(|(file, song)| serato.add(file, song))
        .collect();
    let gone = Song {
        title: "Gone",
        artist: "Nobody",
        ..Default::default()
    };
    tracks.push(serato.add(&serato.folder.join("gone.mp3"), gone));
    serato.add_crate(20, "Party", 5, &[tracks[2], tracks[0]]);
    serato.add_crate(21, "Late", 20, &[tracks[1]]);
    (serato, files)
}

const ALL: [&str; 4] = [
    "Perché no, Zoe",
    "Another day, Élan",
    "tone.mp3, bob",
    "Gone, Nobody",
];

/// LIB-1
#[test]
fn the_serato_library_is_listed() {
    let (serato, _files) = small_library();
    // A video, and a list that is not a crate.
    let insert = "INSERT INTO asset (location_id, portable_id, type, name) VALUES (1, 'a.avi', 'video', 'Film')";
    serato.database.execute(insert, []).unwrap();
    let mut app = TestApp::start_with_library(&serato.places());
    assert_eq!(app.source(), "Serato library (4)");
    assert!(app.shows("4 tracks") && !app.shows("Prepare"));
    assert_eq!(app.listed(), ALL);

    app.click("Party (2)");
    assert_eq!(app.listed(), [ALL[2], ALL[0]]);
    app.click("Party / Late (1)");
    assert_eq!(app.listed(), [ALL[1]]);

    // What changes in Serato arrives with Refresh, and the crate stays open.
    serato.add_crate(22, "New", 5, &[1]);
    app.click("Refresh library");
    app.wait_for_library();
    assert!(app.shows("New (1)"));
    assert_eq!(app.source(), "Party / Late (1)");
}

/// LIB-2
#[test]
fn serato_files_are_not_touched() {
    let (serato, _files) = small_library();
    let state = || {
        let mut files = Vec::new();
        for file in fs::read_dir(serato.folder.join("serato")).unwrap() {
            let path = file.unwrap().path();
            let modified = fs::metadata(&path).unwrap().modified().unwrap();
            files.push((path.clone(), fs::read(path).unwrap(), modified));
        }
        files.sort();
        files
    };
    let before = state();
    assert_eq!(before.len(), 2);
    let mut app = TestApp::start_with_library(&serato.places());
    app.click("Party (2)");
    app.click(ALL[0]);
    app.click("Load A");
    app.wait_for_loading();
    app.click("Refresh library");
    app.wait_for_library();
    assert!(app.shows("Party (2)"));
    drop(app);
    assert!(before == state());
}

/// LIB-1
#[test]
fn refreshing_many_times_in_a_row_does_no_harm() {
    let (serato, _files) = small_library();
    let mut app = TestApp::start_with_library(&serato.places());
    for pause in 0..40 {
        app.click("Refresh library");
        app.click("Refresh library");
        std::thread::sleep(Duration::from_millis(pause % 4));
        app.wait_for_library();
        assert!(app.shows("Party (2)"), "after {pause}");
    }
}

/// LIB-3
#[test]
fn folders_are_listed_and_remembered() {
    let serato = FakeSerato::new();
    let music = serato.folder.join("My music");
    fs::create_dir_all(music.join("b/deep")).unwrap();
    fs::copy(&*fixture("tone.mp3"), music.join("b/deep/song.mp3")).unwrap();
    fs::copy(&*fixture("tone.flac"), music.join("a.flac")).unwrap();
    fs::write(music.join("cover.jpg"), b"not music").unwrap();
    fs::write(music.join("broken.wav"), b"not music").unwrap();
    let expected = ["a.flac, ", "broken.wav, ", "Two tones, Looped tests"];

    let mut app = TestApp::start_with_library(&serato.places());
    app.add_folder(Some(&music));
    assert_eq!(app.source(), "Folder My music (3)");
    assert_eq!(app.listed(), expected);
    // A crate with the same name is something else.
    serato.add_crate(20, "My music", 5, &[]);
    app.click("Refresh library");
    app.wait_for_library();
    assert!(app.shows("My music (0)"));
    assert_eq!(app.source(), "Folder My music (3)");
    // A second time it is not added again.
    app.add_folder(Some(&music));
    app.search("looped");
    assert_eq!(app.listed(), [expected[2]]);
    drop(app);

    let mut app = TestApp::start_with_library(&serato.places());
    app.click("Folder My music (3)");
    assert_eq!(app.listed(), expected);
    app.click("Remove folder");
    assert!(!app.shows("Folder My music"));
    drop(app);
    let app = TestApp::start_with_library(&serato.places());
    assert!(!app.shows("Folder My music"));
    assert!(music.join("a.flac").exists());
}

/// LIB-4
#[test]
fn the_search_finds_tracks() {
    let (serato, _files) = small_library();
    let mut app = TestApp::start_with_library(&serato.places());
    for (search, found) in [
        ("PERCHE", vec![ALL[0]]),
        ("elan another", vec![ALL[1]]),
        ("no", vec![ALL[0], ALL[1], ALL[3]]),
        ("second", vec![ALL[1]]),
        ("  house   zoe ", vec![ALL[0]]),
        ("330", vec![ALL[1]]),
        ("house techno", vec![]),
        ("", ALL.to_vec()),
    ] {
        app.search(search);
        let mut listed = app.listed();
        if search == "no" {
            // "Another" and "Nobody", too.
            assert!(app.shows("3 tracks"));
        }
        listed.sort();
        let mut found = found;
        found.sort();
        assert_eq!(listed, found, "{search}");
    }
    // Only in the chosen source.
    app.click("Party (2)");
    app.search("another");
    assert!(app.listed().is_empty() && app.shows("0 tracks"));
}

/// LIB-5
#[test]
fn columns_sort_the_tracks() {
    let (serato, _files) = small_library();
    let mut app = TestApp::start_with_library(&serato.places());
    let expect = |app: &TestApp, order: [usize; 4]| {
        assert_eq!(app.listed(), order.map(|index| ALL[index]));
    };
    app.click("Artist");
    expect(&app, [2, 1, 3, 0]);
    app.click("Artist A-Z");
    expect(&app, [0, 3, 1, 2]);
    app.click("Title");
    expect(&app, [1, 3, 0, 2]);
    // Without a value they stay at the end.
    app.click("BPM");
    expect(&app, [2, 0, 1, 3]);
    app.click("BPM A-Z");
    expect(&app, [0, 2, 1, 3]);
    app.click("Genre");
    expect(&app, [0, 1, 2, 3]);
    app.choose_columns(&["Album"]);
    app.click("Album");
    expect(&app, [0, 1, 2, 3]);
}

/// LIB-6
#[test]
fn the_selected_track_is_loaded() {
    let (serato, _files) = small_library();
    let mut app = TestApp::start_with_library(&serato.places());
    assert!(!app.is_enabled("Load A") && !app.is_enabled("Load B"));
    app.click(ALL[0]);
    assert_eq!(app.selected().as_deref(), Some(ALL[0]));
    app.click("Load B");
    app.wait_for_loading();
    assert!(app.is_enabled("Play B") && !app.is_enabled("Play A"));
    assert!(app.shows("tone 220 Hz.wav"));

    app.drag_track(ALL[2], 0.2, "Deck A");
    app.wait_for_loading();
    assert!(app.is_enabled("Play A") && app.shows("Two tones"));
    app.drag_track(ALL[1], 0.8, "Deck B");
    app.wait_for_loading();
    assert!(app.shows("tone 330 Hz.wav") && !app.shows("tone 220 Hz.wav"));

    // Let go inside the library: nothing happens.
    app.drag_track(ALL[0], 0.2, ALL[1]);
    app.wait_for_loading();
    assert!(app.shows("Two tones"));
}

/// LIB-7
#[test]
fn the_console_browses_and_loads() {
    const PRESS: [u8; 3] = [0x9F, 0x07, 0x7F];
    let turn = |steps: i8| [0xBF, 0x00, steps as u8 & 0x7F];
    let (serato, _files) = small_library();
    let mut app = TestApp::start_with_library(&serato.places());
    app.console(&[turn(1)]);
    assert_eq!(app.selected().as_deref(), Some(ALL[0]));
    app.console(&[turn(1)]);
    app.console(&[turn(1)]);
    assert_eq!(app.selected().as_deref(), Some(ALL[2]));
    app.console(&[turn(-1)]);
    assert_eq!(app.selected().as_deref(), Some(ALL[1]));
    app.console(&[[0x9F, 0x02, 0x7F], [0x8F, 0x02, 0x00]]);
    app.wait_for_loading();
    assert!(app.is_enabled("Play A") && app.shows("tone 330 Hz.wav"));

    // To the crates and back.
    app.console(&[PRESS]);
    app.console(&[turn(1)]);
    assert_eq!(app.source(), "Party (2)");
    app.console(&[PRESS]);
    assert_eq!(app.selected().as_deref(), Some(ALL[2]));
    app.console(&[[0x9F, 0x03, 0x7F]]);
    app.wait_for_loading();
    assert!(app.is_enabled("Play B") && app.shows("Two tones"));

    // Beyond the ends nothing happens.
    app.console(&[turn(-9)]);
    assert_eq!(app.selected().as_deref(), Some(ALL[2]));
    app.console(&[turn(9)]);
    assert_eq!(app.selected().as_deref(), Some(ALL[0]));
}

/// LIB-7
#[test]
fn the_list_does_not_bounce_near_its_end() {
    let serato = FakeSerato::new();
    let titles: Vec<_> = (0..100)
        .map(|number| format!("Track {number:02}"))
        .collect();
    for title in &titles {
        let song = Song {
            title,
            ..Song::default()
        };
        serato.add(&serato.folder.join(format!("{title}.mp3")), song);
    }
    let mut app = TestApp::start_with_library(&serato.places());
    for step in 0..130 {
        // To the end, and up again.
        let steps = if step < 100 { 0x01 } else { 0x7F };
        app.send_from_console(&[&[0xBF, 0x00, steps]]);
        app.play_along(1.0 / 60.0);
        let (at_once, selected) = (app.listed(), app.selected());
        assert!(selected.is_some(), "step {step}");
        app.wait_seconds(1);
        assert_eq!(app.listed(), at_once, "step {step}");
    }
}

/// LIB-8
#[test]
fn missing_files_are_not_loaded() {
    let (serato, _files) = small_library();
    let mut app = TestApp::start_with_library(&serato.places());
    app.click(ALL[3]);
    assert_eq!(app.selected().as_deref(), Some(ALL[3]));
    assert!(!app.is_enabled("Load A"));
    app.drag_track(ALL[3], 0.2, "Deck A");
    assert!(!app.is_loading());
    app.console(&[[0x9F, 0x02, 0x7F]]);
    assert!(app.shows("Cannot load Gone: file not found") && !app.is_enabled("Play A"));
}

/// LIB-9
#[test]
fn looped_works_without_serato() {
    let mut app = TestApp::start(&[CONSOLE]);
    app.wait_for_library();
    assert!(!app.shows("Serato library"));
    app.load("A", &tone_file(220.0));
    assert!(app.is_enabled("Play A"));

    let serato = FakeSerato::new();
    let FakeSerato { folder, database } = serato;
    drop(database);
    fs::write(folder.join("serato/master.sqlite"), [7; 5_000]).unwrap();
    let places = Places {
        serato: folder.join("serato"),
        data: folder.join("looped"),
    };
    let mut app = TestApp::start_with_library(&places);
    assert!(app.shows("Cannot read the Serato library: "));
    app.add_folder(Some(fixture("tone.mp3").parent().unwrap()));
    assert!(!app.listed().is_empty());
}

/// LIB-10
#[test]
fn a_large_library_stays_fast() {
    let serato = FakeSerato::new();
    serato.database.execute_batch("BEGIN").unwrap();
    for number in 0..10_000 {
        let (title, artist) = (
            format!("Track {number}"),
            format!("Artist {}", number % 700),
        );
        let song = Song {
            title: &title,
            artist: &artist,
            album: "Album",
            genre: "House",
            ..Default::default()
        };
        serato.add(&serato.folder.join(format!("{number}.mp3")), song);
    }
    serato.database.execute_batch("COMMIT").unwrap();

    let mut app = TestApp::start_with_console(&[]);
    app.load("A", &tone_file(220.0));
    drop(app);
    let mut app = TestApp::start_with_library(&serato.places());
    assert!(app.shows("10000 tracks"));
    app.load("A", &tone_file(220.0));
    app.click("Play A");
    app.click("Artist");
    app.click("Refresh library");
    let (start, mut longest, mut heard) = (Instant::now(), Duration::ZERO, Vec::new());
    for step in 0..120 {
        let frame = Instant::now();
        app.send_from_console(&[&[0xBF, 0x00, 1]]);
        if step % 20 == 0 {
            app.search(&format!("track {}", step / 20));
        }
        heard.extend(app.play_along(1.0 / 60.0));
        longest = longest.max(frame.elapsed());
    }
    // Far from the limits of a screen, to leave room for a busy computer.
    assert!(
        start.elapsed() < Duration::from_secs(4),
        "{:?}",
        start.elapsed()
    );
    assert!(longest < Duration::from_millis(250), "{longest:?}");
    assert!(heard[2_000..].chunks(441).all(|block| peak(block) > 0.05));

    // A slow turn goes one by one, a fast one goes far.
    let places = Places {
        // In the order of Serato, not in the one of before.
        data: serato.folder.join("elsewhere"),
        ..serato.places()
    };
    let mut app = TestApp::start_with_library(&places);
    let row = |app: &TestApp| -> usize {
        let selected = app.selected().expect("out of sight");
        let number = selected.split([' ', ',']).nth(1).unwrap();
        number.parse().unwrap()
    };
    for expected in 0..30 {
        app.console(&[[0xBF, 0x00, 1]]);
        assert_eq!(row(&app), expected);
    }
    app.wait_seconds(1);
    app.console(&[[0xBF, 0x00, 1]; 100]);
    assert!((500..1_600).contains(&row(&app)), "{}", row(&app));
}

/// LIB-7
#[test]
fn loading_without_a_selection_says_why() {
    let (serato, _files) = small_library();
    let mut app = TestApp::start_with_library(&serato.places());
    // The browse knob is pressed, turned to a crate, and not pressed again.
    app.console(&[[0x9F, 0x07, 0x7F]]);
    app.console(&[[0xBF, 0x00, 1]]);
    assert_eq!(app.source(), "Party (2)");
    assert_eq!(app.selected(), None);
    app.console(&[[0x9F, 0x02, 0x7F]]);
    assert!(app.shows("Select a track in the library first") && !app.is_loading());

    app.console(&[[0x9F, 0x07, 0x7F]]);
    app.console(&[[0x9F, 0x02, 0x7F]]);
    app.wait_for_loading();
    assert!(app.is_enabled("Play A") && app.shows("Two tones"));
    assert!(!app.shows("Select a track in the library first"));
}
