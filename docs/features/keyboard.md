# Keyboard shortcuts

## What it does

The most used controls are on the keyboard, so that the other hand can stay on the mouse: cutting the sound during a scratch, starting two decks together, choosing the next track without leaving the mix.

## Behaviour

### The keys

These are the usual keys. Those of decks and crossfader [can be changed](choosing-keys.md). The left half of the keyboard is for the left deck, the right half for the right one. They act on the [chosen deck](four-decks.md) of that side.

| Left deck | Right deck | What it does |
|---|---|---|
| A | L | Play and pause |
| S | K | Cue point: the same as its button, also while held |
| Q, W | O, P | Slow down and push, while held |
| E | I | SYNC |
| D | J | Loop of 4 beats, or leaves the loop |
| 1 2 3 4 | 7 8 9 0 | Pads 1 to 4, in the mode chosen in the window |
| Shift and the same | Shift and the same | Pads 5 to 8 |
| Shift and ← | Shift and → | Loads the track selected in the library |

| For everything | What it does |
|---|---|
| Z or N | Crossfader all the way to the left, while held |
| X or M | Crossfader all the way to the right, while held |
| ↑ and ↓ | Previous and next track in the library |
| Ctrl and F | Goes to the search |
| Esc | Leaves the search, and keeps what was written |

### Cutting with the crossfader

- On release the crossfader goes back to where it was. It moves in the window too.
- The same two keys cut and open. With the crossfader in the middle, X silences the left deck for as long as it is held. With the crossfader on the right, Z lets the left deck in.
- With both held, the last one pressed counts. When it is released, the other one does.
- They are there twice, so that they are under the free hand whichever one holds the mouse.
- If the crossfader is moved meanwhile, with the mouse or on the console, it stays where it was moved.
- For sharp cuts, choose the Sharp curve in the [preferences](preferences.md).

### Holding

- A key does what its button does, with the same limits: a key whose button is greyed does nothing, and a [protected deck](preferences.md) refuses a track.
- Keys that act while held can be used together, also with the mouse. Holding Cue and pressing Play, the track goes on: with the mouse alone it cannot be done.
- Keeping a key pressed does not repeat it, except ↑ and ↓.
- If the side passes to its other deck, or the window is no longer in front, everything held is released.
- A pad is released as the pad that was pressed, even if Shift was let go first.

### When they do not work

- After choosing a control with Tab, ↑ and ↓ are for that control.
- While writing, in the search or in a name: the keys write. From the search, ↑ and ↓ go to the list, and from there every key works again.
- While the preferences are open.
- With Ctrl or Alt held, except Ctrl and F.
- When looped is not the window in front.

### Finding them

- With the mouse over a button, its key is written after what it is for, as in "Play A: or the same button of the console [A]". The whole list is in the guide.
- Keys count by **where they are**, not by what is printed on them, so that each hand always finds the same shape. The names above are those of a QWERTY keyboard, such as the Italian and the English ones. On others the letter shown can be different from the printed one, until the key is [chosen](choosing-keys.md) again: then it is the printed one.

### Turning them off

**Keyboard shortcuts** in the [preferences](preferences.md), on at first, turns off all those of the decks and the crossfader: for those who play with a console, and do not want a key pressed by mistake to stop the music. Those of the library stay.

## Not included

Shortcuts while looped is behind other windows, choosing the deck of a side, modes of the pads, deleting hot cues, faders and knobs, effects, sampler, recording.

## Acceptance criteria

The tests are in `crates/looped/tests/e2e/keyboard.rs`.

| ID | Criterion | End-to-end test |
|---|---|---|
| KBD-1 | Every key of the decks does what its button does, on the chosen deck of its side | `keys_do_what_the_buttons_do` |
| KBD-2 | Cue, push, slow down and pads act while held, also together, and a key kept pressed does not repeat | `keys_can_be_held` |
| KBD-3 | The crossfader goes to an end while its key is held and then back, without clicks. With two keys the last one counts | `keys_cut_the_sound` |
| KBD-4 | A crossfader moved during a cut stays where it was moved | `a_moved_crossfader_ends_the_cut` |
| KBD-5 | A track is chosen and loaded without the mouse, and a protected deck refuses it | `a_track_is_loaded_with_the_keys` |
| KBD-6 | While writing, in the preferences and with Ctrl or Alt held, no deck reacts | `writing_does_not_touch_the_decks` |
| KBD-7 | A change of deck, or another window in front, releases everything held | `no_key_stays_held` |
| KBD-8 | Keys count by their position, whatever the layout | `keys_count_by_their_place` |
| KBD-9 | Buttons say their key under the mouse | `buttons_say_their_key` |
| KBD-10 | The preference turns off the keys of decks and crossfader, not those of the library, and is remembered | `shortcuts_can_be_turned_off` |
