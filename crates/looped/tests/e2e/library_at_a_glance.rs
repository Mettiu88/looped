//! Acceptance criteria in `docs/features/library-at-a-glance.md`.

use std::fs::{self, File};
use std::path::Path;
use std::time::{Duration, Instant, SystemTime};

use eframe::egui::{Color32, Key, vec2};
use image::ImageFormat::{Jpeg, Png};
use looped::app::MIN_WINDOW_SIZE;
use looped::library::Places;
use looped::waveform_view::COLOURS;
use rusqlite::Connection;

use crate::files::{
    AudioFile, fixture, mp3_with_cover, mp3_with_tags, new_path, picture, song_file, tone_file,
};
use crate::library::{FakeSerato, Song};
use crate::night;
use crate::support::{CONSOLE, TestApp, pass_minutes, peak};

/// Wide enough for the panel of the track.
const WIDE: [f32; 2] = [1_400.0, 1_080.0];

/// The columns that can be hidden.
const COLUMNS: [&str; 10] = [
    "Artist",
    "Album",
    "Genre",
    "Length",
    "Rating",
    "Year",
    "Comment",
    "Plays",
    "Last played",
    "Added",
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
    assert_eq!(headings(&app), ["Artist", "Genre", "Length", "Rating"]);
    assert!(!app.shows("One is of 1999"));

    app.choose_columns(&["Year", "Added", "Genre"]);
    let chosen = ["Artist", "Length", "Rating", "Year", "Added"];
    assert_eq!(headings(&app), chosen);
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
    assert_eq!(headings(&app), chosen);
    assert_eq!(left_edge(&app, "Artist"), artist);
    assert_eq!(order(&app), "Two Three One");
    app.right_click("Key");
    app.click("Usual columns");
    assert_eq!(headings(&app), ["Artist", "Genre", "Length", "Rating"]);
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
        plays: Some(1_234),
    };
    serato.add(&file, song);
    let mut app = TestApp::start_with_library(&serato.places());
    app.choose_columns(&["Album", "Year", "Comment", "Plays", "Last played", "Added"]);
    // Under 1,400 there is no panel, which leaves more room to the columns.
    let with_panel = &[2_100.0, 1_920.0, 1_500.0, WIDE[0]][..];
    let without = &[2_100.0, 1_920.0, 1_500.0, 1_300.0, MIN_WINDOW_SIZE[0]][..];
    for widths in [with_panel, without] {
        let mut before = COLUMNS.len();
        for width in widths {
            app.resize([*width, 940.0]);
            app.assert_everything_fits();
            let shown = headings(&app);
            assert!(shown.len() <= before, "{shown:?}");
            assert!(app.shows("Artist") && app.shows("BPM") && app.shows("Key"));
            before = shown.len();
        }
        assert!(before < COLUMNS.len() && !headings(&app).contains(&"Comment"));
        app.resize([2_100.0, 940.0]);
        assert_eq!(headings(&app), COLUMNS);
        app.click("Track panel");
    }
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
    app.choose_columns(&["Year", "Added", "Genre"]);
    app.wait_until("Tagged is of 1999");
    assert!(app.shows("Tagged was added on 2023-11-15"));
}

