# Key lock

## What it does

Changes the tempo of a track without changing its pitch: voices do not become deeper or thinner when a track is slowed down or sped up.

## Behaviour

- A **Key lock** button for each deck, off at startup, below its tempo. On the console it is Shift with Pitch Bend +, as printed on it, which sends a message of its own (`9n 2B`). The screen of the deck shows it.
- A deck keeps it when another track is loaded.
- With it on, tempo fader, SYNC, push and slow down change the speed and not the pitch.
- At 0% the sound is exactly the original one.
- Turning it on and off while playing makes no clicks and does not move the beats.
- **While scratching it steps aside:** the pitch follows the hand, as on a record, and comes back on release.
- Beats stay where they are: waveforms, grid, cues, loops and SYNC do not notice whether it is on.

### Quality

Every method leaves a trace, more with larger changes: drums get softer or double, long notes tremble. The aim is that within ±8% it is hard to notice, and that up to ±16% it can be used. Beyond that it works, but it is heard.

It works on the spectrum of short windows of the track: see [engine](../technical/engine.md#key-lock). Hits stay within 1.6 ms of their place at ±8%, and within 4.5 ms at ±16%.

## Not included

Changing the key without changing the tempo, key lock on the sampler.

## Acceptance criteria

| ID | Criterion | End-to-end test |
|---|---|---|
| LCK-1 | With key lock on, a tone keeps its pitch at every tempo within ±16%, and its level | `the_pitch_stays` |
| LCK-2 | The track still goes at the chosen speed, and beats are heard where the grid says, within 5 ms | `the_beats_stay_in_place` |
| LCK-3 | At 0% the sound is identical to the one without key lock | `the_original_tempo_is_untouched` |
| LCK-4 | Turning it on and off, and changing tempo, make no clicks | `key_lock_makes_no_clicks` |
| LCK-5 | Jumps, loops and SYNC are as precise as without it | `jumps_and_loops_stay_precise` |
| LCK-6 | While scratching the pitch follows the hand | `scratching_changes_the_pitch` |
| LCK-7 | It is turned on from window and console, with its light | `key_lock_is_chosen_from_both` |
