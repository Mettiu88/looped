# Testing

The rules are in [CONTRIBUTING.md](../../CONTRIBUTING.md). Hardware sits behind traits, so the tests run the real application with fake hardware: a test of the engine alone would not notice a button connected to the wrong command.

| Kind | Where | What it verifies | When it runs |
|---|---|---|---|
| Unit | Next to the code, in `mod tests` | Logic of a single part | Every commit |
| End-to-end | `crates/looped/tests/e2e/`, one file per feature | From the click to the samples sent to the device | Every commit |
| Device | `crates/looped/tests/device.rs` | The real sound card, mixing four decks with key lock and every effect, a loop, a scratch with console and mouse together and all the samples, while recording, master and headphones closed, for 5 minutes | By hand, after changes to the audio output |
| Manual | [List of checks](releasing.md#manual-checks) | Sound, feel, real console | Before a release |

## End-to-end tests

`TestApp` in `support.rs` runs the real `App` without opening a window, through `egui_kittest`, on sound cards and a console that exist only in memory with a folder dialog that answers by itself, updates that come from nowhere and a clock that the test moves with `pass_minutes`. The library of Serato is a small database written by the test. Audio files are real: the tests write WAV and AIFF, and `tests/fixtures/` holds the formats that need an encoder. Tests that start without data of their own have Auto gain off, because they compare what is heard with their files, and the sampler empty; those of `key_and_loudness.rs` start with it on. A test acts like a user and checks what the user would see and hear:

```rust
let mut app = TestApp::start(&[MONITOR, CONSOLE]);
app.load("A", &tone_file(220.0));
app.click("Play A");
app.drag("Crossfader", 1.0);
app.listen(); // lets the change complete
assert!(tone(&app.listen()[0], 220.0) < 0.001);
```

| Action | Check |
|---|---|
| `click`, `drag`, `choose_device`, `load`, `drop_file` | `shows`, `meter`, `is_enabled`: what the window says |
| `set_devices`, `set_broken`, `unplug`, `report_dropout` | `playing_on`: device in use |
| `open`: starts with what is remembered in a folder. `sleep`: the computer sleeps | `is_selected`: whether a button is lit |
| `click_fader`, `double_click` | `tempo`: value of the fader |
| `mouse_down`, `move_mouse`, `mouse_up` at a point `around` a jog wheel. `set_behind`: another window is in front | `knob`: where its mark is |
| `press_key`, `key_down`, `key_up`, `press_key_with`: with Shift, Ctrl or Alt. `key_at`: on another layout | `move_mouse_over`, then `shows`: the hint of a button |
| `turn`, `hold_knob`, `hover_knob` | `knob`, `knob_text`: position and text of a knob. `written`: how many things say exactly a text |
| `resize`, `set_screen`. `click_there`: with the mouse, where the control is drawn | `assert_everything_fits`: nothing is cut or over something else. `controls`: everything that can be used. `colours`: those drawn in the place of a control. `draws`: whether a text is drawn. `labels`: everything that is only written |
| `add_folder`, `search`, `drag_track` | `listed`, `selected`, `source`: what the library shows |
| `load_with_beats`: waits for the analysis too | `picture`: also the lines of the grid, hot cues and loops |
| `drop_on`, `choose_file`: sounds for the sampler | `is_enabled`: only full slots can be played |
| `right_click`, `write`, `choose_columns` | `is_left_of`, `is_above`: controls do not overlap |
| `press`, `hover`, `release`, `turn_wheel` | `picture`: what is drawn in a waveform, with the height of each colour at any point |
| `console`, `send_from_console`, `set_console`: messages from the console, and its cable. The second does not update the window, as if it were stuck | `sent_to_console`: its lights |
| `disk.faults`: a disk that stands still or is full | The files, in `disk.folder` |
| `play_along`: sound and window go on together | The sound heard meanwhile |
| `play_along_minimised`: the same with nothing drawn, in real time | The sound heard meanwhile |
| `wait_seconds` | `listen`: next half second of audio, per channel. `tone` and `peak` measure it |

To know where a deck is, `cues_and_loops.rs` plays a song with some noise in it, different at every moment, and looks for what it hears in a recording made through the app. The precision is that of a frame.

They do not cover `main.rs`, the real folder dialog, dragging from Explorer, cpal, midir, the graphics card or real time: those are left to device and manual checks.

To add a feature: create `tests/e2e/<feature>.rs`, declare it in `main.rs`, and name the criterion above each test (`/// MIX-2`).

## Device test

Run it with the PC otherwise idle. Dropouts are counted on the audio thread, but the longest stall is measured by the test's own thread, which has normal priority: under heavy load it can be late even when the audio is not.

Run it with:

```sh
cargo test -p looped --test device -- --ignored --nocapture
```

## GitHub

The [checks](../../.github/workflows/ci.yml) run formatting, clippy and all the tests on Windows, for every pull request and every change to `main`.

## Git hooks

Enabled with `git config core.hooksPath .githooks`.

- `pre-commit`: if the commit touches code, runs formatting, clippy and all the tests. It refuses to run when some code changes are not staged, because it would test something other than what is being committed.
- `commit-msg`: if `crates/` changes and `docs/` does not, requires a line `No-docs: <reason>`.

They cannot tell whether tests and documents are good: that is up to the review.
