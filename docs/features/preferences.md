# Preferences

## What it does

A small window for what depends on taste or equipment and is decided once: how the crossfader behaves, where recordings go, when a track counts as played.

## Behaviour

### What belongs here

Only what is decided **once and not while mixing**. Auto gain, quantise, key lock and everything else used during a mix stay where they are, and are [remembered](settings.md). Technical values are not here either: if one is wrong, it is corrected for everybody.

### The window

- A button with a gear, at the top, opens it. **Close**, Esc or a click outside close it.
- It opens in the middle, over everything else, which stays in sight but darker. **Music, console and recording go on.** The mouse only reaches this window: a click outside closes it and does nothing else.
- The choices are in groups, one below the other: Mixing, Night, Updates, About. When they do not fit, as in a [low window](low-windows.md), the window scrolls.
- Each choice takes effect at once and is saved: there is no OK to press.
- **Restore** beside a choice brings back its usual value. It is off when the value is already that.

### The choices

| Choice | Values | Usual |
|---|---|---|
| Crossfader curve | **Smooth**, to mix: one track leaves while the other comes in. **Sharp**, to scratch: both are at full volume, except in the last twentieth of the way at each end | Smooth |
| Protect the playing deck | On: a track cannot be loaded on a deck that the audience hears, neither from the window nor from the console, and the deck says "Protected: pause it to load". Off: it is loaded and starts at once | Off |
| Keyboard shortcuts | On: the [keys](keyboard.md) work on the decks and on the crossfader. Off: only those of the library do. **Choose keys** opens the [list of the keys](choosing-keys.md) | On |
| Folder of the recordings | Any folder. "Show recordings" opens the chosen one | `looped` in the Music folder |
| Counts as played after | From 10 to 120 seconds, in steps of 10 | 30 seconds |
| A night ends after | From 2 to 12 hours without music, in steps of 1 | 6 hours |
| Matches accepts a BPM within | From 2% to 10%, in steps of 1% | 6% |
| Check at startup | On: looped looks for [new versions](updates.md) when it starts. Off: it never uses the Internet by itself | On |

- The crossfader changes without clicks, also while it plays. Hearing and marks follow it: what counts as played uses the same curve.
- A deck counts as heard as for the [marks in the library](library-for-the-night.md#already-played): one that plays with its volume closed, or only in the headphones, can be loaded.
- A new folder is used from the next recording. The one being made ends where it began, and files already recorded are not moved. If the folder is missing when a recording starts, looped says so, and neither creates it nor records elsewhere: a disk may have to be plugged in.
- A track already marked as played stays marked. With a shorter time, one that was heard long enough is marked at once.
- A shorter night can end the one in progress: like New night, it goes among the past ones.

### About

At the end: version of looped, its licence, and the licences of font and recordings. **Libraries** opens the list of those that are part of it, by licence. A test fails if the list is not the real one.

The full texts of those licences are installed with the program.

## Not included

Themes and colours, language, changing what the buttons of the console do, sensitivity of the jog wheels, choosing the outputs of the sound card, more than one profile, exporting the preferences.

## Acceptance criteria

The tests are in `crates/looped/tests/e2e/preferences.rs`.

| ID | Criterion | End-to-end test |
|---|---|---|
| PRE-1 | The window opens and closes while music and console go on without interruptions, and everything fits in a window of 1160 × 940 points | `the_window_does_not_stop_the_music` |
| PRE-2 | With the sharp crossfader both decks are at full volume in the middle and near the ends, and silent at the opposite end. Changing it makes no clicks | `the_crossfader_can_be_sharp` |
| PRE-3 | A protected deck refuses a track while the audience hears it, from window and console, and accepts it when paused | `the_playing_deck_can_be_protected` |
| PRE-4 | Recordings go to the chosen folder, from the next one. A missing folder is said | `recordings_go_where_chosen` |
| PRE-5 | Time to count as played, length of the silence that ends a night and tolerance of Matches are the chosen ones | `the_night_follows_the_preferences` |
| PRE-6 | Everything is found again at the next start, and Restore brings back the usual value | `preferences_are_remembered` |
| PRE-7 | About shows version and licences | `version_and_licences_are_shown` |
