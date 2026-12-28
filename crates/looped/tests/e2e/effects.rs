//! Acceptance criteria in `docs/features/effects.md`.

use std::path::Path;

use crate::console::light;
use crate::files::{AudioFile, Sound, sine, song_file, tone_file};
use crate::support::{MONITOR, SAMPLE_RATE, TestApp, assert_no_clicks, peak, tone};

const NAMES: [&str; 6] = [
    "High Pass",
    "Low Pass",
    "Flanger",
    "Echo",
    "Reverb",
    "Phaser",
];
const HIGH_PASS: usize = 0;
const LOW_PASS: usize = 1;
const FLANGER: usize = 2;
const ECHO: usize = 3;
const REVERB: usize = 4;
const PHASER: usize = 5;

const SHIFT: [u8; 3] = [0x90, 0x20, 0x7F];
const NO_SHIFT: [u8; 3] = [0x80, 0x20, 0x00];
const WET: [[u8; 3]; 2] = [[0xB8, 0x04, 127], [0xB9, 0x04, 127]];
const DRY: [[u8; 3]; 2] = [[0xB8, 0x04, 0], [0xB9, 0x04, 0]];
const LEVER: [u8; 3] = [0xB8, 0x03, 1];
const LEVER_BACK: [u8; 3] = [0xB8, 0x03, 2];
const NO_LEVER: [u8; 3] = [0xB8, 0x03, 0];

/// The messages of the button of an effect.
fn button(effect: usize) -> [[u8; 3]; 2] {
    let (channel, number) = (8 + effect as u8 / 3, effect as u8);
    [
        [0x90 | channel, number, 0x7F],
        [0x80 | channel, number, 0x00],
    ]
}

/// With the master at full and only deck A in the mix.
fn start(file: &Path) -> TestApp {
    let mut app = TestApp::start_with_console(&[]);
    app.console(&[[0xBE, 0x23, 127], [0xBF, 0x08, 0]]);
    app.load_with_beats("A", file);
    app
}

/// Turns the knob of the beats, as the console does: a step at a time, on both channels.
fn set_beats(app: &mut TestApp, text: &str) {
    for _ in 0..6 {
        app.console(&[[0xB8, 0x05, 0x7F], [0xB9, 0x05, 0x7F]]);
    }
    for _ in 0..6 {
        if app.shows(text) {
            return;
        }
        app.console(&[[0xB8, 0x05, 0x01], [0xB9, 0x05, 0x01]]);
    }
    panic!("no {text}");
}

/// Nothing but a short sound, a tenth of a second after the beginning.
fn burst_file() -> AudioFile {
    let wave = |_, time: f64| {
        let since = time - 0.1;
        if (0.0..0.05).contains(&since) {
            sine(700.0, 0.8, since)
        } else {
            0.0
        }
    };
    Sound::new(SAMPLE_RATE, 1, 20.0, wave).write_wav("burst.wav")
}

fn loudness(samples: &[f32]) -> f32 {
    (samples.iter().map(|s| s * s).sum::<f32>() / samples.len() as f32).sqrt()
}

/// The part between two times, in seconds.
fn part(heard: &[f32], from: f32, to: f32) -> &[f32] {
    let [from, to] = [from, to].map(|time| (time * SAMPLE_RATE as f32) as usize);
    &heard[from..to]
}

/// Highest and lowest level of a tone during a sound.
fn swing(heard: &[f32], hz: f32) -> f32 {
    let levels: Vec<f32> = heard.chunks(882).map(|part| tone(part, hz)).collect();
    let highest = levels.iter().fold(0.0_f32, |a, b| a.max(*b));
    highest / levels.iter().fold(f32::MAX, |a, b| a.min(*b))
}

