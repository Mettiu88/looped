//! Acceptance criteria in `docs/features/key-and-loudness.md`.

use std::fs;
use std::path::Path;

use looped::library::Places;
use rusqlite::Connection;

use crate::files::{AudioFile, Sound, new_path, sine, song};
use crate::library::{FakeSerato, Song};
use crate::support::{MONITOR, TestApp, peak};

/// The codes of the major and of the minor keys, from C and Cm, going up by semitones.
const MAJOR: [&str; 12] = [
    "8B C", "3B Db", "10B D", "5B Eb", "12B E", "7B F", "2B F#", "9B G", "4B Ab", "11B A", "6B Bb",
    "1B B",
];
const MINOR: [&str; 12] = [
    "5A Cm", "12A Dbm", "7A Dm", "2A Ebm", "9A Em", "4A Fm", "11A F#m", "6A Gm", "1A Abm", "8A Am",
    "3A Bbm", "10A Bm",
];

fn places(folder: &AudioFile) -> Places {
    Places {
        serato: folder.join("serato"),
        data: folder.join("looped"),
    }
}

/// Four chords in a key: twelve seconds, or more with a beat. `tonic` is in semitones from C.
pub fn chords(tonic: usize, minor: bool, level: f32, time: f64) -> f32 {
    let third = if minor { 3 } else { 4 };
    let root = [0, 5, 7, 0][(time / 1.5) as usize % 4];
    let notes = [root - 12, root, root + third, root + 7];
    let sound = notes.iter().flat_map(|note| {
        let hz = 261.626 * 2.0_f32.powf((tonic as f32 + *note as f32) / 12.0);
        [1.0, 2.0, 3.0].map(|harmonic| sine(hz * harmonic, level / harmonic / 7.4, time))
    });
    sound.sum()
}

fn music(tonic: usize, minor: bool) -> AudioFile {
    let sound = Sound::new(22_050, 1, 12.0, |_, time| chords(tonic, minor, 0.5, time));
    sound.write_wav("music.wav")
}

fn save_music(folder: &Path, name: &str, tonic: usize, minor: bool) {
    fs::copy(&*music(tonic, minor), folder.join(format!("{name}.wav"))).unwrap();
}

fn noise() -> AudioFile {
    let state = std::cell::Cell::new(1_u32);
    let sound = Sound::new(22_050, 1, 12.0, |_, _| {
        let next = state.get().wrapping_mul(1_664_525);
        state.set(next.wrapping_add(1_013_904_223));
        ((state.get() >> 8) as f32 / (1 << 24) as f32 - 0.5) * 0.5
    });
    sound.write_wav("noise.wav")
}

/// Presses Analyse and waits.
fn analyse(app: &mut TestApp) {
    app.click("Analyse");
    app.wait_while("Analysing ");
}

/// The titles, as they are listed.
/// KEY-1
#[test]
fn the_key_is_found() {
    let folder = new_path("music");
    let songs = folder.join("songs");
    fs::create_dir_all(&songs).unwrap();
    let mut expected = Vec::new();
    for tonic in 0..12 {
        for (minor, names) in [(false, MAJOR), (true, MINOR)] {
            let name = format!("{tonic} {minor}");
            save_music(&songs, &name, tonic, minor);
            expected.push((name, names[tonic]));
        }
    }
    // Tall enough to see them all.
    let mut app = TestApp::start_with_library(&places(&folder));
    app.resize([1160.0, 1700.0]);
    app.add_folder(Some(&songs));
    analyse(&mut app);
    let mut wrong = Vec::new();
    for (name, key) in &expected {
        if !app.shows(&format!("{name}.wav is in {key}")) {
            let found = [MAJOR, MINOR].concat();
            let found = found.into_iter();
            let found = found.filter(|key| app.shows(&format!("{name}.wav is in {key}")));
            wrong.push((name, key, found.collect::<Vec<_>>()));
        }
    }
    assert!(wrong.is_empty(), "{wrong:?}");
    for (name, key) in &expected {
        assert!(
            app.shows(&format!("{name}.wav is in {key}")),
            "{name}, {key}"
        );
    }
    // And on a deck, when it was not analysed before.
    for (deck, tonic, minor, key) in [("A", 9, true, "8A Am"), ("B", 1, false, "3B Db")] {
        app.load_with_beats(deck, &music(tonic, minor));
        assert_eq!(app.written(key), 1, "{key}");
    }
}