/// GLA-4
#[test]
fn covers_are_shown() {
    let serato = FakeSerato::new();
    let whole = picture([200, 30, 30], 700, Png);
    let covers = [
        ("Png", &whole[..]),
        ("Jpeg", &picture([30, 200, 30], 300, Jpeg)),
        ("Broken", &whole[..whole.len() / 2]),
        ("Nonsense", b"nothing to see"),
    ];
    let mut files: Vec<_> = covers
        .iter()
        .map(|(title, cover)| (*title, mp3_with_cover(title, cover)))
        .collect();
    files.push(("Without", tone_file(220.0)));
    for (title, file) in &files {
        let song = Song {
            title,
            ..Default::default()
        };
        serato.add(file, song);
    }
    let mut app = TestApp::start_with_library(&serato.places());
    app.resize(WIDE);
    app.wait_until("Cover of Png");
    app.wait_until("Cover of Jpeg");
    for (title, file) in &files {
        let has_cover = ["Png", "Jpeg"].contains(title);
        app.click(&format!("{title}, "));
        app.load("A", file);
        if has_cover {
            app.wait_until(&format!("Large cover of {title}"));
            app.wait_until("Cover on deck A");
        } else {
            // Long enough to read it, if it were there.
            for _ in 0..20 {
                std::thread::sleep(Duration::from_millis(5));
                app.update();
            }
            assert!(!app.shows(&format!("Cover of {title}")), "{title}");
            assert!(!app.shows("Large cover") && !app.shows("Cover on deck"));
        }
        assert!(app.is_enabled("Play A"), "{title}");
    }
    app.load("A", &files[0].1);
    app.load("B", &files[1].1);
    for text in [
        "Cover of Png",
        "Cover of Jpeg",
        "Cover on deck A",
        "Cover on deck B",
    ] {
        app.wait_until(text);
    }
    // Without the column they are still on the deck.
    app.choose_columns(&["Cover"]);
    assert!(!app.shows("Cover of Png"));
    app.load("B", &files[1].1);
    app.load("A", &files[0].1);
    app.wait_until("Cover on deck A");
    app.wait_until("Cover on deck B");
}

/// GLA-5
#[test]
fn waves_are_drawn() {
    let folder = new_path("data");
    let places = Places {
        serato: folder.join("serato"),
        data: folder.join("looped"),
    };
    let songs = folder.join("songs");
    fs::create_dir_all(&songs).unwrap();
    let song = song_file(44_100, 120.0, 0.25);
    for name in ["one", "two"] {
        fs::copy(&*song, songs.join(format!("{name}.wav"))).unwrap();
    }
    let mut app = TestApp::open(&[CONSOLE], &places, None);
    app.add_folder(Some(&songs));
    assert!(!app.shows("Wave of"));
    app.load_with_beats("A", &songs.join("one.wav"));
    assert!(app.shows("Wave of one.wav") && !app.shows("Wave of two.wav"));
    let colours = app.colours("Wave of one.wav");
    assert!(COLOURS.iter().any(|colour| colours.contains(colour)));
    app.click("Analyse");
    app.wait_until("Wave of two.wav");
    app.wait_while("Analysing ");
    app.click("Grid A");
    app.click("Halve BPM A");
    assert!(app.shows("(60.00)"));
    app.click("Load A");
    drop(app);

    // They are found again, without the decks.
    let database = Connection::open(places.data.join("looped.sqlite")).unwrap();
    let no_decks = "DELETE FROM settings";
    database.execute(no_decks, []).unwrap();
    let app = TestApp::open(&[CONSOLE], &places, None);
    let mut app = open_folder(app);
    assert!(app.shows("Wave of one.wav") && app.shows("Wave of two.wav"));
    app.click("Analyse");
    assert!(app.shows("Nothing left to analyse"));
    drop(app);

    // As an older version had left them.
    let change = "UPDATE track SET wave = NULL";
    assert_eq!(database.execute(change, []).unwrap(), 2);
    let mut app = open_folder(TestApp::open(&[CONSOLE], &places, None));
    assert!(!app.shows("Wave of"));
    app.click("Analyse");
    app.wait_until("Wave of one.wav");
    app.wait_until("Wave of two.wav");
    app.wait_while("Analysing ");
    app.load("A", &songs.join("one.wav"));
    if !app.shows("Halve BPM A") {
        app.click("Grid A");
    }
    assert!(app.shows("(60.00)"));
}

fn open_folder(mut app: TestApp) -> TestApp {
    app.wait_for_library();
    app.click("Folder songs (2)");
    app
}

