# Sampler

## What it does

Plays short sounds, such as jingles, effects and voices, over the mix, from eight pads.

## Behaviour

- Eight slots, the same for all decks. A file is loaded by dropping it on a slot, also from the library, or with its button, which also offers the [sounds of looped](ready-made-sounds.md). It can be up to 30 seconds long.
- Each slot has a name, at first that of the file, a volume and a mode: **once**, the sound plays to its end; **held**, as long as the pad is pressed; **loop**, until it is pressed again.
- Pressing the pad of a sound that is playing starts it again from the beginning, except in loop mode.
- The sampler has its own volume and goes straight to the master, before the limiter. The crossfader does not touch it. It has its own headphone button, which works also with the volume of the sampler at zero.
- On the console it is the mode of the pads chosen with the button Sample. Shift stops the sound. A full slot is lit, and blinks while it plays.
- In the window each slot has a Stop button. Name and removal are under "...".
- Slots and the volume of the sampler are found again at the next start. Its headphone button is off. A missing file is reported and its slot is kept, in case it comes back.
- The panel opens and closes with the button "Sampler" at the top, so that it does not take room from the library.

## Not included

Following the tempo of the decks, more banks, recording from a deck, effects.

## Acceptance criteria

The tests are in `crates/looped/tests/e2e/sampler.rs`.

| ID | Criterion | End-to-end test |
|---|---|---|
| SMP-1 | A file is loaded into a slot and played, from window and console, over the decks | `samples_play_over_the_mix` |
| SMP-2 | The three modes do what is written above | `samples_have_three_modes` |
| SMP-3 | Volumes and headphones work, and the crossfader does not touch the sampler | `the_sampler_has_its_own_levels` |
| SMP-4 | Starting and stopping make no clicks beyond those of the sound itself | `samples_make_no_clicks` |
| SMP-5 | Slots are found again at the next start; a missing file is reported and leaves the others working | `the_slots_are_remembered` |
| SMP-6 | The lights of the pads tell which slots are full and which are playing | `sampler_pads_light_up` |