/// EFX-1
#[test]
fn every_effect_does_its_job() {
    // The filters begin from one end, reach the middle a little at a time, and leave the other.
    const MIDDLE: f32 = 700.0;
    let tones = Sound::new(SAMPLE_RATE, 1, 20.0, |_, time| {
        sine(50.0, 0.2, time) + sine(MIDDLE, 0.2, time) + sine(12_000.0, 0.2, time)
    });
    let tones = tones.write_wav("tones.wav");
    for (effect, gone, left) in [(HIGH_PASS, 50.0, 12_000.0), (LOW_PASS, 12_000.0, 50.0)] {
        let mut app = start(&tones);
        app.console(&button(effect));
        app.console(&WET);
        set_beats(&mut app, "8 beats");
        app.click("Play A");
        app.listen_for(0.5);
        app.console(&[LEVER]);
        // Eight beats at 120 BPM are four seconds.
        let heard = app.listen_for(6.0)[0].clone();
        let levels = [0.1, 1.0, 2.0, 3.0, 4.5]
            .map(|time| tone(part(&heard, time, time + 0.2), MIDDLE) / 0.2);
        assert!(levels[1] > 0.95, "{effect}: {levels:?}");
        assert!(levels.windows(2).all(|pair| pair[1] <= pair[0] * 1.01));
        assert!((0.5..0.98).contains(&levels[2]), "{effect}: {levels:?}");
        assert!(levels[3] < 0.5 && levels[4] < 0.01, "{effect}: {levels:?}");
        assert!(tone(part(&heard, 1.5, 2.0), gone) < 0.02);
        assert!(tone(part(&heard, 4.5, 5.5), left) > 0.15);
        // With a quarter of a beat it is there at once.
        app.console(&[NO_LEVER]);
        set_beats(&mut app, "1/4 beat");
        app.console(&[LEVER]);
        app.listen_for(0.2);
        assert!(tone(&app.listen_for(0.5)[0], gone) < 0.002);
        // Halfway, half of what it takes away is left.
        app.console(&[[0xB8, 0x04, 64], [0xB9, 0x04, 64]]);
        app.listen_for(0.1);
        let level = tone(&app.listen_for(0.5)[0], gone) / 0.2;
        assert!((level - 0.5).abs() < 0.02, "{effect}: {level}");
        // The next time it begins again from its end.
        app.console(&WET);
        app.console(&[NO_LEVER]);
        set_beats(&mut app, "8 beats");
        app.listen_for(0.2);
        app.console(&[LEVER]);
        let level = tone(&app.listen_for(0.05)[0], MIDDLE) / 0.2;
        assert!(level > 0.95, "{effect}: {level}");
    }

    // These two come and go, once every two beats: a second.
    for (effect, hz) in [(FLANGER, 1_000.0), (PHASER, 1_000.0)] {
        let mut app = start(&tone_file(hz));
        app.console(&button(effect));
        app.console(&WET);
        set_beats(&mut app, "2 beats");
        app.click("Play A");
        app.listen_for(0.5);
        assert!(swing(&app.listen_for(1.0)[0], hz) < 1.02);
        app.console(&[LEVER]);
        app.listen_for(1.0);
        let heard = app.listen_for(2.0)[0].clone();
        assert!(swing(&heard, hz) > 3.0, "{effect}: {}", swing(&heard, hz));
        let turns = [part(&heard, 0.0, 1.0), part(&heard, 1.0, 2.0)];
        for (first, second) in turns[0].chunks(882).zip(turns[1].chunks(882)) {
            let away = tone(first, hz) - tone(second, hz);
            assert!(away.abs() < 0.02, "{effect}: {away}");
        }
    }

    // A single sound comes back every beat, fainter and fainter.
    let mut app = start(&burst_file());
    app.console(&button(ECHO));
    app.console(&[LEVER]);
    app.click("Play A");
    let heard = app.listen_for(5.0)[0].clone();
    let repeats: Vec<f32> = (0..6)
        .map(|turn| 0.1 + turn as f32 * 0.5)
        .map(|at| peak(part(&heard, at, at + 0.05)))
        .collect();
    assert!(repeats[0] > 0.7 && repeats[1] > 0.5, "{repeats:?}");
    for pair in repeats[1..].windows(2) {
        assert!((0.4..0.7).contains(&(pair[1] / pair[0])), "{repeats:?}");
    }
    assert!(peak(part(&heard, 0.2, 0.58)) < 0.001);

    // In a room it dies away without gaps, later with more beats.
    let tail = |beats| {
        let mut app = start(&burst_file());
        app.console(&button(REVERB));
        app.console(&WET);
        set_beats(&mut app, beats);
        app.console(&[LEVER]);
        app.click("Play A");
        let heard = app.listen_for(3.0)[0].clone();
        [0.25, 0.4, 0.8, 1.5].map(|at| loudness(part(&heard, at, at + 0.1)))
    };
    let (short, long) = (tail("1 beat"), tail("4 beats"));
    assert!(long[0] > 0.01, "{long:?}");
    assert!(long.windows(2).all(|pair| pair[1] < pair[0]), "{long:?}");
    // 60 dB in two seconds: 21 in 0.7.
    let fall = 20.0 * (long[3] / long[2]).log10();
    assert!((-28.0..-15.0).contains(&fall), "{fall}");
    assert!(short[2] < long[2] / 20.0, "{short:?} and {long:?}");
}

