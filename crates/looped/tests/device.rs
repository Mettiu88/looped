//! Checks on the real sound card. Ignored by default: run them with
//! `cargo test -p looped --test device -- --ignored --nocapture`.

use std::sync::Arc;
use std::time::{Duration, Instant};

use looped::audio::{Backend, Output, preferred, system::SystemAudio};
use looped::recorder::{Recorder, SystemDisk};
use looped_engine::{Command, DeckId, Effect, SAMPLES, Track};

/// Mixes every deck through every effect, one of them scratched, the sampler and a prelisten that jumps, with master and
/// headphones closed, so in silence, on the preferred device for 5 minutes, while recording, and checks for interruptions.
#[test]
#[ignore = "needs an audio device and takes 5 minutes"]
fn device_runs_without_dropouts() {
    let devices = SystemAudio.devices().unwrap();
    let device = &devices[preferred(&devices).expect("no audio device")];
    let mut output = Output::open(&SystemAudio, device, Vec::new()).unwrap();
    // Longer than the test, and at another rate, so that it has to be adapted.
    let frames = (0..48_000 * 310).map(|i| [(i % 100) as f32 / 200.0; 2]);
    let track = Arc::new(Track::new(frames.collect(), 48_000));
    for deck in DeckId::ALL {
        output.send(Command::Load(deck, track.clone()));
        output.send(Command::SetPlaying(deck, true));
        // Everything the mixer can do at once.
        output.send(Command::SetFilter(deck, 0.2));
        output.send(Command::SetCue(deck, true));
        output.send(Command::SetKeyLock(deck, true));
        output.send(Command::SetEffectSend(deck, true));
    }
    for effect in Effect::ALL {
        output.send(Command::SetEffect(effect, true));
    }
    // Slow enough that no track ends before the test.
    for (deck, speed) in DeckId::ALL.into_iter().zip([1.08, 0.92, 0.92, 1.02]) {
        output.send(Command::SetSpeed(deck, speed));
    }
    // A loop that turns ten times per second, and every slot of the sampler.
    output.send(Command::SetLoop(DeckId::A, 1.0, 1.1));
    let sound = track.frames()[..48_000].to_vec();
    let sound = Arc::new(Track::new(sound, 48_000));
    for slot in 0..SAMPLES {
        output.send(Command::LoadSample(slot, Some(sound.clone())));
        output.send(Command::PlaySample(slot, true));
    }
    output.send(Command::Prelisten(Some(track.clone()), 1.0));
    // The other deck goes back and forth under a hand.
    output.send(Command::Seek(DeckId::B, 60.0));
    output.send(Command::Hold(DeckId::B, true));
    println!("{}: {:?}", device.name, output.format);
    std::thread::sleep(Duration::from_secs(1));

    let folder = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("endurance");
    let _ = std::fs::remove_dir_all(&folder);
    let mut recorder = Recorder::new(Arc::new(SystemDisk::new(folder.clone())));
    recorder.start(&mut output);

    let (start, audio_start) = (Instant::now(), output.seconds());
    let mut last = (start, audio_start);
    let mut dragged = start;
    let mut jumps = 0;
    let mut longest_stall = Duration::ZERO;
    while start.elapsed() < Duration::from_secs(300) {
        std::thread::sleep(Duration::from_millis(1));
        let speed = (start.elapsed().as_secs_f64() * 15.0).sin() * 2.0;
        output.send(Command::Turn(DeckId::B, speed * 0.001));
        // The mouse too, as often as the window is redrawn.
        let elapsed = dragged.elapsed().as_secs_f64();
        if elapsed >= 1.0 / 60.0 {
            dragged = Instant::now();
            output.send(Command::Drag(DeckId::B, speed * elapsed, elapsed as f32));
        }
        if start.elapsed().as_secs() > jumps {
            jumps += 1;
            output.send(Command::SeekPrelisten((jumps % 200) as f64));
        }
        let audio = output.seconds();
        if audio != last.1 {
            longest_stall = longest_stall.max(last.0.elapsed());
            last = (Instant::now(), audio);
        }
        if let Some(error) = output.take_fatal_error() {
            panic!("stream stopped: {}", error.message);
        }
    }
    let drift = output.seconds() - audio_start - start.elapsed().as_secs_f64();
    println!(
        "dropouts: {}, longest stall: {longest_stall:?}, drift: {drift:.3} s",
        output.dropouts()
    );
    let recorded = recorder.seconds();
    recorder.stop(&output);
    while recorder.is_saving() {
        std::thread::sleep(Duration::from_millis(10));
        recorder.update(Some(&mut output));
    }
    let message = recorder.message().unwrap();
    println!("recorded {recorded:.1} s. {message}");
    let _ = std::fs::remove_dir_all(&folder);
    assert!((recorded - 300.0).abs() < 1.0);
    assert!(message.starts_with("Saved") && !message.contains("missing"));
    assert!((0..SAMPLES).all(|slot| output.sample_playing(slot) == Some(true)));
    assert!(
        output
            .position(DeckId::A)
            .is_some_and(|position| position < 1.2)
    );
    assert!(output.is_scratching(DeckId::B));
    assert!(matches!(output.prelisten(), Some(Some(_))));
    assert!(output.take_levels().decks.iter().all(|level| *level > 0.0));
    assert_eq!(output.dropouts(), 0);
    assert!(drift.abs() < 0.1, "audio and clock differ by {drift} s");
}
