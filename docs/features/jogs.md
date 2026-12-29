# Jog wheels in the window

## What it does

A jog wheel for each side of the window, to scratch, push and place a track with the mouse. It turns while the track plays. A button beside it chooses between scratching and pushing, as on the console.

## Behaviour

### Where they are

- Each one is between the controls of its deck and the mixer. Knobs and volumes move towards the effects to make room.
- They need a window at least **1400 points** wide. There they are 180 points across, and grow with the window up to 288. In a [low window](low-windows.md) they are from 172 to 192. In a narrower window they are not shown, and everything stays where it is without them.
- Each one belongs to the [chosen deck](four-decks.md) of its side, with its colour and letter.

### What it shows

A mark turns with the track, once every 1.8 seconds of it, like a record at 33 1/3 and like the [screens](screens.md) of the console. It follows the real position: it stops in pause, goes back in a scratch and jumps with a hot cue. Without a track the wheel is dimmed and does nothing.

### Turning it

It is dragged around its centre, and the whole wheel does the same thing: there is no edge to aim at.

| | Scratch on | Scratch off |
|---|---|---|
| Playing | The track is held and follows the hand, and is heard | Pushes or slows down, more the faster it is turned |
| Paused | The same, and is paused again on release | Moves the track with precision, in silence |
| Mouse wheel over it | As with Scratch off | Pushes a playing track, moves a paused one: 5 ms for each notch |

- Clockwise is forwards. For the mouse wheel, forwards is away from the user.
- A turn is 1.8 seconds of track when scratching or paused, and a push of 0.1 seconds, as on the console.
- With Scratch on, everything written in [scratch](scratch.md#scratching) holds: pressing without moving stops the track, and letting go while turning fast makes a backspin.
- Once held, the wheel follows the mouse outside it too. Very close to the centre a small movement would be a large turn, so there it holds the track without turning it.
- The mouse wheel does nothing while the track is held or still spinning after a scratch.

### The Scratch button

- One for each wheel, below it. Without wheels it is on the large waveform of each chosen deck, beside its letter. It is lit when scratching is on.
- It is the **same state as the Scratch button of the console**, for each deck: pressing one lights up both. It is on at startup.
- Pressed while the wheel is held, it counts from the next time the wheel is taken.

### Scratching on the waveform

- With Scratch on, dragging the large waveform of a **playing** track scratches it: the sound under the mouse stays under the mouse. A straight movement is easier than a round one.
- With Scratch off it does nothing, and a paused track is [moved in silence](tempo.md#waveforms) as ever.
- It works on the waveforms of the chosen decks, in windows of any size: beside the letter, or below the wheel, the button says whether scratching is on.

### When something else happens

- **The console has precedence.** Touching its platter takes the track from the mouse, which has to let go and press again.
- If the side passes to its other deck, or the window is no longer in front, the wheel counts as released.
- If the window becomes too narrow while the wheel is held, it counts as released.

### How fast it answers

The console sends a step every 3 ms, while the mouse is read once for every redraw of the window: about every 16 ms on a screen at 60 Hz. So that these movements are not heard as steps, each is played at its own speed, 12 ms later: on a screen at 60 Hz the track is about 30 to 40 ms behind the mouse, before the delay of the sound card. Slow and medium scratches are the aim.

## Not included

Jog wheels in windows narrower than 1400 points, more than one hand at a time on the screen, going quickly through the track with the wheel, as the whole track in the window does it, covers on the wheel, choosing its sensitivity.

## Acceptance criteria

The tests are in `crates/looped/tests/e2e/jogs.rs`.

| ID | Criterion | End-to-end test |
|---|---|---|
| JOG-1 | From 1400 points there is a wheel for each side and nothing overlaps or is cut. Below, there is none, and the Scratch buttons are on the waveforms | `the_wheels_appear_where_there_is_room` |
| JOG-2 | The mark follows the track: playing, paused, scratched and after a jump | `the_mark_turns_with_the_track` |
| JOG-3 | With Scratch on the track follows the wheel in both directions, and on release goes on, or is paused again | `the_wheel_scratches` |
| JOG-4 | After any movement the track is where the turns have brought it, also outside the wheel, and the centre only holds it | `the_wheel_follows_the_mouse` |
| JOG-5 | With Scratch off the wheel pushes a playing track, and moves a paused one in silence | `the_wheel_pushes` |
| JOG-6 | The mouse wheel pushes or moves by 5 ms a notch, with Scratch on or off | `the_mouse_wheel_makes_small_corrections` |
| JOG-7 | The button and that of the console are always the same, for each deck | `the_scratch_button_agrees_with_the_console` |
| JOG-8 | Dragging the waveform of a playing track scratches it with Scratch on, and does nothing with Scratch off | `the_waveform_can_be_scratched` |
| JOG-9 | With the mouse read 60 times per second, scratching makes no clicks and a steady movement has a steady pitch | `scratching_with_the_mouse_is_smooth` |
| JOG-10 | The console takes the track from the mouse, and a change of deck or of window releases it | `the_wheel_never_stays_held` |

How a scratch feels and sounds with a real mouse is a manual check.