/// GLA-6
#[test]
fn the_panel_shows_the_selected_track() {
    let serato = FakeSerato::new();
    let files = [tone_file(220.0), tone_file(330.0)];
    for (title, file) in ["One", "Two"].into_iter().zip(&files) {
        let song = Song {
            title,
            artist: "Zoe",
            album: "First",
            comment: "Loud",
            year: "1999",
            bpm: Some(124.0),
            key: Some("8A"),
            ..Default::default()
        };
        serato.add(file, song);
    }
    serato.add(
        &serato.folder.join("gone.mp3"),
        Song {
            title: "Gone",
            ..Default::default()
        },
    );
    let mut app = TestApp::start_with_library(&serato.places());
    // Not in a narrower window.
    app.resize([WIDE[0] - 1.0, WIDE[1]]);
    assert!(!app.button_names().contains(&"Track panel".into()));
    assert!(!app.shows("Choose a track to see it here"));
    app.resize(WIDE);
    assert!(app.shows("Choose a track to see it here"));
    app.click("One, Zoe");
    app.wait_until("124.0 BPM  ·  8A  ·  0:20  ·  1999");
    assert!(app.shows("Selected track: One, Zoe, First, Loud"));
    // From the browse knob.
    app.console(&[[0xBF, 0x00, 1]]);
    assert!(app.shows("Selected track: Two, Zoe"));

    app.click("Load on deck B");
    app.wait_for_loading();
    assert!(app.is_enabled("Play B") && !app.is_enabled("Play A"));
    assert!(app.shows("Large wave of Two"));
    // The buttons are those of the chosen decks.
    app.click("Choose deck C");
    assert!(app.shows("Load on deck C") && !app.shows("Load on deck A"));
    app.click("Gone, ");
    assert!(!app.is_enabled("Load on deck B"));

    app.click("Two, Zoe");
    // Only whole rows, even in the lowest window.
    app.search("Zoe");
    for height in [1_080.0, 940.0, 784.0, 640.0] {
        app.resize([WIDE[0], height]);
        assert!(app.shows("Selected track: Two"), "{height}");
        app.assert_everything_fits();
        app.click("Large library");
        app.assert_everything_fits();
        app.click("Large library");
    }
    app.click("Track panel");
    assert!(!app.shows("Selected track"));
    app.assert_everything_fits();
    drop(app);
    let mut app = TestApp::start_with_library(&serato.places());
    app.resize(WIDE);
    app.click("One, Zoe");
    assert!(!app.shows("Selected track"));
    app.click("Track panel");
    assert!(app.shows("Selected track: One"));
}

/// GLA-7
#[test]
fn tracks_are_rated() {
    let (serato, _files) = night::library();
    let mut app = TestApp::start_with_library(&serato.places());
    let rate = |app: &mut TestApp, title: &str, star: &str| {
        app.right_click(&format!("{title}, Zoe"));
        app.click(star);
        // The menu is closed.
        assert!(!app.shows("Rate "));
    };
    assert!(!app.shows("star"));
    rate(&mut app, "Two", "Rate 3 stars");
    rate(&mut app, "Four", "Rate 5 stars");
    rate(&mut app, "One", "Rate 2 stars");
    rate(&mut app, "One", "Rate 1 star");
    for text in ["Two has 3 stars", "Four has 5 stars", "One has 1 star"] {
        assert!(app.shows(text), "{text}");
    }
    assert!(!app.shows("Three has") && !app.shows("One has 2"));

    // Without a rating they stay at the end in both directions.
    let order = |app: &TestApp| app.listed().join(" ").replace(", Zoe", "");
    app.click("Rating");
    assert_eq!(order(&app), "One Two Four Three Five");
    app.click("Rating A-Z");
    assert_eq!(order(&app), "Four Two One Three Five");
    // The list does not move under the hand.
    app.resize(WIDE);
    app.click("One, Zoe");
    app.click("Rate 5 stars");
    assert!(app.shows("One has 5 stars") && app.is_selected("Rate 5 stars"));
    assert_eq!(order(&app), "Four Two One Three Five");

    // The same star again.
    app.click("Four, Zoe");
    app.click("Rate 5 stars");
    assert!(!app.shows("Four has") && !app.is_selected("Rate 5 stars"));
    drop(app);

    // It belongs to the track, whatever list it is in.
    let mut app = TestApp::start_with_library(&serato.places());
    assert!(app.shows("One has 5 stars") && app.shows("Two has 3 stars"));
    assert!(!app.shows("Four has"));
    app.click("Party (2)");
    assert!(app.shows("Two has 3 stars") && !app.shows("One has"));
}