/// After how many seconds a sound comes back in another, up to a time.
fn delay(plain: &[f32], late: &[f32], longest: f64) -> f64 {
    let longest = (longest * f64::from(SAMPLE_RATE)) as usize;
    let score = |delay: usize| -> f32 {
        let pairs = plain.iter().zip(&late[delay..]).step_by(3);
        pairs.map(|(a, b)| a * b).sum()
    };
    let best = (0..longest).max_by(|a, b| score(*a).total_cmp(&score(*b)));
    best.unwrap() as f64 / f64::from(SAMPLE_RATE)
}

/// EFX-2
#[test]
fn echoes_are_in_time() {
    let file = song_file(SAMPLE_RATE, 126.0, 0.2);
    let mut wet = start(&file);
    wet.console(&button(ECHO));
    wet.console(&WET);
    set_beats(&mut wet, "1/2 beat");
    let mut plain = start(&file);
    let mut apps = [&mut wet, &mut plain];
    for app in &mut apps {
        app.console(&[LEVER]);
        app.click("Play A");
    }
    apps[1].console(&DRY);
    let beat = 60.0 / 126.0;
    let mut listen = |change: &dyn Fn(&mut TestApp)| {
        let [wet, plain] = apps.each_mut().map(|app| {
            change(app);
            app.play_along(1.5);
            app.play_along(3.0)
        });
        let length = plain.len() - SAMPLE_RATE as usize;
        // Less than a beat: later the next one would look the same.
        delay(&plain[..length], &wet, beat * 0.8)
    };
    let found = listen(&|_| {});
    assert!((found - beat / 2.0).abs() < 0.001, "{found}");
    // At +8%, while the echoes go on.
    let found = listen(&|app| app.console(&[[0xB0, 0x09, 127], [0xB0, 0x29, 127]]));
    assert!((found - beat / 2.0 / 1.08).abs() < 0.001, "{found}");
    // And back.
    let found = listen(&|app| app.console(&[[0xB0, 0x09, 64], [0xB0, 0x29, 0]]));
    assert!((found - beat / 2.0).abs() < 0.001, "{found}");
}