/// KEY-2
#[test]
fn noise_has_no_key() {
    let folder = new_path("music");
    let songs = folder.join("songs");
    fs::create_dir_all(&songs).unwrap();
    fs::copy(&*noise(), songs.join("noise.wav")).unwrap();
    let drums = Sound::new(22_050, 1, 20.0, song(125.0, 0.1)).write_wav("drums.wav");
    fs::copy(&*drums, songs.join("drums.wav")).unwrap();
    let mut app = TestApp::start_with_library(&places(&folder));
    app.add_folder(Some(&songs));
    assert!(!app.shows("no clear key"));
    analyse(&mut app);
    for name in ["noise", "drums"] {
        assert!(app.shows(&format!("{name}.wav has no clear key")));
        app.load("A", &songs.join(format!("{name}.wav")));
        assert_eq!(app.written("No clear key"), 1);
    }
}

/// KEY-3
#[test]
fn the_key_follows_the_tempo() {
    let folder = new_path("music");
    let songs = folder.join("songs");
    fs::create_dir_all(&songs).unwrap();
    save_music(&songs, "same", 9, true);
    save_music(&songs, "higher", 10, true);
    let mut app = TestApp::start_with_library(&places(&folder));
    app.add_folder(Some(&songs));
    analyse(&mut app);
    app.load("A", &songs.join("same.wav"));
    app.click("Range 16% A");
    app.click("Play A");
    let is_heard = |app: &TestApp, name: &str, other: &str| {
        assert_eq!(app.count("agrees with deck A"), 1);
        assert!(app.shows(&format!("{name}, agrees with deck A")));
        assert_eq!(app.written(name), 1);
        assert_eq!(app.written(other), 0);
    };
    is_heard(&app, "8A Am", "3A Bbm");
    // Faster by about a semitone.
    app.drag("Tempo A", 0.3);
    let faster = app.tempo("A");
    assert!((4.0..8.0).contains(&faster), "{faster}%");
    is_heard(&app, "3A Bbm", "8A Am");
    app.click("Key lock A");
    is_heard(&app, "8A Am", "3A Bbm");
    app.click("Key lock A");
    is_heard(&app, "3A Bbm", "8A Am");
}

/// KEY-4
#[test]
fn tracks_that_agree_are_marked() {
    let serato = FakeSerato::new();
    let files = [music(9, true), music(4, true), music(6, false)];
    for (title, file, key) in [
        ("One", &files[0], Some("Am")),
        ("Two", &files[1], Some("9A")),
        ("Three", &files[2], Some("Gb")),
    ] {
        let song = Song {
            title,
            key,
            ..Default::default()
        };
        serato.add(file, song);
    }
    for (title, key) in [
        ("Four", Some("Cmaj")),
        ("Five", Some("Db m")),
        ("Six", Some("www.example.com")),
        ("Seven", None),
        ("Eight", Some("1b")),
    ] {
        let song = Song {
            title,
            key,
            ..Default::default()
        };
        serato.add(&serato.folder.join(format!("{title}.mp3")), song);
    }
    let mut app = TestApp::start_with_library(&serato.places());
    // What Serato has written, until looped finds its own.
    for text in [
        "One is in 8A Am",
        "Two is in 9A Em",
        "Three is in 2B F#",
        "Four is in 8B C",
        "Five is in 12A Dbm",
        "Eight is in 1B B",
    ] {
        assert!(app.shows(text), "{text}");
    }
    assert!(!app.shows("Six is in") && !app.shows("Seven is in"));

    app.click("Key");
    let order = |app: &TestApp| -> Vec<String> {
        let title = |row: &String| {
            let title = row.split(", ").next().unwrap();
            title.replace("(file not found) ", "")
        };
        app.listed().iter().map(title).collect()
    };
    let expected = [
        "Eight", "Three", "One", "Four", "Two", "Five", "Six", "Seven",
    ];
    assert_eq!(order(&app), expected);
    app.click("Key A-Z");
    let expected = [
        "Five", "Two", "Four", "One", "Three", "Eight", "Six", "Seven",
    ];
    assert_eq!(order(&app), expected);

    let marked = |app: &TestApp, deck: &str| -> Vec<&str> {
        let is_marked = |title: &&str| {
            let keys = ["8A Am", "9A Em", "2B F#", "8B C", "12A Dbm", "1B B"];
            keys.iter()
                .any(|key| app.shows(&format!("{title} is in {key}, agrees with deck {deck}")))
        };
        let titles = ["One", "Two", "Three", "Four", "Five", "Eight"];
        titles.into_iter().filter(is_marked).collect()
    };
    app.load_with_beats("A", &files[0]);
    app.load_with_beats("B", &files[2]);
    assert!(!app.shows("agrees with"));
    app.click("Play A");
    assert_eq!(marked(&app, "A"), ["One", "Two", "Four"]);
    // The last one started counts.
    app.click("Play B");
    assert_eq!(marked(&app, "B"), ["Three", "Eight"]);
    assert!(!app.shows("agrees with deck A"));
    app.click("Pause B");
    app.listen_for(0.1);
    assert_eq!(marked(&app, "A"), ["One", "Two", "Four"]);
    app.click("Pause A");
    assert!(!app.shows("agrees with"));
}