/// GLA-8
#[test]
fn plays_are_counted() {
    let (serato, files) = night::library();
    let more = tone_file(440.0);
    let song = Song {
        title: "Serato",
        artist: "Zoe",
        plays: Some(7),
        ..Default::default()
    };
    serato.add(&more, song);
    serato.set_plays(&files[0], 4);
    let mut app = TestApp::start_with_library(&serato.places());
    app.choose_columns(&["Plays", "Last played", "Genre"]);
    assert!(app.shows("One has a play count of 4"));
    assert!(app.shows("Serato has a play count of 7"));
    assert!(!app.shows("Two has a play") && !app.shows("was last played"));

    let new_night = |app: &mut TestApp| {
        app.click("New night");
        app.click("Yes, begin");
        app.click("Serato library (6)");
    };
    night::play(&mut app, "One");
    night::play(&mut app, "Two");
    // Once for each night.
    night::play(&mut app, "One");
    assert!(app.shows("One has a play count of 5"));
    assert!(app.shows("Two has a play count of 1"));
    let first = last_played(&app, "One");
    app.click("History (2)");
    new_night(&mut app);
    pass_minutes(3 * 24 * 60);
    night::play(&mut app, "One");
    assert!(app.shows("One has a play count of 6"));
    let second = last_played(&app, "One");
    assert!(second > first && last_played(&app, "Two") == first);
    app.move_mouse_over("One has a play count of 6");
    assert!(app.shows("2 in looped, 4 in Serato"));

    let order = |app: &TestApp| app.listed().join(" ").replace(", Zoe", "");
    app.click("Plays");
    assert_eq!(order(&app), "Two One Serato Three Four Five");
    app.click("Last played");
    assert_eq!(order(&app), "Two One Three Four Five Serato");
    drop(app);

    // The nights of before are counted at the start.
    let mut app = TestApp::start_with_library(&serato.places());
    assert!(app.shows("One has a play count of 6"));
    assert_eq!(last_played(&app, "One"), second);
    app.resize(WIDE);
    app.click("One, Zoe");
    app.move_mouse_over("6 plays");
    assert!(app.shows("2 in looped, 4 in Serato"));
    assert!(app.shows(&format!("Last played in looped on {second}")));

    // The night before is the last one again.
    app.right_click("One, Zoe");
    app.click("Not played");
    assert!(app.shows("One has a play count of 5"));
    assert_eq!(last_played(&app, "One"), first);
    drop(app);
    let app = TestApp::start_with_library(&serato.places());
    assert!(app.shows("One has a play count of 5"));
    assert_eq!(last_played(&app, "One"), first);
}

/// The date in the list.
fn last_played(app: &TestApp, title: &str) -> String {
    let start = format!("{title} was last played on ");
    let labels = app.labels().into_iter();
    let mut dates = labels.filter_map(|text| Some(text.strip_prefix(&start)?.to_owned()));
    dates.next().expect("no date")
}

