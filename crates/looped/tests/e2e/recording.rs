//! Acceptance criteria in `docs/features/recording.md`.

use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering::Relaxed;
use std::time::{Duration, Instant};

use crate::files::{song_file, tone_file};
use crate::support::{CONSOLE, MONITOR, SAMPLE_RATE, TestApp, tone};

pub const NAME: &str = "2026-12-28 21.30.05";

/// A song on deck A, playing.
fn start() -> TestApp {
    let mut app = TestApp::start(&[MONITOR, CONSOLE]);
    app.load("A", &song_file(44_100, 120.0, 0.0));
    app.click("Play A");
    app.listen_for(0.1);
    app
}

fn file(app: &TestApp, name: &str) -> PathBuf {
    app.disk.folder.join(name)
}

/// Stops and waits for the file.
fn stop(app: &mut TestApp) {
    app.click("Rec");
    app.listen_for(0.01);
    app.wait_while("Saving the recording");
}

/// The frames of a recording, as whole numbers. Checks its header too.
pub fn read(path: &Path) -> Vec<[i32; 2]> {
    let bytes = std::fs::read(path).unwrap();
    let number = |at: usize| u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap());
    assert_eq!(
        (&bytes[..4], &bytes[8..16]),
        (&b"RIFF"[..], &b"WAVEfmt "[..])
    );
    assert_eq!(&bytes[36..40], b"data");
    assert_eq!(number(24), SAMPLE_RATE);
    // Whole numbers of 24 bits, two channels.
    assert_eq!(bytes[20..24], [1, 0, 2, 0]);
    assert_eq!(bytes[32..36], [6, 0, 24, 0]);
    assert_eq!(number(4), number(40) + 36);
    let sound = &bytes[44..44 + number(40) as usize];
    let sample = |bytes: &[u8]| i32::from_le_bytes([0, bytes[0], bytes[1], bytes[2]]) >> 8;
    let (frames, rest) = sound.as_chunks::<6>();
    assert!(rest.is_empty());
    let frames = frames.iter();
    frames
        .map(|frame| [sample(&frame[..3]), sample(&frame[3..])])
        .collect()
}

/// What was heard on the first two channels, as whole numbers.
pub fn whole(heard: &[Vec<f32>]) -> Vec<[i32; 2]> {
    let whole = |sample: f32| (f64::from(sample) * 8_388_608.0).round() as i32;
    let pairs = heard[0].iter().zip(&heard[1]);
    pairs
        .map(|(left, right)| [whole(*left), whole(*right)])
        .collect()
}

/// REC-1
#[test]
fn the_recording_is_what_was_heard() {
    let mut app = start();
    app.click("Rec");
    let mut heard = whole(&app.listen_for(1.0));
    // With everything that changes the master.
    app.drag("Volume A", 0.6);
    app.drag("Master", 1.0);
    app.click("Cue A");
    heard.extend(whole(&app.listen_for(1.5)));
    stop(&mut app);
    app.listen_for(0.5);
    assert!(app.shows(&format!("Saved {NAME}.wav")));
    let recorded = read(&file(&app, &format!("{NAME}.wav")));
    assert_eq!(recorded.len(), heard.len());
    assert!(recorded == heard);
    assert!(recorded.iter().any(|frame| frame[0].abs() > 1_000_000));
}

/// REC-2
#[test]
fn the_window_shows_the_recording() {
    let mut app = start();
    assert!(!app.shows("Recording"));
    app.click("Rec");
    assert!(app.shows("Recording 0:00"));
    app.play_along(3.1);
    app.wait_until("Recording 0:03");
    stop(&mut app);
    assert!(!app.shows("Recording 0") && app.shows("Saved"));

    app.click("Show recordings");
    assert_eq!(app.shown_folders(), [app.disk.folder.clone()]);

    // Without a sound card there is nothing to record.
    let app = TestApp::start(&[]);
    assert!(!app.is_enabled("Rec"));
}

/// REC-3
#[test]
fn recordings_do_not_overwrite_each_other() {
    let mut app = start();
    let mut lengths = Vec::new();
    for tenths in [3, 1, 2] {
        app.click("Rec");
        lengths.push(app.listen_for(tenths as f32 / 10.0)[0].len());
        stop(&mut app);
    }
    let names = [".wav", " (2).wav", " (3).wav"];
    let recorded = names.map(|end| read(&file(&app, &format!("{NAME}{end}"))).len());
    assert_eq!(recorded[..], lengths[..]);
}