/// KEY-5
#[test]
fn the_key_can_be_corrected() {
    let folder = new_path("music");
    let songs = folder.join("songs");
    fs::create_dir_all(&songs).unwrap();
    save_music(&songs, "song", 9, true);
    let song = songs.join("song.wav");
    let mut app = TestApp::start_with_library(&places(&folder));
    app.add_folder(Some(&songs));
    app.load_with_beats("A", &song);
    app.load_with_beats("B", &song);
    assert_eq!(app.written("8A Am"), 2);
    app.click("Grid A");
    app.click("Key A");
    assert!(app.is_selected("Key 8A for deck A") && !app.is_enabled("Reset key A"));
    app.click("Key 9B for deck A");
    // The list is closed, and everybody knows.
    assert!(!app.shows("Reset key A"));
    assert_eq!(app.written("9B G"), 2);
    assert!(app.shows("song.wav is in 9B G"));
    drop(app);

    let mut app = TestApp::start_with_library(&places(&folder));
    app.add_folder(Some(&songs));
    assert!(app.shows("song.wav is in 9B G"));
    // The decks come back with it, and so does what is loaded.
    app.load("A", &song);
    app.wait_for_loading();
    assert_eq!(app.written("9B G"), 2);
    app.click("Grid A");
    app.click("Key A");
    assert!(app.is_selected("Key 9B for deck A"));
    app.click("Reset key A");
    assert_eq!(app.written("8A Am"), 2);
    assert!(app.shows("song.wav is in 8A Am"));
    drop(app);

    let mut app = TestApp::start_with_library(&places(&folder));
    app.wait_for_loading();
    assert_eq!(app.written("8A Am"), 2);
}

/// KEY-6
#[test]
fn old_tracks_get_their_key() {
    let folder = new_path("music");
    let songs = folder.join("songs");
    fs::create_dir_all(&songs).unwrap();
    // With a beat, so that there is a grid to correct.
    for (name, tonic) in [("one", 9), ("two", 4)] {
        let beat = song(120.0, 0.0);
        let wave = |channel, time| beat(channel, time) * 0.5 + chords(tonic, true, 0.5, time);
        let sound = Sound::new(22_050, 1, 20.0, wave).write_wav("song.wav");
        fs::copy(&*sound, songs.join(format!("{name}.wav"))).unwrap();
    }
    let mut app = TestApp::start_with_library(&places(&folder));
    app.add_folder(Some(&songs));
    analyse(&mut app);
    for name in ["one", "two"] {
        app.load("A", &songs.join(format!("{name}.wav")));
        if !app.shows("Halve BPM A") {
            app.click("Grid A");
        }
        app.click("Halve BPM A");
        assert!(app.shows("(60.00)"));
    }
    drop(app);

    // As it was before keys. The decks are empty, or they would look for them at once.
    let database = Connection::open(folder.join("looped/looped.sqlite")).unwrap();
    database
        .execute_batch(
            "ALTER TABLE track DROP COLUMN has_key;
            ALTER TABLE track DROP COLUMN found_key;
            ALTER TABLE track DROP COLUMN key;
            ALTER TABLE track DROP COLUMN rough_bpm;
            ALTER TABLE track DROP COLUMN wave;
            ALTER TABLE track DROP COLUMN rating;
            DROP TABLE playlist;
            DROP TABLE playlist_track;
            DROP TABLE night;
            DROP TABLE played;
            DROP TABLE file;
            DELETE FROM settings;
            PRAGMA user_version = 4;",
        )
        .unwrap();
    drop(database);

    let mut app = TestApp::start_with_library(&places(&folder));
    app.add_folder(Some(&songs));
    assert!(!app.shows(" is in "));
    // On a deck the grid is there at once, and the key a little later.
    app.load("A", &songs.join("one.wav"));
    assert!(app.shows("(60.00)"));
    app.wait_until("one.wav is in 8A Am");
    assert!(app.shows("(60.00)"));
    analyse(&mut app);
    assert!(app.shows("two.wav is in 9A Em"));
    app.load("B", &songs.join("two.wav"));
    assert_eq!(app.count("(60.00)"), 2);
}

/// A tone, louder in its middle for a moment.
fn tone_at(level: f32, burst: f32) -> AudioFile {
    let wave = move |_, time: f64| {
        let is_burst = (2.0..2.05).contains(&time);
        sine(1_000.0, if is_burst { burst } else { level }, time)
    };
    Sound::new(44_100, 1, 6.0, wave).write_wav("tone.wav")
}

/// Everything up, and the sound of deck A alone.
fn open(data: &AudioFile) -> TestApp {
    let mut app = TestApp::open(&[MONITOR], &places(data), None);
    app.drag("Master", 1.0);
    app.drag("Crossfader", 0.0);
    app
}

