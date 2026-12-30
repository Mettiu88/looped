# Console

## What it does

Controls looped from the Numark Mixtrack Platinum FX: a whole mix can be done without touching the mouse. The [Mixtrack Pro FX](mixtrack-pro-fx.md) works in the same way, but for what its sheet says. This sheet covers connection, decks and mixer. The rest is described with each feature: [library](library.md#from-the-console), [pads and loops](cues-and-loops.md#on-the-console), [scratch](scratch.md), [four decks](four-decks.md), [effects](effects.md#on-the-console), [screens](screens.md).

## Behaviour

### Connection

- The console is looked for at startup and with Refresh, together with its sound card, and [by itself](settings.md#when-a-cable-comes-loose) once a second. The window says whether its controls are connected and which model it is, or why not.
- If it is unplugged, the window says so and everything can still be done with the mouse.
- On connection the console is asked for the position of its faders and knobs, and the window takes them. If it does not answer, each control is aligned the first time it is moved.

### Controls

| On the console, for each deck | What it does |
|---|---|
| Play/Pause | Plays and pauses |
| Cue | Paused: marks the current point and plays from there while held, then goes back. Playing: goes back to the marked point and pauses |
| Tempo fader | Tempo, within the range chosen in the window |
| Pitch bend − and + | Slow down and push, while held |
| Edge of the jog wheel, playing | Pushes or slows down, more the faster it is turned |
| Edge of the jog wheel, paused | Moves the track with precision, in silence |
| Top of the jog wheel | [Scratches](scratch.md) |
| Gain, high, mid, low, filter, volume | The same controls in the window |
| Headphone button | Cue of the deck in the headphones |

| For everything | What it does |
|---|---|
| Crossfader, master volume | The same controls in the window |
| Cue mix, headphone volume | The same controls in the window |

- **The console always wins:** when a control is moved, the window goes at once to where the console is. The change is gradual, so it makes no clicks, but it can be heard if that control had been moved with the mouse meanwhile.
- Window and console always show the same state, whichever was used.
- The console also works while the window is covered or minimised. Minimised, it reacts up to a tenth of a second later. Jog wheels and crossfader are as quick as ever.

### Cue point

Each deck has one point to go back to, at the beginning when a track is loaded. It is what the Cue button of any DJ console does, and it is needed to start a track on the beat. Pressing Play while Cue is held, the track goes on and Cue can be released. In the window it has its own button, "Cue point", and a mark on the waveforms.

### Lights

- Play, Cue and headphone buttons are lit when active, dim otherwise.
- The level meters of the console show the level of each deck, like those in the window.
- On exit the lights go back to rest.

## Not included

Consoles other than these two, mapping chosen by the user.

## Acceptance criteria

The tests are in `crates/looped/tests/e2e/console.rs`, with a console that exists only in memory: they send the messages of the real one and read the lights.

| ID | Criterion | End-to-end test |
|---|---|---|
| CON-1 | The console is found at startup and with Refresh, and the window tells whether it is connected | `the_console_is_found` |
| CON-2 | Unplugging it is reported and leaves the mouse working | `the_mouse_still_works_without_the_console` |
| CON-3 | Play starts and pauses its deck | `play_works_from_the_console` |
| CON-4 | Every fader and knob moves the same control in the window and changes the sound, up to both ends | `faders_and_knobs_move_the_window` |
| CON-5 | The tempo fader covers the chosen range, with the full precision of the console | `the_tempo_fader_covers_the_range` |
| CON-6 | Pitch bend acts while held | `pitch_bend_acts_while_held` |
| CON-7 | The jog wheel pushes a playing track and moves a paused one in silence | `the_jog_wheel_moves_the_track` |
| CON-8 | Cue marks a point, plays from it while held and goes back to it, from console and window | `cue_goes_back_to_its_point` |
| CON-9 | The positions sent by the console on connection are taken by the window | `the_window_takes_the_positions_of_the_console` |
| CON-10 | Lights and meters follow the state, also when it changes in the window | `lights_follow_the_state` |
| CON-11 | Everything works while the window is minimised | `the_console_works_with_the_window_minimised` |
| CON-12 | Messages unknown or incomplete are ignored | `unknown_messages_are_ignored` |
