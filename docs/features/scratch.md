# Scratch

## What it does

With a hand on the platter the track is held as if it were a record: it stops, goes back and forth, and is heard doing so. The edge of the wheel still pushes and slows down, and Shift with the wheel goes quickly through the track. This sheet is about the console: with the mouse there are the [jog wheels in the window](jogs.md).

## Behaviour

### The three uses of the wheel

| On the console | What it does |
|---|---|
| Top of the platter touched, Scratch lit | The track follows the hand, and is heard, whether it was playing or paused |
| Edge turned, or Scratch off | Pushes or slows down a playing track, moves a paused one with precision and in silence |
| Shift held, wheel turned | Goes quickly through the track: a turn is 30 seconds |
| Scratch button | Turns scratching on and off for its deck. It is on at startup, and lit when on |

### Scratching

- A turn of the wheel is a turn of a record at 33 1/3: 1.8 seconds of track, whatever the tempo.
- Speed and pitch are those of the hand, forwards and backwards. Held still, the track is silent.
- **On release** the track goes on from where it is: at its tempo if it was playing, paused if it was paused.
- **Backspin:** released while the wheel is still turning fast, the track follows it until it slows down, and only then goes on.
- Below a tenth of the original speed the track fades out, so that stopping makes no noise.
- The console can lose the touch for a few hundredths of a second in the middle of a movement: it must not be heard.
- At the beginning and at the end the track stops, and comes back when the hand does.
- Play pressed while the platter is held decides what happens on release. Cue, hot cues and beat jump move the track under the hand. A track loaded meanwhile is held too.
- In a loop the hand is free to go beyond its two ends. On release past its end, the loop takes the track back inside.
- The beats of the two decks are not in time any more afterwards: SYNC brings them back.
- If the console is unplugged while the platter is held, it counts as released.

### Going quickly through the track

It works playing and paused. While playing, short pieces are heard, as with a CD player, without clicks. It stops at the two ends of the track, and going out of a loop leaves it.

### How fast it answers

The console sends a step every 3 ms while the wheel turns. Wheel and crossfader go [straight to the engine](../technical/architecture.md#window-and-console), without waiting for the window. The track follows the wheel smoothly rather than step by step, which adds 12 to 15 ms.

The delay of the sound card remains, and is most of the total: see [console](../technical/console.md#delay). Slow and medium movements feel natural. In very fast scratches the sound may be felt to come after the hand.

## Not included

Slip mode (the track going on silently under the scratch), slow start and stop like a turntable, scratching the sampler, ASIO.

## Acceptance criteria

| ID | Criterion | End-to-end test |
|---|---|---|
| SCT-1 | A touched track stops, and follows the wheel in both directions at its speed and pitch | `the_track_follows_the_hand` |
| SCT-2 | After any movement the track is exactly where the steps have brought it | `the_wheel_does_not_drift` |
| SCT-3 | A paused track is heard while scratched, and is paused again on release | `a_paused_track_can_be_scratched` |
| SCT-4 | Touching, holding still, turning back and releasing make no clicks | `scratching_makes_no_clicks` |
| SCT-5 | On release a playing track goes on at its tempo, after a backspin only when the wheel slows down. A touch lost for a moment is not a release | `the_track_goes_on_after_the_hand` |
| SCT-6 | Both ends of the track, loops, jumps, Play and loading work while the platter is held | `the_deck_works_under_the_hand` |
| SCT-7 | The Scratch button turns it on and off, with its light. Off, the wheel pushes even if touched | `scratching_can_be_turned_off` |
| SCT-8 | With Shift the wheel goes quickly through the track, playing and paused | `shift_goes_quickly_through_the_track` |
| SCT-9 | Wheel and crossfader act on the sound even while the window is busy, and the window then agrees | `the_hands_do_not_wait_for_the_window` |
| SCT-10 | Unplugging the console releases the platter | `the_platter_is_released_without_the_console` |