/// EFX-3
#[test]
fn the_levers_send_a_deck_into_the_effects() {
    let (a, b) = (tone_file(300.0), tone_file(500.0));
    let mut app = start(&a);
    app.load("B", &b);
    app.console(&[[0xBF, 0x08, 64]]);
    app.console(&button(LOW_PASS));
    app.console(&WET);
    set_beats(&mut app, "1/4 beat");
    app.click("Play A");
    app.click("Play B");
    let levels = |app: &mut TestApp, message: Option<[u8; 3]>| {
        app.console(message.as_slice());
        app.listen_for(0.4);
        let heard = &app.listen_for(0.2)[0];
        [300.0, 500.0].map(|hz| tone(heard, hz))
    };
    let [full_a, full_b] = levels(&mut app, None);
    for lever in [LEVER, LEVER_BACK] {
        let [a, b] = levels(&mut app, Some(lever));
        assert!(a < full_a * 0.2 && (b / full_b - 1.0).abs() < 0.01);
        // As long as it is not in the centre.
        assert!(levels(&mut app, None)[0] < full_a * 0.2);
        let [a, b] = levels(&mut app, Some(NO_LEVER));
        assert!((a / full_a - 1.0).abs() < 0.01 && (b / full_b - 1.0).abs() < 0.01);
    }
    let [a, b] = levels(&mut app, Some([0xB9, 0x03, 1]));
    assert!((a / full_a - 1.0).abs() < 0.01 && b < full_b * 0.2);
    levels(&mut app, Some([0xB9, 0x03, 0]));

    // The deck that leaves its side leaves the effects too, and the lever has to be moved again.
    levels(&mut app, Some(LEVER));
    app.console(&[[0x92, 0x08, 0x7F]]);
    let [a, _] = levels(&mut app, None);
    assert!((a / full_a - 1.0).abs() < 0.01);
    app.load("C", &tone_file(400.0));
    app.click("Play C");
    app.listen_for(0.4);
    let level = tone(&app.listen_for(0.2)[0], 400.0);
    assert!(level > full_a * 0.9, "{level}");
    app.console(&[NO_LEVER, LEVER]);
    app.listen_for(0.4);
    let heard = app.listen_for(0.2)[0].clone();
    assert!(tone(&heard, 400.0) < full_a * 0.3);
    assert!(tone(&heard, 300.0) > full_a * 0.99);
}

/// EFX-4
#[test]
fn tails_die_away_by_themselves() {
    for effect in [ECHO, REVERB] {
        for closing in ["lever", "volume", "pause", "effect"] {
            let mut app = start(&tone_file(300.0));
            app.console(&button(effect));
            app.console(&[LEVER]);
            app.click("Play A");
            app.listen_for(2.0);
            match closing {
                "volume" => app.console(&[[0xB0, 0x1C, 0]]),
                "pause" => app.click("Pause A"),
                "effect" => {
                    app.console(&button(LOW_PASS));
                    app.console(&[NO_LEVER]);
                    app.click("Pause A");
                }
                _ => {
                    app.console(&[NO_LEVER]);
                    app.click("Pause A");
                }
            }
            app.listen_for(0.1);
            let heard = app.listen_for(20.0)[0].clone();
            let start = loudness(part(&heard, 0.0, 0.2));
            assert!(start > 0.005, "{effect}, {closing}: {start}");
            assert!(loudness(part(&heard, 2.0, 2.5)) < start * 0.3);
            // In the end there is nothing at all.
            assert_eq!(peak(part(&heard, 19.0, 20.0)), 0.0, "{effect}, {closing}");
        }
    }
}

/// EFX-5
#[test]
fn effects_are_chosen_from_the_console() {
    let mut app = start(&tone_file(300.0));
    let lit = |app: &mut TestApp| -> Vec<Option<bool>> {
        let sent = app.sent_to_console();
        let light = |effect| light(&sent, 0x98 + effect as u8 / 3, effect as u8);
        (0..6)
            .map(|effect| light(effect).map(|value| value == 0x7F))
            .collect()
    };
    let (on, off) = (Some(true), Some(false));
    assert_eq!(lit(&mut app), [off, off, off, on, off, off]);
    app.console(&button(REVERB));
    assert_eq!(lit(&mut app), [None, None, None, off, on, None]);
    app.console(&button(REVERB));
    assert_eq!(lit(&mut app), [None; 6]);
    app.console(&[SHIFT]);
    app.console(&button(HIGH_PASS));
    app.console(&button(PHASER));
    app.console(&button(REVERB));
    app.console(&[NO_SHIFT]);
    assert_eq!(lit(&mut app), [on, None, None, None, off, on]);
    app.console(&button(FLANGER));
    assert_eq!(lit(&mut app), [off, None, on, None, None, off]);

    // While a lever is on, the light goes on and off.
    app.console(&[LEVER]);
    let changes = (0..60).filter(|_| {
        app.play_along(1.0 / 60.0);
        lit(&mut app)[FLANGER].is_some()
    });
    let changes = changes.count();
    assert!((3..=5).contains(&changes), "{changes}");
    app.console(&[NO_LEVER]);
    lit(&mut app);
    app.play_along(1.0);
    assert_eq!(lit(&mut app), [None; 6]);

    // Both are heard together: only what is between two filters is left.
    let ends = Sound::new(SAMPLE_RATE, 1, 20.0, |_, time| {
        sine(50.0, 0.2, time) + sine(12_000.0, 0.2, time)
    });
    let mut app = start(&ends.write_wav("ends.wav"));
    app.console(&button(HIGH_PASS));
    app.console(&[SHIFT]);
    app.console(&button(LOW_PASS));
    app.console(&[NO_SHIFT]);
    app.console(&WET);
    app.console(&[LEVER]);
    app.click("Play A");
    app.listen_for(1.0);
    assert!(peak(&app.listen_for(0.5)[0]) < 0.01);
}

