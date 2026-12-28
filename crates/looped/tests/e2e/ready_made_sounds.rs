//! Acceptance criteria in `docs/features/ready-made-sounds.md`.

use std::time::{Duration, Instant};

use looped::library::Places;
use looped::loudness::loudest;
use looped::sampler::Mode;
use looped::sounds::{Sound, all, first};
use rusqlite::Connection;

use crate::files::{AudioFile, new_path, tone_file};
use crate::support::{MONITOR, SAMPLE_RATE, TestApp, peak};

/// Pads of the console in Sampler mode.
const SAMPLER: u8 = 0x0B;
const PAD: u8 = 0x14;

/// The panel is open, the slots are empty and the master is at full.
fn start() -> TestApp {
    let mut app = TestApp::start_with_console(&[[0xBE, 0x23, 127]]);
    app.click("Sampler");
    app
}

fn places(folder: &AudioFile) -> Places {
    Places {
        serato: folder.join("serato"),
        data: folder.join("looped"),
    }
}

fn take(app: &mut TestApp, slot: usize, sound: &str) {
    app.click(&format!("Load sample {slot}"));
    app.click(sound);
    app.wait_while("Loading...");
}

/// The names of the slots, as they are written in their menus. None for the empty ones.
fn names(app: &mut TestApp) -> Vec<Option<String>> {
    let name = |slot: usize| {
        let edit = format!("Edit sample {slot}");
        app.is_enabled(&edit).then(|| {
            app.click(&edit);
            let name = app.field("Name");
            app.click(&edit);
            name
        })
    };
    (1..=8).map(name).collect()
}

fn first_names() -> Vec<Option<String>> {
    first().map(|sound| Some(sound.name.to_owned())).collect()
}

fn push(app: &mut TestApp, button: u8) {
    app.console(&[[0x94, button, 0x7F]]);
    app.console(&[[0x84, button, 0x00]]);
}

/// SND-1
#[test]
fn every_sound_can_be_played() {
    let mut app = start();
    push(&mut app, SAMPLER);
    let mut count = 0;
    for (index, sound) in all().enumerate() {
        let slot = index % 8 + 1;
        take(&mut app, slot, sound.name);
        if index % 2 == 0 {
            app.click(&format!("Sample {slot}"));
        } else {
            push(&mut app, PAD + slot as u8 - 1);
        }
        let heard = peak(&app.play_along(1.0));
        // The riser begins softly.
        assert!(heard > 0.05, "{}: {heard}", sound.name);
        app.click(&format!("Stop sample {slot}"));
        app.play_along(0.1);
        assert_eq!(peak(&app.play_along(0.1)), 0.0);
        count += 1;
    }
    assert_eq!(count, 16);
}

/// SND-2
#[test]
fn sounds_are_equally_loud() {
    let mut app = start();
    let mut levels = Vec::new();
    for Sound { name, mode, .. } in all() {
        take(&mut app, 1, name);
        if mode == Mode::Loop {
            app.click("Mode sample 1");
        }
        app.click("Sample 1");
        let heard = app.play_along(8.0);
        assert!(peak(&heard) < 0.99, "{name}");
        assert_eq!(peak(&app.play_along(0.1)), 0.0, "{name}");
        let frames: Vec<_> = heard.iter().map(|sample| [*sample; 2]).collect();
        levels.push(loudest(&frames, SAMPLE_RATE).unwrap());
    }
    levels.sort_by(f64::total_cmp);
    assert!(levels[15] - levels[0] < 3.0, "{levels:?}");
}

/// SND-3
#[test]
fn sirens_repeat_without_a_gap() {
    for sound in all().filter(|sound| sound.mode == Mode::Loop) {
        let mut app = start();
        take(&mut app, 1, sound.name);
        app.click("Sample 1");
        let heard = app.play_along(9.0);
        let at = |seconds: f64| (seconds * f64::from(SAMPLE_RATE)) as usize;
        let steepest = |samples: &[f32]| {
            let steps = samples.windows(2).map(|pair| (pair[1] - pair[0]).abs());
            steps.fold(0.0, f32::max)
        };
        // The first time to its end, and then over the points where it begins again.
        let once = steepest(&heard[at(0.1)..at(2.2)]).max(steepest(&heard[at(0.1)..at(3.9)]));
        let again = steepest(&heard[at(2.2)..]);
        assert!(again < once * 1.05, "{}: {again} {once}", sound.name);
        for part in heard[at(0.1)..].chunks(at(0.05)) {
            // The echoes of the dub siren die away before it begins again.
            assert!(peak(part) > 0.005, "{} stops", sound.name);
        }
    }
}