/// GLA-10
#[test]
fn a_large_library_with_covers_stays_fast() {
    // More files than covers are kept, each one with its own.
    const FILES: usize = 1_000;
    let serato = FakeSerato::new();
    let cover = picture([200, 30, 30], 600, Jpeg);
    let first = mp3_with_cover("Song", &cover);
    let folder = first.parent().unwrap();
    let files: Vec<_> = (0..FILES)
        .map(|number| {
            let file = folder.join(format!("{number}.mp3"));
            fs::hard_link(&*first, &file).unwrap();
            file
        })
        .collect();
    serato.add_all((0..10_000).map(|number| (&*files[number % FILES], number)));
    drop(TestApp::start_with_library(&serato.places()));
    let database = Connection::open(serato.places().data.join("looped.sqlite")).unwrap();
    database.execute_batch("BEGIN").unwrap();
    let wave: Vec<u8> = (0..512 * 3).map(|index| index as u8).collect();
    for file in &files {
        let insert = "INSERT INTO track (path, wave) VALUES (?, ?)";
        let values = rusqlite::params![looped::database::key(file), wave];
        database.execute(insert, values).unwrap();
    }
    database.execute_batch("COMMIT").unwrap();
    drop(database);

    let mut app = TestApp::start_with_library(&serato.places());
    app.resize(WIDE);
    assert!(app.shows("10000 tracks"));
    app.load("A", &tone_file(220.0));
    app.click("Play A");
    app.wait_until("Cover of Track 0");
    assert!(app.shows("Wave of Track 0"));
    let (start, mut longest, mut heard) = (Instant::now(), Duration::ZERO, Vec::new());
    for _ in 0..120 {
        let frame = Instant::now();
        app.send_from_console(&[&[0xBF, 0x00, 1]]);
        heard.extend(app.play_along(1.0 / 60.0));
        longest = longest.max(frame.elapsed());
    }
    // As much as for a library without pictures.
    let elapsed = start.elapsed();
    assert!(elapsed < Duration::from_secs(4), "{elapsed:?}");
    assert!(longest < Duration::from_millis(250), "{longest:?}");
    assert!(heard[2_000..].chunks(441).all(|block| peak(block) > 0.05));
    // What is in sight at the end arrives too.
    let last = app.selected().unwrap().replace(", ", "");
    assert_ne!(last, "Track 0");
    app.wait_until(&format!("Cover of {last}"));
    app.wait_until(&format!("Large cover of {last}"));
}

/// GLA-9
#[test]
fn nothing_is_written_in_the_files() {
    let serato = FakeSerato::new();
    let folder = new_path("music");
    fs::create_dir_all(&*folder).unwrap();
    let song = folder.join("song.mp3");
    let cover = [&b"\0image/png\0\x03\0"[..], &picture([9, 9, 200], 90, Png)].concat();
    let file = mp3_with_tags(&[
        (b"TIT2", b"\0Tagged"),
        (b"TYER", b"\x001999"),
        (b"APIC", &cover),
    ]);
    fs::copy(&*file, &song).unwrap();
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
    app.resize([1_920.0, 1_080.0]);
    app.choose_columns(&["Year", "Comment", "Added"]);
    app.wait_until("Tagged is of 1999");
    app.click("Analyse");
    app.wait_while("Analysing ");
    app.wait_until("Wave of Tagged");
    app.click("Year");
    app.click("Tagged, ");
    app.click("Load A");
    app.wait_for_loading();
    app.wait_while("Looking for the beat...");
    app.wait_until("Large cover of Tagged");
    app.wait_until("Cover on deck A");
    app.click("Rate 4 stars");
    assert!(app.shows("Tagged has 4 stars"));
    app.click("Play A");
    app.sleep(31.0);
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
    app.choose_columns(&["Plays", "Last played", "Genre"]);
    assert!(app.shows("Old has a play count of 1"));
    assert!(app.shows("Old was last played on 2023-11-1"));
    app.click("Old, Zoe");
    app.click("Load A");
    app.wait_for_loading();
    assert!(app.shows("124.0 BPM"));
    let blue = Color32::from_rgb(0, 0, 255);
    assert!(app.colours("Pad 1 A").contains(&blue));
}