/// EFX-6
#[test]
fn no_effect_leaves_the_sound_alone() {
    let file = song_file(SAMPLE_RATE, 120.0, 0.1);
    let mut plain = start(&file);
    let mut other = start(&file);
    // Every effect is chosen, and has been used.
    other.console(&[SHIFT]);
    for effect in [HIGH_PASS, LOW_PASS, FLANGER, REVERB, PHASER] {
        other.console(&button(effect));
    }
    other.console(&[NO_SHIFT]);
    let same = |plain: &mut TestApp, other: &mut TestApp, seconds| {
        let (plain, other) = (plain.listen_for(seconds), other.listen_for(seconds));
        (plain[0] == other[0], plain[2] == other[2])
    };
    for app in [&mut plain, &mut other] {
        // Also in the headphones.
        app.console(&[[0x90, 0x1B, 0x7F]]);
        app.click("Play A");
    }
    assert_eq!(same(&mut plain, &mut other, 2.0), (true, true));
    other.console(&[LEVER]);
    // The headphones hear the deck as it is.
    assert_eq!(same(&mut plain, &mut other, 1.0), (false, true));
    other.console(&[NO_LEVER]);
    same(&mut plain, &mut other, 15.0);
    assert_eq!(same(&mut plain, &mut other, 2.0), (true, true));

    // With Wet/Dry at zero the lever does nothing, once the change is over.
    let mut dry = start(&file);
    dry.console(&DRY);
    dry.click("Play A");
    let mut plain = start(&file);
    plain.click("Play A");
    assert!(same(&mut plain, &mut dry, 0.5).0);
    dry.console(&[LEVER]);
    assert!(same(&mut plain, &mut dry, 1.0).0);
}

/// EFX-7
#[test]
fn effects_make_no_clicks() {
    // At 200 Hz a click would be the steepest thing around.
    let hz = 200.0;
    for effect in 0..6 {
        let mut app = start(&tone_file(hz));
        app.console(&button(effect));
        app.click("Play A");
        let mut heard = app.listen_for(0.2)[0].clone();
        let mut touch = |messages: &[[u8; 3]], seconds: f32| {
            app.console(messages);
            heard.extend(&app.listen_for(seconds)[0]);
        };
        touch(&[LEVER], 0.313);
        touch(&WET, 0.2);
        touch(&[[0xB8, 0x05, 0x01]], 0.417);
        touch(&[[0xB8, 0x05, 0x7E]], 0.417);
        // The tempo moves the echoes.
        touch(&[[0xB0, 0x09, 80], [0xB0, 0x29, 0]], 0.3);
        touch(&[[0xB0, 0x09, 64], [0xB0, 0x29, 0]], 0.3);
        touch(&[NO_LEVER], 0.05);
        touch(&[LEVER], 0.2);
        touch(&DRY, 0.2);
        touch(&WET, 0.2);
        touch(&button((effect + 1) % 6), 0.3);
        touch(&button((effect + 2) % 6), 0.3);
        touch(&button(effect), 0.3);
        touch(&[NO_LEVER], 0.7);
        // Sounds that meet can be louder than one.
        assert_no_clicks(&heard, hz, 0.25 * 2.5);
    }
}

