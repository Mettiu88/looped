# Cues and loops

Hot cues, loops, rolls and beat jump. What the user sees is described in the [feature sheet](../features/cues-and-loops.md).

| File | Contents |
|---|---|
| `crates/looped/src/points.rs` | `Points`: the eight hot cues and the eight saved loops of a track |
| `crates/looped/src/pads.rs` | The pads in the window, their modes, the menu of a point |
| `crates/looped/src/app/cues.rs` | What happens when a pad or a loop button is pressed, from window or console |
| `crates/looped/src/serato_tags.rs` | Reads the points that Serato writes in the MP3s |
| `crates/looped/src/database.rs` | Remembers them |
| `crates/looped-engine/src/deck.rs` | Repeats and moves without clicks |

## In the engine

Fading out and in again takes 20 ms: fine for a jump anywhere, but in a loop it would be a hole at every turn. So a deck can hear **two points of the track at once**, and passes from one to the other in 10 ms:

- In the last 10 ms of a loop, the sound before its beginning comes in while that before its end goes out. When the end is reached, the deck is already hearing the other point, and moves there.
- `Move` works the other way round: the deck moves at once, and the point it left fades out.

There are never three. If a move is asked while two points are heard, for example by changing the loop in the middle of its end, it waits at most 10 ms.

The distance of a turn is exactly the length of the loop, with its fraction of a frame, and it is subtracted: nothing accumulates, whatever the number of turns. While a loop plays, the deck also adds up the turns made. A roll ends by moving forward by that sum.

Loops shorter than 20 ms would be all crossfade, and are refused.

| Command | Use |
|---|---|
| `SetLoop` | Also to change the length of the current one. If the end is already behind, the deck goes back by whole turns |
| `LeaveLoop` | Goes on from there |
| `LeaveRoll` | Goes on from where it would have been |
| `Move` | By a distance, with the loop if there is one |

## In the window

`Deck` keeps the loop that is playing, because the engine never sends it back. A seek outside the loop leaves it.

**Quantise** has two effects:

- A new point goes to `Grid::nearest`. In goes there again when Out is pressed: the grid may have been found meanwhile. Loops shorter than a beat can begin on a fraction of it.
- A jump while playing becomes a `Move` by a whole number of beats, so the time it takes for the command to arrive does not matter. Paused, or without a grid, it is a `Seek`.

**A hot cue held on a paused deck** works like the Cue button, and shares its point and its code: `Deck::preview` says what is being held, `Held::Cue` or the pad. Only the release of that one stops the deck, so with two pads the last one pressed counts. Play forgets it, and the track goes on.

A roll belongs to the pad that started it: its release ends the roll even if Shift or the mode have changed meanwhile.

## Remembering

The table `point` has a row for each point: path, kind, place, start and end in seconds, name, colour. They are all replaced together at each change. `has_points` in the table `track` tells a track without points from one never seen: only the latter takes those of Serato.

## Reading Serato

The format is described in [files of Serato](serato-files.md#cues-loops-and-beat-grid). `serato_tags::read` runs on the loading thread and never fails: what makes no sense is skipped, and the rest is kept. Times are corrected by the silence that our decoder leaves out and Serato counts.
