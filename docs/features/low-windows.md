# Low windows

## What it does

Makes looped fit on the screen of a laptop, with every control in sight, and gives the library more room when a track has to be chosen.

## Behaviour

### Which screens

The smallest window goes from 1160 × 940 points to **1160 × 640**. Points are the pixels of the screen divided by the scale of Windows. Taskbar and title of the window take about 80 of them.

| Screen | Points | Left for looped |
|---|---|---|
| 1920 × 1080 at 150% | 1280 × 720 | 1280 × 640 |
| 1366 × 768 at 100% | 1366 × 768 | 1366 × 688 |
| 1920 × 1200 at 150% | 1280 × 800 | 1280 × 720 |
| 1920 × 1080 at 125% | 1536 × 864 | 1536 × 784 |
| 1920 × 1200 at 125% | 1536 × 960 | 1536 × 880 |

The first time, looped opens at 1160 × 1080 points as ever, or lower if the screen is: the window is never higher than the room there is.

### The low layout

In a window lower than **940 points** decks and mixer take less height. From 940 nothing changes. The layout only depends on the height of the window: there is nothing to choose.

| Part | From 940 | Below |
|---|---|---|
| Large waveforms, all together | 110 to 164 | 94 to 164 |
| Heading of a deck | 172 | 136: lower whole track and pads |
| Decks and mixer | 340 | 236 |
| Library | The rest | The rest, at least 118: two tracks |

- **Deck:** Cue point is beside Play, not below it, and both are smaller. The tempo fader is shorter, and its buttons − and + still make the smallest steps.
- **Mixer:** the knobs have their name beside them. Volumes are shorter. The effects lose the titles of their groups, not their buttons.
- **The crossfader** is still 200 points long.
- No control disappears, and none gets a different name, hint or key. Text is never smaller than elsewhere in looped.
- What the window gains in height goes first to the library, up to five tracks, then to the waveforms, then to the library again.

### The large library

- A button at the right end of the bar of the library, **Large library**, with two arrows, hides decks and mixer and gives their room to the library: about ten more tracks in a low window. Pressed again, it brings them back.
- Waveforms, headings and pads stay in sight, so it is clear what plays and how long is left. A track is loaded as ever, by dragging it or with [the keys](keyboard.md).
- Music, console and keys go on as before. Whatever the mouse was holding in decks and mixer is released.
- It is there at any height. It is off at every start: nobody should have to look for Play.

### When there is something more

- **Sampler:** at the lowest heights there is no room for both. When less than two tracks would be left, the sampler takes the place of the library until it is closed. Sounds are then loaded with the button of their slot, or dropped from a folder of Windows. With Large library on there is room for both.
- **Errors and warnings** below the top bar take their line from the waveforms, not from the library.
- **Preferences** and the [list of the keys](choosing-keys.md) are as high as the window allows, and scroll.

### Jog wheels

The [wheels](jogs.md) follow the same rule as ever: from 1400 points of width. In the low layout they are from 172 to 192 points across. So a laptop with 1536 points of width has them, and one with 1280 or 1366 does not: beside the mixer there would be room for about 120 points, too few to scratch.

**Below 1400 points of width, at any height, the track is scratched on its large waveform.** A small **Scratch** button beside the letter of each chosen deck, on the waveform, is the same as the one below the wheels and the one of the console. Everything written in [scratching on the waveform](jogs.md#scratching-on-the-waveform) holds. From 1400 points the button is below the wheel, and not on the waveform.

## Not included

Windows narrower than 1160 points or lower than 640, making everything smaller or larger, choosing which parts to show, a layout for touch screens, jog wheels below 1400 points of width.

## Acceptance criteria

The tests are in `crates/looped/tests/e2e/low_windows.rs`.

| ID | Criterion | End-to-end test |
|---|---|---|
| LOW-1 | At 1160 × 640, with four tracks and long titles, nothing overlaps or is cut, and the library shows two tracks | `everything_fits_in_a_low_window` |
| LOW-2 | Every control of the usual layout is in the low one, with the same name, and works | `no_control_disappears` |
| LOW-3 | From 940 points of height everything is where it was, but for the Scratch buttons on the waveforms | `high_windows_do_not_change` |
| LOW-4 | Passing from one layout to the other while playing changes neither sound nor values, and leaves nothing held | `changing_layout_does_not_touch_the_mix` |
| LOW-5 | Large library shows more tracks, one can be loaded from there, and music, console and keys go on. It is off at the next start | `the_library_can_be_enlarged` |
| LOW-6 | With the sampler open, or with a warning, nothing overlaps or is cut at the smallest size | `sampler_and_warnings_fit_in_a_low_window` |
| LOW-7 | Preferences and list of the keys can be used to the end at the smallest size | `the_preferences_scroll_in_a_low_window` |
| LOW-8 | At 1400 × 640 there are wheels at least 170 points across, and they scratch | `low_windows_have_wheels_too` |
| LOW-9 | Below 1400 points of width the waveform of a chosen deck is scratched with its Scratch button on, which agrees with the console, and does nothing with it off | `narrow_windows_scratch_on_the_waveform` |
| LOW-10 | The window opens no higher than the screen, and later its height is up to the user | `the_window_is_not_higher_than_the_screen` |

How it looks and how easy the smaller controls are to take with a trackpad is a manual check, on a real laptop.
