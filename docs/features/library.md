# Library

## What it does

Shows your music inside looped: the Serato library with its crates, and any folder. You search, choose a track and load it, with the mouse or from the console. Queue, history and playlists are in [library for the night](library-for-the-night.md).

## Behaviour

### In the window

- The library takes the bottom of the window, below decks and mixer. A taller window shows more tracks.
- On the left the **sources**: the whole Serato library, its crates, and the folders added with "Add folder". On the right the **tracks** of the chosen source.
- Columns: cover, title, artist, genre, wave, BPM, key, length, and others that can be [chosen](library-at-a-glance.md#columns). BPM and key are those [found by looped](beat-grid.md#analysis), or those of Serato for the tracks not analysed yet. A click on a column sorts by it, a second one reverses the order. Crates open in their own order.
- Without a title, the name of the file is shown.
- "Remove folder" takes the chosen folder out of the list. Its files stay where they are.

### Search

- It looks for every word typed, in any order, in title, artist, album, genre and file name. Capitals and accents do not matter.
- It searches the chosen source, and the list follows while you type.

### Loading

- "Load A" and "Load B" load the **selected track**. A track can also be dragged onto a deck, and files can still be dropped from Explorer.
- A track can be loaded onto a playing deck, and starts at once, unless the deck is [protected](preferences.md).
- Tracks whose file is not there are dimmed and cannot be loaded.

### From the console

| On the console | What it does |
|---|---|
| Browse knob, turned | Moves the selection, faster when turned faster |
| Browse knob, pressed | Goes from the sources to the tracks and back |
| Load buttons | Load the selected track on their deck. If none is selected, as after changing source, the deck says so |

### Where the data comes from

- **Serato:** its database is read at startup and with "Refresh library", on a copy. This does not stop the music, unlike the Refresh of the sound card. Serato's own files are never opened for writing, and Serato can be running. Changes made there appear after "Refresh library".
- **Folders:** looped looks inside them, subfolders included, in the background. The names of the files appear first, then titles and artists as they are read.
- The list of the folders added is remembered. What looped knows of each track is in [its own database](../technical/library.md#the-database-of-looped).
- Without Serato there are only folders, and nothing is said about it. If its database is there but cannot be read, the window says so and the rest works.

## Not included

Changing crates and tags; smart crates; videos; streaming services; preview without loading.

## Acceptance criteria

The tests are in `crates/looped/tests/e2e/library.rs`, with small Serato databases and folders written by the tests.

| ID | Criterion | End-to-end test |
|---|---|---|
| LIB-1 | The tracks of the Serato library and of each crate are listed, crates in their own order | `the_serato_library_is_listed` |
| LIB-2 | The files of Serato are identical after using looped | `serato_files_are_not_touched` |
| LIB-3 | An added folder shows its tracks, subfolders included, and is still there at the next start | `folders_are_listed_and_remembered` |
| LIB-4 | The search finds every word in any order, ignoring capitals and accents | `the_search_finds_tracks` |
| LIB-5 | Clicking a column sorts by it, and then in reverse | `columns_sort_the_tracks` |
| LIB-6 | Load A and Load B load the selected track, and so does dragging it onto a deck | `the_selected_track_is_loaded` |
| LIB-7 | From the console the selection moves, goes from sources to tracks, and is loaded | `the_console_browses_and_loads`, `loading_without_a_selection_says_why` |
| LIB-8 | Tracks without their file are dimmed and are not loaded | `missing_files_are_not_loaded` |
| LIB-9 | Without Serato everything else works, and nothing is said. So it does with a database that cannot be read, and the window says why | `looped_works_without_serato` |
| LIB-10 | With 10,000 tracks, scrolling and searching do not slow the window down, and reading them does not stop the music | `a_large_library_stays_fast` |
