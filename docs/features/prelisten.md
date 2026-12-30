# Prelisten

## What it does

Lets you hear a track of the library in the headphones without loading it, so that both decks stay free. The audience never hears it.

## Behaviour

- **To begin:** the button with the headphones in the [panel of the track](library-at-a-glance.md#the-panel-of-the-track), or the one that appears on a row under the mouse. The second one is there in windows of any size.
- **To jump:** a click on the wave in the panel. A line shows where it is. If the track is not being heard, it begins from there. A track without a wave has a plain bar, which works in the same way.
- **To stop:** the same button again. It also stops at the end of the track, when another track or another source is selected, or when that track is loaded on a deck. A search does not stop it.
- One track at a time: a new one takes the place of the one before.
- It begins as soon as the file has been read, in the background. Until then the button shows that it is waiting, and pressing it gives up.
- It is heard at its own tempo, brought to the same loudness as the others if Auto gain is on when it begins. The Headphones knob changes its volume and, as for the decks, the Cue/Mix knob must not be all the way to Mix.
- It is heard together with the decks that have their headphone button on.
- Starting, jumping and stopping make no clicks.
- It never counts as [played](library-for-the-night.md#already-played), and is not in the recording.
- **It needs a sound card with four outputs.** Without one the button is off, and says why. If the sound card goes away the prelisten stops, and does not start again by itself.
- Tracks whose file is not there, or longer than 30 minutes, cannot be heard. The button or the bar of the library says why.

## Not included

Starting it from the console, changing its tempo, SYNC, listening on the main outputs, more than one track at a time.

## Acceptance criteria

The tests are in `crates/looped/tests/e2e/prelisten.rs`.

| ID | Criterion | End-to-end test |
|---|---|---|
| PRE-1 | A track is heard on outputs 3 and 4, and outputs 1 and 2 stay as they were | `a_track_is_heard_only_in_the_headphones` |
| PRE-2 | A click on the wave jumps there, without clicks | `the_prelisten_jumps` |
| PRE-3 | It stops with its button, at the end, with another selection and when the track is loaded | `the_prelisten_stops` |
| PRE-4 | Another track takes its place, also while the first is still being read | `one_track_at_a_time_is_heard` |
| PRE-5 | Without four outputs the button is off and says why. Losing the sound card stops it | `the_prelisten_needs_four_outputs` |
| PRE-6 | It is not marked as played, and is not recorded | `the_prelisten_leaves_no_trace` |
| PRE-7 | A file that cannot be read says so, and the music goes on | `a_broken_file_is_not_heard` |