/// Presses the headphones beside a sound, and waits until it is heard: only there.
fn try_out(app: &mut TestApp, sound: &str) {
    app.click(&format!("Try {sound}"));
    let start = Instant::now();
    loop {
        let heard = app.listen();
        assert_eq!((peak(&heard[0]), peak(&heard[1])), (0.0, 0.0));
        if peak(&heard[2]) > 0.05 && peak(&heard[3]) > 0.05 {
            return;
        }
        assert!(start.elapsed().as_secs() < 20, "{sound} is not heard");
        std::thread::sleep(Duration::from_millis(1));
        app.update();
    }
}

/// SND-4
#[test]
fn a_sound_is_tried_in_the_headphones() {
    let mut app = start();
    app.click("Load sample 1");
    try_out(&mut app, "Siren");
    // Another one takes its place, and with the menu everything ends.
    try_out(&mut app, "Bell");
    app.click("Load sample 1");
    app.listen();
    assert_eq!(peak(&app.listen()[2]), 0.0);
    assert!(!app.is_enabled("Sample 1"));

    let mut app = TestApp::start(&[MONITOR]);
    app.click("Sampler");
    app.click("Load sample 1");
    assert!(!app.is_enabled("Try Siren") && app.is_enabled("Siren"));
}

/// SND-5
#[test]
fn slots_in_use_are_never_touched() {
    let data = new_path("data");
    let mut app = TestApp::first_start(&places(&data));
    app.click("Sampler");
    app.wait_while("Loading...");
    assert_eq!(names(&mut app), first_names());
    app.click("Edit sample 3");
    app.click("Remove");
    drop(app);
    let mut app = TestApp::first_start(&places(&data));
    app.wait_while("Loading...");
    let mut expected = first_names();
    expected[2] = None;
    assert_eq!(names(&mut app), expected);

    // Whoever had put something there before this step.
    let data = new_path("data");
    let mut app = TestApp::start_with_library(&places(&data));
    app.click("Sampler");
    app.drop_on("Sample 2", &tone_file(440.0));
    drop(app);
    let database = Connection::open(data.join("looped/looped.sqlite")).unwrap();
    database.execute("DELETE FROM settings", []).unwrap();
    drop(database);
    let mut app = TestApp::first_start(&places(&data));
    app.click("Sampler");
    app.wait_while("Loading...");
    let full = names(&mut app).iter().filter(|name| name.is_some()).count();
    assert_eq!(full, 1);
}

/// SND-6
#[test]
fn empty_slots_are_filled() {
    let mut app = start();
    take(&mut app, 3, "Siren");
    app.drop_on("Sample 5", &tone_file(440.0));
    let mine = names(&mut app)[4].clone();
    app.click("Fill empty slots");
    app.wait_while("Loading...");
    let names = names(&mut app);
    assert_eq!((names[2].as_deref(), &names[4]), (Some("Siren"), &mine));
    let expected = ["Air horn", "Rewind", "Siren", "Applause"].map(|name| Some(name.into()));
    assert_eq!(names[..4], expected);
    let mut different: Vec<_> = names.iter().flatten().collect();
    different.sort_unstable();
    different.dedup();
    assert_eq!(different.len(), 8);
    assert!(!app.is_enabled("Fill empty slots"));
}

/// SND-7
#[test]
fn ready_made_sounds_are_remembered() {
    let data = new_path("data");
    let mut app = TestApp::start_with_library(&places(&data));
    app.click("Sampler");
    take(&mut app, 4, "Dub siren");
    app.click("Edit sample 4");
    app.write("Name", " of mine");
    app.click("Edit sample 4");
    app.turn("Volume sample 4", -100.0);
    let volume = app.knob("Volume sample 4");
    // From loop to once.
    app.click("Mode sample 4");
    drop(app);

    let mut app = TestApp::start_with_library(&places(&data));
    app.wait_while("Loading...");
    assert_eq!(names(&mut app)[3].as_deref(), Some("Dub siren of mine"));
    assert!((app.knob("Volume sample 4") - volume).abs() < 0.001);
    app.click("Sample 4");
    assert!(peak(&app.play_along(1.0)) > 0.02);
    app.play_along(2.0);
    assert!(!app.is_enabled("Stop sample 4"));
}
