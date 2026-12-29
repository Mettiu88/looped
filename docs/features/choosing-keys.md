# Choosing the keys

## What it does

Changes the keys of the [keyboard shortcuts](keyboard.md): for a keyboard with another layout, for hands used to another program, or to leave without a key something that is pressed by mistake.

## Behaviour

### The list

- In the [preferences](preferences.md), beside the On and Off of Keyboard shortcuts, **Choose keys** opens the list in the same window. **Back** returns to the preferences.
- It has a row for each action, with a key for the left deck and one for the right: play, cue point, slow down, push, SYNC, loop, pads 1 to 4. The two directions of the crossfader have two keys each, one for each hand.
- The list can be used also with the shortcuts off. As everywhere in the preferences, the keys do nothing to the decks while it is open, and the music goes on.

### Changing a key

1. A click on a key: it says **Press a key**.
2. The next key pressed takes its place, at once. There is no OK.

- **Esc**, or a click elsewhere, leaves the key as it was. This Esc does not close the window. **Delete** leaves the action without a key, shown as **–**.
- **If the key already does something else**, nothing changes yet: the window says what, for example "S is Cue point, left deck.", and offers **Swap** and **Cancel**. Swap gives each action the key of the other, so that nothing is left without one by surprise.
- An action without a key takes one that is in use in the same way: after Swap, the other action has none.

### Which keys

- Letters, figures, punctuation, the space bar and F1 to F12, each by itself.
- Not Tab, Enter, Backspace, the arrows and the like, nor a key together with Shift, Ctrl or Alt: they have a meaning of their own. Pressing one of them says so, and looped goes on waiting for another. Shift, Ctrl, Alt and Windows alone do nothing.
- Shift with the key of a pad is always the pad four places further. It cannot be chosen apart.
- A key counts [by where it is](keyboard.md#finding-them), as ever. A chosen key is shown with **what was printed on it** when it was pressed, so on any layout the list and the hints of the buttons say the right letter.

### Going back

**Restore keys** brings back all the usual ones, after asking. It is off when they are already those. The Restore beside Keyboard shortcuts only concerns On and Off.

### What is remembered

- The keys are saved at once with the [settings](settings.md), and are the same for every night and every track.
- Saved keys that cannot be read, or the same key saved for two actions, never stop looped from starting: an action whose key is not valid goes back to its usual one if that is free, otherwise it has none.
- An action added by a later version has its usual key, unless the user has given that key to something else: then it has none.

## Not included

Changing the keys of the library and those that load a track, combinations with Ctrl, Alt or Shift, more than one key for an action of a deck, keys for controls that have none today, more than one set of keys, copying them to another computer.

## Acceptance criteria

The tests are in `crates/looped/tests/e2e/keyboard.rs`, with those of the shortcuts.

| ID | Criterion | End-to-end test |
|---|---|---|
| CHK-1 | A new key does what the old one did, which does nothing any more, on the deck of its side | `a_key_can_be_changed` |
| CHK-2 | A key in use is changed only with Swap, and then the two actions have each other's key | `keys_in_use_are_swapped` |
| CHK-3 | An action can be left without a key. Esc and a click elsewhere change nothing | `a_key_can_be_taken_away` |
| CHK-4 | Keys with a meaning of their own are refused, and the window says why | `some_keys_cannot_be_chosen` |
| CHK-5 | List and hints show what is printed on the chosen key, and the key counts by its place | `chosen_keys_have_their_own_name` |
| CHK-6 | The keys are found again at the next start, and Restore keys brings back the usual ones | `chosen_keys_are_remembered` |
| CHK-7 | Settings with wrong or repeated keys leave looped working | `wrong_keys_are_ignored` |
| CHK-8 | The list fits in a window of 1160 × 940 points, and music and console go on while it is open | `the_list_of_keys_does_not_stop_the_music` |
