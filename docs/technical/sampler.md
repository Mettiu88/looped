# Sampler

Eight short sounds over the mix. What the user sees is described in the feature sheets of the [sampler](../features/sampler.md) and of the [ready-made sounds](../features/ready-made-sounds.md).

| File | Contents |
|---|---|
| `crates/looped-engine/src/sampler.rs` | Plays the sounds |
| `crates/looped/src/sampler.rs` | What the window knows of the slots, and the panel |
| `crates/looped/src/sampler/menu.rs` | The menu of a slot |
| `crates/looped/src/sounds.rs`, `sounds/synth.rs` | The sounds that come with looped, and how they are computed |
| `crates/looped/sounds/` | The two recordings, with their source and licence |
| `crates/looped/src/database.rs` | Remembers the slots, in the table `sample` |

## In the engine

A slot has a sound and at most two voices: the one that is playing, and the one it has interrupted, which fades out in 10 ms. A sound begins as it is, without a fade: that would take away its attack. If it is started again before the old voice is gone, it waits.

A repeated sound goes from its last frame straight to the first, without a crossfade: a sound made to be repeated is already right. Near that point the frames are joined by a straight line, because the [interpolator](engine.md#decks) would hear the silence outside the sound.

All the sounds are added together, then:

```text
samples ─┬─► volume of the sampler ─► mix, after the crossfader
         └─► headphone button ─► cue
```

So a sound can be tried in the headphones with the volume of the sampler at zero.

| Command | Use |
|---|---|
| `LoadSample(slot, sound)` | Also with nothing, to empty the slot. What was playing fades out first |
| `PlaySample(slot, repeat)` | Always from the beginning |
| `StopSample(slot)` | |
| `TrySample(sound)` | Once, in the headphones only. With nothing it stops |
| `SetSampleVolume(slot, volume)`, `SetSamplerVolume(volume)`, `SetSamplerCue(on)` | |

A sound being tried has a slot of its own, `trial`, which is added to the cue and never to the mix. It is loaded, faded and freed like the others. One more slot is for the [prelisten](library.md#prelisten).

## Who is playing

The engine tells, for each slot, how many commands to play and stop it has carried out and whether the sound is playing. The window compares the number with those it sent: until they match, it keeps its own idea. Otherwise a sound that ends just while it is pressed again would look stopped.

## Ready-made sounds

`sounds::GROUPS` lists them. Fourteen are functions of `synth.rs` that add up waves, filtered noise and a small room, and always give the same result; two are MP3s inside the program, cut and faded out. They are made when they are needed, on the thread that would read a file: less than 0.15 s each in a release build.

**Loudness.** `even_out` brings the loudest 0.4 s of each to −9 LUFS, with the measure used for the [tracks](key-and-loudness.md#loudness). Peaks are rounded off so that none goes over 0.89.

**Repeating.** In the two sirens everything happens a whole number of times in the length of the sound, and the echoes go on from the end to the beginning. That is why they have no gap.

**In a slot** they have a path like `looped:Air horn` in place of the file, so table and code of the slots stay the same. The names of the sounds must therefore never change. Windows does not allow a colon in a file name, so no file can be mistaken for one.

**The first time.** `has_sounds`, in the [settings](settings.md), says that the slots were already filled once. If it is false and every slot is empty, `Sampler::fill` puts the first eight there. After that only the button does it.

## In the window

The three modes exist only here: the engine knows only play, repeat and stop. A slot remembers who pressed it, the mouse or the pads of a deck. Only their release ends a sound in mode Held, even if the pads have changed mode meanwhile.

Files are read like [tracks](loading.md), with a limit of 30 seconds. At the start the files of all the slots are read in the background. One that is missing is reported below the bar at the top, and its slot is kept.

Dropped files go to the slot under the pointer, if the panel is open, otherwise to a deck as always.

On the console a pad is lit if its slot is full, and blinks twice a second while it plays. The console has only two known brightnesses, lit and dim.
