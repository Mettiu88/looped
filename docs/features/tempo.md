# Tempo

## What it does

Changes the speed of each deck, and pushes or slows down a track for a moment. With these two controls, and the waveforms to look at, two tracks can be mixed in time by hand.

## Behaviour

### Tempo fader

- Each deck has a vertical fader with its value beside it, for example "+2.35%". It starts in the centre, at 0%. As on turntables and on the console, **down is faster**.
- **Range:** ±8% at the start, or ±16% and ±50%, chosen separately on each deck. A range that does not include the current tempo cannot be chosen, so changing range never changes the sound.
- **Fine adjustment:** − and + buttons change the tempo by 0.1%, the mouse wheel over the fader by 0.01%. The wheel moves the fader the way it turns: up is slower. A double click on the fader goes back to 0%.
- The pitch changes with the speed, as on a turntable. [Key lock](key-lock.md) keeps the pitch.
- The fader works while playing or paused, and without a track. It keeps its place when a track is loaded or the sound card changes, as a real fader would. Only a tempo set by [SYNC](beat-grid.md#sync) ends with its track.

### Push and slow down

- Two buttons on each deck, "Slow down" and "Push", change the speed by 4% **while they are held**, on top of the fader. On release the deck goes back to the tempo of the fader.
- Holding for one second moves the track by 40 ms compared to the other. While the deck is paused they do nothing.

### Waveforms

- The large waveforms show time **as it is heard**: a faster track looks shorter, a slower one longer. Push and slow down do not change the scale. Tracks brought to the same tempo have beats at the same distance, and aligned when they are in time.
- **Dragging a large waveform** moves a paused track with precision, to place a beat under the centre line. It makes no sound. While the deck plays, dragging [scratches](jogs.md#scratching-on-the-waveform) where the window is wide enough for the jog wheels, and otherwise does nothing: push and slow down are there for that.
- Times and the waveform of the whole track do not change: they refer to the track at its original speed.

## Not included

Sound while dragging a paused track, spinning down like a turntable, reverse, keyboard shortcuts.

## Acceptance criteria

The tests are in `crates/looped/tests/e2e/tempo.rs`.

| ID | Criterion | End-to-end test |
|---|---|---|
| TMP-1 | At 0% nothing changes; moving the fader changes speed and pitch by the value shown, on that deck only | `the_fader_changes_speed_and_pitch` |
| TMP-2 | Down is faster, and the ends of the fader are the ends of the range | `the_fader_covers_the_range` |
| TMP-3 | Changing range does not change the tempo, and a range too small for it cannot be chosen | `changing_range_keeps_the_tempo` |
| TMP-4 | Buttons and wheel make fine adjustments within the range, a double click goes back to 0% | `the_tempo_can_be_finely_adjusted` |
| TMP-5 | Push and slow down act only while held, and move the track by the expected amount | `push_and_slow_down_act_while_held` |
| TMP-6 | Changing the tempo while playing makes no clicks | `tempo_changes_are_smooth` |
| TMP-7 | The tempo stays when loading a track and when changing device | `the_tempo_survives_loads_and_devices` |
| TMP-8 | Two tracks brought to the same tempo have aligned beats in the waveforms, and keep them while playing | `matched_tracks_look_aligned` |
| TMP-9 | Dragging the large waveform moves a paused track by the same distance, in silence, and does nothing while playing in a window without jog wheels | `dragging_the_waveform_places_a_paused_track` |

Engine tests also measure the sound quality: the noise added to pure tones by the interpolation, at several speeds. See [engine](../technical/engine.md#decks).