/// EFX-8
#[test]
fn effects_can_be_used_from_the_window() {
    let mut app = start(&tone_file(300.0));
    // In the middle of the mixer, three in a row, as on the console.
    for row in [
        ["Cue A", "High Pass", "Low Pass", "Flanger", "Cue B"],
        ["Cue A", "Echo", "Reverb", "Phaser", "Cue B"],
    ] {
        assert!(row.windows(2).all(|pair| app.is_left_of(pair[0], pair[1])));
    }
    assert!(app.is_left_of("Effects A", "Effects B"));
    app.click("Play A");
    let light = |app: &mut TestApp, effect: usize| {
        let sent = app.sent_to_console();
        light(&sent, 0x98 + effect as u8 / 3, effect as u8)
    };
    app.sent_to_console();
    app.click("Low Pass");
    assert_eq!(light(&mut app, LOW_PASS), Some(0x7F));
    app.turn("Wet/Dry", 200.0);
    assert_eq!(app.knob("Wet/Dry"), 1.0);
    app.click("Shorter effects");
    app.click("Shorter effects");
    assert!(app.shows("1/4 beat"));
    app.click("Shorter effects");
    assert!(app.shows("1/4 beat"));
    let level = |app: &mut TestApp| {
        app.listen_for(0.4);
        tone(&app.listen_for(0.2)[0], 300.0)
    };
    assert!((level(&mut app) - 0.25).abs() < 0.005);
    app.click("Effects A");
    assert!(level(&mut app) < 0.05);
    // The lever goes back to the centre: the window follows.
    app.console(&[LEVER, NO_LEVER]);
    assert!((level(&mut app) - 0.25).abs() < 0.005);
    app.console(&[LEVER]);
    assert!(level(&mut app) < 0.05);
    app.click("Effects A");
    assert!((level(&mut app) - 0.25).abs() < 0.005);

    // What is done on the console is seen in the window.
    app.console(&[[0xB8, 0x04, 0], [0xB9, 0x04, 0]]);
    assert_eq!(app.knob("Wet/Dry"), 0.0);
    app.console(&[[0xB8, 0x05, 0x03], [0xB9, 0x05, 0x03]]);
    assert!(app.shows("2 beats"));
    for name in NAMES {
        assert!(app.is_enabled(name));
    }

    // Another sound card finds everything as it was.
    app.console(&WET);
    set_beats(&mut app, "1/4 beat");
    app.click("Effects A");
    app.choose_device(MONITOR);
    app.click("Play A");
    assert!(level(&mut app) < 0.05);
    // Without the console nobody would bring the lever back.
    app.set_console(false);
    app.wait_seconds(3);
    assert!((level(&mut app) - 0.25).abs() < 0.005);
}

/// EFX-9
#[test]
fn effects_stay_under_control() {
    // The loudest track there can be, in every effect at once.
    let loud = Sound::new(SAMPLE_RATE, 1, 20.0, |_, time| {
        if (time * 60.0).fract() < 0.5 {
            1.0
        } else {
            -1.0
        }
    });
    let loud = loud.write_wav("loud.wav");
    for (wet, steps) in [(WET, 0x7B), (WET, 0x05), ([[0xB8, 0x04, 64]; 2], 0x01)] {
        let mut app = start(&loud);
        app.console(&[SHIFT]);
        for effect in [FLANGER, REVERB, PHASER] {
            app.console(&button(effect));
        }
        app.console(&[NO_SHIFT]);
        app.console(&wet);
        app.console(&[[0xB8, 0x05, steps], LEVER]);
        // A low volume, to see what is below the limiter.
        app.console(&[[0xBE, 0x23, 4]]);
        app.click("Play A");
        app.listen_for(5.0);
        let first = peak(&app.listen_for(5.0)[0]);
        let last = peak(&app.listen_for(8.0)[0]);
        assert!(first < 0.5 && last < first * 1.2 + 0.01, "{first}, {last}");
        app.console(&[NO_LEVER]);
        app.click("Pause A");
        // The longest echo comes back every four seconds, a little more than half as loud.
        app.listen_for(140.0);
        assert_eq!(peak(&app.listen_for(1.0)[0]), 0.0);
    }
}