/// REC-4
#[test]
fn a_slow_disk_does_not_stop_the_music() {
    let mut app = start();
    app.click("Rec");
    let mut heard = whole(&app.listen_for(0.5));
    // The disk stands still for longer than the queue can bear.
    app.disk.faults.is_stuck.store(true, Relaxed);
    let during = app.listen_for(13.0);
    assert!(during[0].chunks(4_410).all(|part| tone(part, 50.0) > 0.0));
    heard.extend(whole(&during));
    app.disk.faults.is_stuck.store(false, Relaxed);
    let start = Instant::now();
    while !app.shows("missing: the disk was too slow") {
        assert!(start.elapsed() < Duration::from_secs(10));
        heard.extend(whole(&app.listen_for(0.01)));
        app.update();
    }
    heard.extend(whole(&app.listen_for(0.5)));
    stop(&mut app);

    let recorded = read(&file(&app, &format!("{NAME}.wav")));
    assert_eq!(recorded.len(), heard.len());
    // Either right or silent, and everything after the hole in its place.
    let missing = recorded.iter().zip(&heard).filter(|(a, b)| a != b);
    let missing = missing.inspect(|(a, _)| assert_eq!(**a, [0, 0])).count();
    let seconds = missing as f32 / SAMPLE_RATE as f32;
    // The queue holds ten seconds, and the window says exactly what is not there.
    assert!(seconds > 2.0, "{seconds}");
    let message = format!("Saved {NAME}.wav, {seconds:.1} s missing: the disk was too slow");
    assert!(app.shows(&message), "{message}");
    let last = SAMPLE_RATE as usize / 2;
    assert!(recorded[recorded.len() - last..] == heard[heard.len() - last..]);
}

/// REC-5
#[test]
fn a_full_disk_is_reported() {
    let mut app = start();
    app.disk.faults.room.store(44 + 6 * 20_000 + 4, Relaxed);
    app.click("Rec");
    let heard = whole(&app.listen_for(1.0));
    app.wait_while("Recording 0");
    app.listen_for(0.01);
    app.wait_until("Recording stopped: ");
    assert!(app.shows(&format!("What came before is in {NAME}.wav")));
    let recorded = read(&file(&app, &format!("{NAME}.wav")));
    assert!((10_000..=20_000).contains(&recorded.len()));
    assert!(recorded == heard[..recorded.len()]);
    // The music goes on, and it can be tried again.
    assert!(tone(&app.listen_for(0.5)[0], 50.0) > 0.0);
    app.disk.faults.room.store(u64::MAX, Relaxed);
    app.click("Rec");
    let length = app.listen_for(0.3)[0].len();
    stop(&mut app);
    let again = file(&app, &format!("{NAME} (2).wav"));
    assert_eq!(read(&again).len(), length);

    // Not even a file.
    app.disk.faults.room.store(0, Relaxed);
    app.click("Rec");
    app.listen_for(0.01);
    app.wait_while("Recording 0");
    app.listen_for(0.01);
    app.wait_until("Recording stopped: ");
    assert!(app.is_enabled("Rec"));
}

/// REC-6
#[test]
fn an_interrupted_recording_can_be_opened() {
    let mut app = start();
    app.click("Rec");
    let mut heard = whole(&app.listen_for(1.0));
    let path = file(&app, &format!("{NAME}.wav"));
    // What is on the disk while it is still recording is what a crash would leave.
    let start = Instant::now();
    let mut found = Vec::new();
    while found.len() < heard.len() / 2 {
        assert!(start.elapsed() < Duration::from_secs(10));
        std::thread::sleep(Duration::from_millis(50));
        heard.extend(whole(&app.listen_for(0.05)));
        if std::fs::metadata(&path).is_ok_and(|file| file.len() >= 44) {
            found = read(&path);
        }
    }
    assert!(found == heard[..found.len()]);
}

/// REC-7
#[test]
fn the_recording_is_saved_on_closing() {
    let mut app = start();
    app.click("Rec");
    let heard = whole(&app.listen_for(1.0));
    app.choose_device(CONSOLE);
    app.wait_while("Saving the recording");
    assert!(app.shows("Saved"));
    assert!(read(&file(&app, &format!("{NAME}.wav"))) == heard);

    // The new card can be recorded, and pulled out.
    app.load("B", &tone_file(300.0));
    app.click("Play B");
    app.click("Rec");
    let heard = whole(&app.listen_for(0.5));
    app.unplug();
    app.wait_while("Saving the recording");
    assert!(read(&file(&app, &format!("{NAME} (2).wav"))) == heard);

    let mut app = start();
    app.click("Rec");
    let heard = whole(&app.listen_for(1.0));
    let path = file(&app, &format!("{NAME}.wav"));
    let copy = app.quit_and(|| read(&path));
    assert!(copy == heard);
}

/// REC-8
#[test]
fn long_recordings_continue_in_another_file() {
    let mut app = start();
    // The last bytes are not enough for a frame.
    app.disk.faults.largest.store(44 + 6 * 10_000 + 5, Relaxed);
    app.click("Rec");
    let heard = whole(&app.listen_for(0.6));
    stop(&mut app);
    let files = ["", " (2)", " (3)"].map(|end| read(&file(&app, &format!("{NAME}{end}.wav"))));
    assert_eq!(files[0].len(), 10_000);
    assert_eq!(files[1].len(), 10_000);
    assert!(files.concat() == heard);
}
