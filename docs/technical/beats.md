# Beats

`crates/looped/src/beats/` finds the beats of a track, keeps what the user corrects and brings two decks in time. `database.rs` remembers the results. What the user sees is described in the [feature sheet](../features/beat-grid.md).

| File | Contents |
|---|---|
| `mod.rs` | `Grid`: a BPM and the first beat of a bar. `TrackBeats`: what was found, a grid or only a rough BPM, and what was corrected |
| `analysis.rs` | From the sound to the grid |
| `search.rs` | `Search` looks at the track of a deck, `Batch` at many files. Both look for the [key](key-and-loudness.md) too |
| `tap.rs` | Tempo given by pressing a button |
| `view.rs` | The corrections of the beats, in the panel opened by Grid |

## Analysis

`find_tempo` works on the whole track, in five moves:

1. **Attacks.** The sound is split into four bands, at 150, 800 and 5,000 Hz. The level of each one rises at once and falls slowly, and 344 times per second we note by how much it has risen, on a logarithmic scale: a quiet drum counts almost as much as a loud one.
2. **Rough tempo.** For every tempo from 70 to 180 BPM, how much the attacks look like themselves after 1, 2, 3, 4 and 8 beats. The bass counts for half, because hi-hats are often as regular as the beats, but halfway between them. Tempos around 122 have a small advantage, which matters only between a tempo and its double. If nothing repeats enough, there is no beat.
3. **Double or half.** If the bass is as strong halfway between two beats, the tempo is the double. If one beat out of two has none of it, the half.
4. **Precise tempo.** Around the rough one, the tempo that stays in step with the attacks from the first minute to the last. If a whole number fits just as well, it is that: most music made with a computer has one.
5. **Beats.** All the beats of the track are laid one over the other: the first beat is where most attacks fall, with the bass counting twice. Of the four possible beginnings of the bar, the one with the strongest bass wins.

If move 2 finds nothing, the track may have been played by hand: over minutes a drummer moves, and the attacks no longer look like themselves. So `bpm_of_parts` repeats it on parts of 20 seconds, whatever their regularity, and `common_bpm` looks for a tempo on which three quarters of them agree. Noise gives a different answer in each part. The result is `rough_bpm`, a whole number, and never becomes a `Grid`. The minimum is five parts, or 100 seconds. A known limit: a pure tone that lasts longer than that is mistaken for a beat, but it is not music.

It takes 0.3 s for a track of four minutes, on its own thread: meanwhile the track can already be played. How right it is on real music is written [below](#how-right-it-is).

## How right it is

Compared with the BPM that another DJ program gives to about 170 tracks of different genres:

| BPM | Tracks |
|---|---|
| The same | 70% |
| Double, half or a quarter | 20% |
| Different | 9% |
| No beat found | 2% |

Double and half are the easy mistake: one press of ×2 or ÷2, and SYNC does not mind. Where the BPM is the same, two first beats out of three are within 30 ms of those of the other program; some of the others are on the hi-hats, halfway. **Expect to correct the first beat on some tracks.**

Of the tracks without a regular beat, about half get an approximate BPM. Parts of different tracks put together at random get one less than once in a thousand. It says that the parts of a track agree, not that the BPM is right: double and half are the likely mistakes here too.

## Corrections

Changing the BPM turns the grid around its first beat, so "Beat 1 here" is also the point that stays still. The first beat is kept exactly where the user put it, even in the middle of the track.

Tap takes the position of the track at each press, not the time of the clock, so the tempo fader does not matter. It draws the line closest to all the presses. It starts again after two seconds without one, or if the track jumps.

## Many tracks

`Batch` uses a quarter of the processors, at most four, with a priority lower than that of the window. Each thread reads a file, analyses it and forgets it: about 100 MB each. With four threads and a release build, a recent desktop PC analyses about eight tracks per second. Files that cannot be read count as done, but nothing is saved for them: `unread` counts them, for the message at the end.

## SYNC

`App::leader` chooses the deck to follow: the chosen one of the other side if it plays, otherwise the first that plays, otherwise the chosen one of the other side anyway. The arrows on the screens refer to the same one.

`App::sync` chooses among the same, the double and the half tempo of the other deck the one that needs the smallest change. The fader usually moves in steps of 0.01%, which over five minutes could put the beats 15 ms apart: only SYNC sets the tempo more precisely than that.

If both decks play, it then sends `Command::Align` with the two grids. The engine works out the distance at the very moment of the jump ([engine](engine.md#decks)). Computing it in the window would add an error of up to 10 ms, because it knows the positions one block late.

After SYNC the fader of the console [waits](interface.md#controls-that-wait) until it reaches the tempo. Meanwhile `before_sync` keeps the value and the range of before: `leave_sync`, called when a track is loaded and by Shift and Sync, goes back to that range and to where the fader is.

## Database

It is the [database of looped](library.md#the-database-of-looped). The table `track` has a row for each file, by path. Paths are written in one way only, and in small letters on Windows, so the same file is found whether it comes from Serato, from a folder or from Explorer.

What was found and what was corrected are in separate columns: analysing a track again does not lose the corrections. The version that added `rough_bpm` put `has_key` back to 0 for the tracks without a beat, so that they are looked at again, by Analyse or on a deck. The table also has the [key](key-and-loudness.md#database). The other tables are for cues, sampler, [settings](settings.md#settings) and the [lists of tracks](library.md#lists-of-our-own).

It is used only by the thread of the window: a change is saved in less than a millisecond. If it cannot be opened the window says so, and looped works without saving.
