# Ready-made sounds

## What it does

The sampler comes with sixteen sounds of its own, such as air horn, siren and applause, so that its pads are of use without looking for files first.

## Behaviour

### The sounds

| Group | Sounds |
|---|---|
| Signals | Air horn, Air horn x3, Siren, Dub siren, Whistle, Bell |
| Transitions | Rewind, Riser, Sub drop, Impact |
| Effects | Laser, Drum roll, Claps, Countdown beeps |
| Audience | Applause, Cheering |

- They last from one to eight seconds. The loudest moment of each is equally loud, a little above the tracks.
- Siren and Dub siren are made to be repeated without a gap: they start in loop mode. The others start in mode once.
- They are part of the program: there is nothing to install, and no file that can go missing.

### Choosing one

- The load button of a slot opens a menu: **From a file...**, and below it the sounds in their groups.
- Beside each sound there is a button to **listen to it in the headphones** before choosing it. The audience does not hear it. Closing the menu stops it. Without a sound card with four outputs the button is off. As for the decks, the Cue/Mix knob must not be all the way to Mix.
- A sound in a slot behaves like any other: name, volume, mode, console pads and lights. It is found again at the next start.

### The first time

- **Slots in use are never touched.** Whoever has never used the sampler finds eight sounds already there: Air horn, Siren, Rewind, Applause, Laser, Riser, Impact, Drum roll.
- **Fill empty slots**, a button of the sampler, puts those eight in the slots that are empty, leaving out the ones already there. Emptied slots stay empty at the next start.

### Where they come from

- Fourteen are **computed by a program of ours**: no recording, so no rights of others, and the same licence as looped.
- Applause and cheering made by a computer rarely sound real. These two are **recordings in the public domain (CC0)**, by Sandermotions and FoolBoyMedia, found on Freesound. Source and licence are [in the repository](../../crates/looped/sounds/README.md).
- No voices, no pieces of songs, no sounds taken from other programs.

## Not included

More banks, following the tempo of the decks, packs to download, changing the sounds, recording from a deck.

## Acceptance criteria

The tests are in `crates/looped/tests/e2e/ready_made_sounds.rs`.

| ID | Criterion | End-to-end test |
|---|---|---|
| SND-1 | Every sound in the menu can be put in a slot and is heard, from window and console | `every_sound_can_be_played` |
| SND-2 | None is longer than eight seconds or reaches full scale, and they are equally loud within 3 dB | `sounds_are_equally_loud` |
| SND-3 | The sirens are repeated without clicks | `sirens_repeat_without_a_gap` |
| SND-4 | A sound can be tried in the headphones, and the audience does not hear it | `a_sound_is_tried_in_the_headphones` |
| SND-5 | The first start fills the slots; slots in use, or emptied by hand, stay as they are | `slots_in_use_are_never_touched` |
| SND-6 | Fill empty slots fills only those, without repeating a sound | `empty_slots_are_filled` |
| SND-7 | Name, volume and mode of a ready-made sound are found again at the next start | `ready_made_sounds_are_remembered` |
