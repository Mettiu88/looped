# Settings and connections

What the user sees is in the [feature sheet](../features/settings.md).

## Settings

`settings.rs` contains `Settings`, everything that is found again: the parts of the window give theirs (`Deck::settings`, `Effects::settings`, `Library::view`), and take them back at the start. What is not in `Settings` goes back to its place by itself.

They are saved as text, in RON, in the only row of the table `settings` of the [database](beats.md#database). A value that an older version did not write has its usual one, and one that this version does not know is ignored, so adding a setting does not need a new version of the database. Levels are brought within their limits when they are read.

`App::logic` compares them with the last ones saved every 2 seconds, and saves them if they are different: the position of a playing track is at most 2 seconds old after a crash. They are saved on exit too, by `Drop`.

The tracks are read on the usual [threads](loading.md), all together. `Deck::returning` keeps where a track was until it is ready, and what is saved meanwhile is that: closing looped at once does not lose it. A deck held by Cue or by a pad is saved where it would go back to.

**The place of the window** is saved by eframe, every 5 seconds and on exit, in `window.ron` beside the database. It already knows about more than one screen, different scales, and screens that are no longer there. It has one flaw: a minimised window has no place, and closing it like that would lose the real one. `App::save` puts back the last good one.

## Preferences

`preferences.rs` contains `Preferences`, what is decided once, and the window where it is chosen, an `egui::Modal`. It is a part of `Settings`, so it is saved with them, and what is read is brought back among the values that can be chosen.

The window only changes the values. When they are different from before, `App::follow_preferences` tells whoever needs them, engine, recorder and library, and saves at once. A new engine receives the curve of the crossfader with everything else. The protection is looked at when something is about to be loaded, in `App::is_protected`: all the ways to load pass there.

`Keys` writes only the [keys](../features/choosing-keys.md) that are not the usual ones, by the name of their action, with the key and what is printed on it: `"play, left": "G G"`, or nothing for no key. So a usual key can be changed in a later version. When they are read, the valid ones take their places first, then the usual ones those that are left, if their key is free.

`libraries.txt` is the list of the libraries by licence. A unit test compares it with what `cargo tree` says for Windows: when a dependency changes it fails, and prints the new list. It has no versions, so that an update alone does not change it.

## Connections

`app/connections.rs` decides which sound card is used. `Connections` holds the state:

| Value | Meaning |
|---|---|
| `card` | Chosen by hand. None to use the console when it is there |
| `current` | The one in use, or the last one |
| `waiting` | The sound card has stopped by itself: which one, since when, which decks were playing, whether something was being recorded |
| `refused` | A card that did not open. Only the user tries again, unless it goes away and comes back |

**Looking.** As long as the wanted card is not in use, the sound cards are listed once a second. `Backend::look` does it on a thread of its own: it takes 5 ms, a third of the time between two redraws. When the wanted card is in use nobody looks for anything.

**Finding.** `Card::find` looks for the same identity, then for the same name, then, for the console, for any console: in another USB port Windows gives a card another identity, and may change the number in its name.

**Moving.** To a card that has appeared, only if nothing plays: no deck, no sample, no recording. If it does not open, the previous one is opened again.

**Going on.** When the sound stops, the position of each deck is that of the last block, the same for all of them. `Output::open` gives the new engine all its commands before the first block, so decks start in the same frame. A test compares the sound with that of a mix that was never interrupted: they differ by less than half a sample.

If the computer has been asleep, `logic` notices that a lot of time has passed since the previous call. A sound card that stops within 10 seconds of that is taken back with the decks paused.

**Console.** Once a second, whether connected or not, we check that its port is there. After the sound card of the console has come back the port is always opened again: a cable that was out for less than a second leaves a port that looks fine and is dead.
