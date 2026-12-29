# Look of the window

## What it does

Makes the window clear to learn and pleasant to use in the dark: greys, solid controls that look like those of a console, a colour for each deck.

## Behaviour

### Colours

| Deck | Colour |
|---|---|
| A | Blue |
| B | Orange |
| C | Violet |
| D | Yellow |

- The colour of a deck is on everything that belongs to it: letter, Play, faders, knobs, headphones, effects, and the mark beside its track in the library.
- The waveforms have colours of their own, which tell bass, mids and treble apart. The letter beside each one has the colour of its deck.
- Hot cues keep the colours chosen by the user.
- States are never shown by colour alone: a button that is on is also filled.

### Controls

- **Knobs** have a body, a hand and an arc that shows how far they are from their place. While one is turned, or under the mouse, its value takes the place of its name.
- **Faders** have a cap, notches, and the part below the cap coloured. On the tempo nothing is filled, and the notch of 0% is evident.
- **Master** is a short fader lying down, beside its level.
- **Crossfader:** 200 points long, in the centre. Cue/Mix and Phones are below it, between the headphones buttons of the two decks.
- **Levels** are green, yellow and red, in segments. Yellow begins at −3 dB and red at 0 dB, which is at four fifths of the bar: a track at its normal level stays around the middle, in the window and on the console. For the mix, the last segment is red while the limiter works.
- Faders and knobs that wait for the console are dimmed.

### Icons

| Control | What is shown |
|---|---|
| Play | A large round button with the play or pause sign |
| Cue point | A round button with its sign |
| Headphones of a deck | Headphones and the letter |
| Effects of a deck | Stars and the letter, under "Send to effects" |
| Load, key lock, quantise, push and slow down, recordings, refresh | Icon only |
| SYNC, Rec, Sampler, Grid | Icon and word |

Greyed buttons cannot be used at that moment. With the mouse over it, every button says its name and what it is for. Screen readers get the name too. Icons are drawn by us: no other program's icons are used.

### Places

- **Top bar:** sound card, console, master with its level, sampler, quantise, recording. A green light says that the console works, another one that the sound does. While recording, the time is on the red button. Errors and warnings appear below the bar, only when there are any.
- **Heading of a deck:** title and artist, time left and BPM in large figures, whole track, pads. Below them, smaller, are the time gone by and the BPM of the track at 0%. A dot marks the time shown on the console: a click on the other one chooses it.
- **Grid** opens the corrections of the beat grid, which are seldom used: ×2, ÷2, BPM − and +, Beat 1 here, Tap, Reset. They take the place of the modes of the pads, and stay until Grid is pressed again, so that Tap can be used in time.
- **Mixer:** knobs, volume and level at the sides, effects in the middle, crossfader and headphones below them. From 1400 points of width it comes closer to the centre, and leaves room for the [jog wheels](jogs.md).
- **Library:** a button at its right end makes it [large](low-windows.md#the-large-library), in place of decks and mixer. Icons for the sources, and the letter of the deck beside the tracks that are loaded.

The window opens at 1160 × 1080 points. In a window 940 points high with the sampler open, the waveforms get a little lower, so that the library always has at least a track in sight. Below 940, and down to 640, decks and mixer are lower too: see [low windows](low-windows.md).

## Not included

Choosing among styles or colours, a light style, moving the panels or hiding other ones, covers of the albums, other layouts for larger screens, animations. The disc beside the title is a drawing, not a cover.

## Acceptance criteria

The tests are in `crates/looped/tests/e2e/look.rs`.

| ID | Criterion | End-to-end test |
|---|---|---|
| STY-1 | Everything that belongs to a deck has its colour, also after a change of deck | `each_deck_has_its_colour` |
| STY-2 | Every button with an icon has a name, shown under the mouse | `icons_say_their_name` |
| STY-3 | A knob shows its value while it is turned or under the mouse, its name otherwise | `knobs_show_their_value` |
| STY-4 | The crossfader goes from one end to the other in 200 points, with the knobs of the headphones below it and away from the levels | `the_crossfader_is_short` |
| STY-5 | Levels are green, yellow or red according to how loud they are | `levels_change_colour` |
| STY-6 | The panel of the grid opens, stays open while Tap is used, and closes | `the_grid_has_its_own_panel` |
| STY-7 | Loaded tracks are marked in the library with the letter of their deck | `loaded_tracks_are_marked` |
| STY-8 | At 1160 × 940 points, the smallest size with the usual layout, with four tracks and a long title, nothing overlaps or is cut | `everything_fits_in_a_small_window` |