fn decibels(level: f32) -> f32 {
    20.0 * level.log10()
}

/// VOL-1
#[test]
fn tracks_sound_equally_loud() {
    let data = new_path("data");
    let mut app = open(&data);
    // -14 LUFS, for a tone of 1 kHz on both sides.
    let expected = -14.0;
    for level in [0.08, 0.2, 0.5, 0.95] {
        app.load("A", &tone_at(level, level));
        app.listen_for(0.1);
        app.click("Play A");
        let heard = &app.listen_for(1.0)[0];
        let start = heard.iter().position(|sample| *sample != 0.0).unwrap();
        // The limiter is not there to help.
        assert!(!app.shows("limiting"));
        for part in heard[start + 500..].chunks(4_410) {
            let found = decibels(peak(part));
            assert!((found - expected).abs() < 0.5, "{found} from {level}");
        }
        // Not too loud for an instant either.
        assert!(decibels(peak(heard)) < expected + 0.5);
        app.click("Pause A");
        app.listen_for(0.1);
    }
    // Also in place of one that is playing.
    app.click("Play A");
    app.load("A", &tone_at(0.08, 0.08));
    app.listen_for(0.1);
    let found = decibels(peak(&app.listen_for(0.5)[0]));
    assert!((found - expected).abs() < 0.5, "{found}");
}

/// VOL-2
#[test]
fn quiet_tracks_do_not_go_over() {
    let data = new_path("data");
    let mut app = open(&data);
    app.load("A", &tone_at(0.05, 0.5));
    app.click("Play A");
    let heard = &app.listen_for(3.0)[0];
    assert!(!app.shows("limiting"));
    // Its peak is brought to full scale, and the rest goes up as much.
    let loudest = peak(heard);
    assert!((0.98..=1.0).contains(&loudest), "{loudest}");
    let quiet = peak(&heard[22_050..44_100]);
    assert!((quiet - 0.1).abs() < 0.005, "{quiet}");
}

/// VOL-3
#[test]
fn the_gain_knob_adds_to_it() {
    let data = new_path("data");
    let mut app = open(&data);
    app.load("A", &tone_at(0.08, 0.08));
    assert_eq!(app.knob("Gain A"), 0.0);
    app.click("Play A");
    let level = |app: &mut TestApp| {
        app.listen_for(0.2);
        decibels(peak(&app.listen_for(0.3)[0]))
    };
    let before = level(&mut app);
    assert!((before + 14.0).abs() < 0.5);
    app.turn("Gain A", 50.0);
    let added = level(&mut app) - before;
    let expected = app.knob("Gain A") as f32 * 12.0;
    assert!((expected - 6.0).abs() < 0.5 && (added - expected).abs() < 0.1);
    // It belongs to the deck, not to the track.
    app.load("A", &tone_at(0.5, 0.5));
    let after = level(&mut app) - before;
    assert!((after - expected).abs() < 0.1, "{after}");
    // The meter shows the result: -8 dB.
    let meter = app.meter("Level A").unwrap();
    app.click("Auto gain");
    app.click("Pause A");
    app.listen_for(0.1);
    app.load("A", &tone_at(0.5, 0.5));
    app.click("Play A");
    // -6 dB, and 6 more.
    assert!((level(&mut app)).abs() < 0.2);
    app.update();
    assert!(app.meter("Level A").unwrap() > meter);
}

/// VOL-4
#[test]
fn auto_gain_can_be_turned_off() {
    let data = new_path("data");
    let mut app = open(&data);
    assert!(app.is_selected("Auto gain"));
    let quiet = tone_at(0.08, 0.08);
    let level = |app: &mut TestApp| {
        app.listen_for(0.1);
        peak(&app.listen_for(0.3)[0])
    };
    let is = |found: f32, expected: f32| (found / expected - 1.0).abs() < 0.06;
    app.load("A", &quiet);
    app.click("Play A");
    assert!(is(level(&mut app), 0.2));
    // The deck that plays does not change, not even when it is paused.
    app.click("Auto gain");
    assert!(is(level(&mut app), 0.2));
    app.load("A", &quiet);
    assert!(is(level(&mut app), 0.08));
    app.click("Auto gain");
    assert!(is(level(&mut app), 0.08));
    // A paused one does at once.
    app.click("Pause A");
    app.listen_for(0.1);
    app.click("Auto gain");
    app.click("Auto gain");
    app.click("Play A");
    assert!(is(level(&mut app), 0.2));
    app.click("Auto gain");
    drop(app);

    let mut app = open(&data);
    app.wait_for_loading();
    assert!(!app.is_selected("Auto gain"));
    app.click("Play A");
    assert!(is(level(&mut app), 0.08));
}
