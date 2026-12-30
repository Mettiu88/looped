# Library for the night

## What it does

Helps to choose the next track during a night, and to prepare the night before it: what was already played is marked, a queue holds what comes next, playlists are made inside looped, and one button leaves in sight only the tracks that go well with what is playing.

## Behaviour

Three values in this sheet, 30 seconds, 6 hours and 6%, can be changed in the [preferences](preferences.md).

### Already played

- A track counts as played after it has been **heard by the audience for 30 seconds** in all: its deck plays, with volume and crossfader open. Listening in the headphones does not count, nor does a deck held with Cue.
- In the library it is dimmed and has a mark, in every source. It can still be loaded. The mark is the time at which it counted as played.
- The marks are those of the **night**. A night ends after 6 hours in which nothing counts as played, so closing looped, or a crash, does not begin a new one.
- **History** is a source with the tracks of this night, in order, with the time. A track played twice is there once, at its first time. Past nights are below it, by date. They cannot be changed, but can be copied to a playlist.
- A right click on a track corrects a wrong mark: **Not played** also takes it out of the history of this night.
- **New night**, a button of the History, begins one by hand, after asking: the marks go away and what was played goes among the past nights. Queue and playlists stay. A track that is playing at that moment counts again, after 30 more seconds.

### Up next

- **Up next** is the first source: a queue of the tracks to play, in the order you give them.
- A track is added with a right click or by dragging it there. **On the console, Shift and a press of the browse knob** add the selected track, or take it out if it is already there. A track in the queue has its place in it written in every source.
- It is a list to choose from, not an automatic DJ: nothing is loaded by itself. A track leaves the queue when it counts as played, not when it is loaded, so a change of mind loses nothing.
- **Empty** clears it, after asking. It is still there at the next start.

### Playlists

- **New playlist** makes one, with a name. It can be renamed and deleted; deleting asks first, and does not touch the files.
- Tracks are added by dragging them onto its name or with a right click, from any source, and removed with a right click. The same track is there only once.
- They are put in order by dragging them, when the list is in its own order and nothing is being searched. A click on a column sorts what is shown, without changing the playlist; a third click goes back to its own order.
- A crate of Serato, a folder or a past night can be copied to a new playlist: open it, press New playlist and choose **With the tracks listed**. With a search or Matches on, only the tracks in sight are copied. **The library of Serato is only read**, as always: a playlist of looped does not appear in Serato.
- For the same reason a crate cannot be put in order: dragging a track over the others says to make a playlist.
- Every change is saved at once.

### Matches

- **Matches**, a button beside Search, leaves in the list only the tracks that agree in key with the deck to go on from, the ones with a [mark beside their key](key-and-loudness.md#key), and whose BPM are within **6%** of those being heard, also at double or half the tempo. An [approximate BPM](beat-grid.md#analysis) counts too.
- It works in any source and together with the search. Tracks already played stay in the list, with their mark.
- The list follows the deck, but does not change under your hand: a new tempo counts once the fader has been still for a second, and the selected track stays selected as long as it is in the list.
- With nothing playing, or if the playing track has no BPM or key, the button says why and every track is shown.
- Tracks without BPM or key cannot match. The window says how many were left out because of this.

### Limits

Everything is saved in the [database of looped](../technical/library.md#the-database-of-looped), by path: a file that was moved is shown as missing.

Matches is of little use until the library was analysed, once, with **Analyse**.

## Not included

Covers, suggestions that look at more than BPM and key, loading or mixing by itself, smart playlists, folders of playlists, importing or exporting playlists and history, changing tags, comments and ratings, the history of Serato.

## Acceptance criteria

The tests are in `crates/looped/tests/e2e/night.rs`.

| ID | Criterion | End-to-end test |
|---|---|---|
| NGT-1 | A track heard for 30 seconds in the mix is marked in every source. In the headphones, with the volume closed or held with Cue it is not | `what_was_heard_is_marked` |
| NGT-2 | The history lists the tracks of the night in order, and past nights stay | `the_history_is_kept` |
| NGT-3 | Closing looped does not begin a new night, 6 hours without music do | `a_night_ends_after_six_hours` |
| NGT-4 | A wrong mark can be removed | `a_mark_can_be_removed` |
| NGT-5 | Tracks go into the queue from the window and from the console, and keep their order at the next start | `the_queue_is_filled_and_remembered` |
| NGT-6 | A track leaves the queue when it was played, not when it is loaded | `played_tracks_leave_the_queue` |
| NGT-7 | A playlist is made, renamed, put in order and deleted, and is remembered | `playlists_are_made_and_changed` |
| NGT-8 | A crate, a folder or a past night becomes a playlist | `a_source_is_copied_to_a_playlist`, `a_past_night_is_copied_to_a_playlist` |
| NGT-9 | Matches shows only tracks that agree in key and BPM, together with the search | `matches_are_found` |
| NGT-10 | Without a deck to compare with, Matches says why and hides nothing | `matches_need_a_playing_deck` |
| NGT-11 | The files of Serato are identical after all this | `serato_files_stay_as_they_were` |
| NGT-12 | A new night can be started by hand, and keeps queue and playlists | `a_new_night_can_be_started_by_hand` |
| NGT-13 | A crate of Serato says why its tracks cannot be put in order | `a_crate_says_why_it_cannot_be_reordered` |
