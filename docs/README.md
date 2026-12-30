# Documentation

Start from [architecture](technical/architecture.md) to understand the code, and from [CONTRIBUTING](../CONTRIBUTING.md) to change it. The guide for users is in the [website](../website/content/guide).

## Features

What each feature does, its limits, and the criteria that its tests check.

| Decks and mixer | Sound | Library | Program |
|---|---|---|---|
| [Playing tracks](features/tracks.md) | [Key lock](features/key-lock.md) | [Library](features/library.md) | [Sound card](features/output-device.md) |
| [Mixing](features/mixing.md) | [Effects](features/effects.md) | [Library for the night](features/library-for-the-night.md) | [Console](features/console.md), [Mixtrack Pro FX](features/mixtrack-pro-fx.md) |
| [Mixer and headphones](features/mixer.md) | [Sampler](features/sampler.md) | [Key and loudness](features/key-and-loudness.md) | [Screens and Fader Cuts](features/screens.md) |
| [Tempo](features/tempo.md) | [Ready-made sounds](features/ready-made-sounds.md) | | [Look of the window](features/look.md) |
| [BPM, beat grid and SYNC](features/beat-grid.md) | [Scratch](features/scratch.md) | | [Settings and reconnection](features/settings.md) |
| [Hot cues and loops](features/cues-and-loops.md) | [Recording](features/recording.md) | [Prelisten](features/prelisten.md) | [Preferences](features/preferences.md) |
| [Waveforms](features/waveforms.md) | [Jog wheels in the window](features/jogs.md) | | [Installer and updates](features/updates.md) |
| [Four decks](features/four-decks.md) | | [Low windows and large library](features/low-windows.md), [library at a glance](features/library-at-a-glance.md) | [Keyboard shortcuts](features/keyboard.md), [choosing the keys](features/choosing-keys.md) |

A new feature starts from [the template](features/_template.md).

## Technical documents

How the code works.

| Document | Code |
|---|---|
| [Architecture](technical/architecture.md) | Everything: blocks, threads, main choices |
| [Engine](technical/engine.md) | `crates/looped-engine` |
| [Audio output](technical/audio-output.md) | `crates/looped/src/audio/` |
| [Loading tracks](technical/loading.md) | `loader.rs`, `desktop.rs` |
| [Waveforms](technical/waveforms.md) | `waveform.rs`, `waveform_view.rs` |
| [Beats](technical/beats.md) | `beats/`, `database.rs` |
| [Key and loudness](technical/key-and-loudness.md) | `key.rs`, `key/`, `loudness.rs` |
| [Cues and loops](technical/cues-and-loops.md) | `app/cues.rs`, `pads.rs`, `points.rs`, `serato_tags.rs` |
| [Sampler](technical/sampler.md) | `sampler.rs`, `sounds.rs`, `sounds/` |
| [Recording](technical/recording.md) | `recorder.rs` |
| [Console](technical/console.md) | `console/` |
| [Library](technical/library.md) | `library/`, `prelisten.rs` |
| [Settings and connections](technical/settings.md) | `settings.rs`, `preferences.rs`, `app/connections.rs` |
| [Interface](technical/interface.md) | `app.rs`, `style.rs`, `icons.rs` and the controls |
| [Installer and updates](technical/updates.md) | `updates.rs`, `main.rs` |
| [Testing](technical/testing.md) | `crates/looped/tests/`, `.githooks/` |
| [Releasing](technical/releasing.md) | `.github/workflows/` |

Without another address, files are in `crates/looped/src/`.

Reference: [messages of the Mixtrack Platinum FX](technical/mixtrack-platinum-fx.md) and [of the Pro FX](technical/mixtrack-pro-fx.md), [files of Serato](technical/serato-files.md).
