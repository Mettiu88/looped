# Key and loudness

What the user sees is described in the [feature sheet](../features/key-and-loudness.md).

| File in `crates/looped/src/` | Contents |
|---|---|
| `key.rs` | `Key`: code, name, which keys agree, the key heard at another speed. `TrackKey`: what was found and what was corrected |
| `key/detection.rs` | From the sound to the key |
| `key/view.rs` | The list of the 24 keys, in the panel opened by Grid |
| `loudness.rs` | How much to raise or lower a track |

## Finding the key

`find_key` works on the whole track, in four moves:

1. **Notes.** The track is cut into pieces of 0.37 s, each overlapping half of the next. Of the spectrum of each piece we keep only the tops, from 40 to 4,200 Hz: a voice or a string is a top, the hiss of a hi-hat is not. The exact pitch is that of the curve through the top and its two neighbours.
2. **Tuning.** A track may be a little above or below the usual pitch. How far the tops are from the closest notes, on average, tells by how much, and it is taken away. What is still far from any note is discarded.
3. **Twelve notes.** The tops are counted by note, whatever the octave, in three bands: bass, middle and treble. Each band then counts the same, or the loudest one would decide alone.
4. **Comparison.** The twelve sums are compared with what is expected in each of the 24 keys: much of the notes of the chord, less of those of the scale, almost nothing of the others. The most similar key wins, with a small advantage for the minor ones, which are more common in dance music.

There is **no clear key** if even the best one is not similar enough (a correlation below 0.6), or if all the notes are as strong as each other, as in a noise.

It runs together with the search for the [beats](beats.md), on the same threads: `Found` holds both results. 

Compared with the keys that another DJ program gives to 140 tracks of different genres, 61% are the same and 81% the same or one that agrees. In 13% looped finds no clear key, on purpose: when it was forced to answer, more than half of those did not agree. Neither program is certainly right.

## Which tracks agree

The codes are the numbers of a clock: each one is a fifth above the previous, so two neighbours share all their notes but one. A minor key has the number of the major one with the same notes.

`Deck::heard_key` moves the key by the closest number of semitones to the change of tempo, unless key lock is on. `App::going_on` chooses the deck to go on from: the last one started among those that play. One that plays only because Cue or a pad is held does not count. The library receives that key at every redraw, marks the rows in sight, and uses it for [Matches](library.md#matches).

## Loudness

`loudness::correction` follows ITU-R BS.1770. The sound goes through two filters that imitate the ear, the power is measured in pieces of 0.4 s, and silent pieces and pauses are left out. The standard gives the factors of the filters at 48 kHz only, so we compute them from their frequencies for any rate.

The correction is what is missing to −14 LUFS. If it is upwards, it stops where the highest peak would reach full scale, and at 20 dB in any case: what needs more is almost silence, and its noise would be deafening. Silence, and sounds shorter than 0.4 s, are left as they are.

It is computed by the thread that [loads the track](loading.md), every time: it is quick, and nothing has to be saved.

**Where it is applied.** `Channel::correct` adds it to the gain knob, in decibels, and sends a single `SetGain` to the [engine](engine.md#commands), just after `Load`. So the engine knows nothing about loudness, and equaliser, meters, effects and headphones all receive the corrected sound. A new engine, after a change of sound card, gets the same value.

**Auto gain** is read only when a track arrives on a deck, or when the button is pressed, and then only for the decks that do not play. A deck that was playing keeps its correction until its next track, even if it is paused meanwhile.

## Database

Since version 5 the table `track` of the [database](beats.md#database) has three more columns: `found_key`, `key` for the corrections, both written as codes, and `has_key`, which tells whether the key was looked for. A track analysed by an older version has 0 there: it keeps its beats, and counts among those still to analyse. The same column was used by version 7 for the [rough BPM](beats.md#database).

## Serato

Its database has the key as text, written by Serato or by other programs: `Gbm`, `F#m`, `G m`, `9A`, and sometimes something that is not a key at all. `Key::read` understands codes and names, and ignores the rest.
