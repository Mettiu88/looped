# Library at a glance

## What it does

Makes a track easy to recognise and to judge before it is loaded: cover, shape of the sound, length, year, comment, how much you like it and how often you play it. The columns are chosen by the user, and a panel shows the selected track in large. It adds to the [library](library.md) and to the [library for the night](library-for-the-night.md).

**The music files and the library of Serato are only read.** Ratings and everything else added here are in the [database of looped](../technical/library.md#the-database-of-looped), so other programs do not see them.

## Behaviour

### Columns

| Column | What it is | At the first start |
|---|---|---|
| Cover | A small picture, before the title | Shown |
| Title, BPM, Key | As before | Always shown |
| Artist, Genre | As before | Shown |
| Wave | The whole track, in the colours of the waveforms | Shown |
| Length | Minutes and seconds | Shown |
| Rating | From one to five stars | Shown |
| Album | As before | Hidden |
| Year, Comment | As written in the file, or in Serato | Hidden |
| Plays, Last played | See [below](#ratings-and-plays) | Hidden |
| Added | When Serato added the track, or when looped first saw it | Hidden |

- A right click on the headings chooses which ones to show, and **Usual columns** goes back to those of the first start. Dragging the edge of a heading changes its width. Both are remembered.
- A click on a heading sorts, as before, for every column but Cover and Wave. Tracks without a value go last, in both directions.
- When there is no room, columns disappear by themselves, the ones that matter least first: Comment, Added, Last played, Plays, Year, Album, Genre, Rating, Length, Wave, Artist. They come back with the room, and the menu of the columns says when some are left out. Title, BPM and Key never disappear.
- The search looks in the comment too.
- Rows are 28 points high instead of 24, to make room for cover and wave. In a [low window](low-windows.md) they stay at 24, where every track counts.

### Where the information comes from

- **Length, year and comment** are read from the files in the background, also for the tracks of Serato, which often does not know the length. They are remembered, and read again only if the file changes. They appear as they are read, and music and window do not wait for them.
- A file that does not say its length has none until it is analysed or loaded.
- A year is shown only if it is one: some files have other things written there.
- **Covers** are those inside the files, JPEG or PNG. They are read only for the tracks in sight. A track without a cover, or with a broken one, shows a disc.
- **Waves** are made by **Analyse** and by loading a track. Tracks analysed by an older version have none: Analyse does them again, and keeps BPM, key and what was corrected by hand.

### The panel of the track

- On the right of the list, 260 points wide, for the **selected track**: large cover, title, artist, album, wave, BPM, key, length, year, comment, rating, plays, a button to load it on each chosen deck, and one to [prelisten](prelisten.md) it.
- It follows the selection, also when it is moved from the console.
- It is there in windows at least **1400 points** wide, like the [jog wheels](jogs.md). A button in the bar of the library hides it, and is remembered. In a narrower window neither is there.
- In a low library it shows what fits: cover, title and buttons first, then the wave, then the rest.
- The cover of a loaded track is shown on its deck too, in place of the disc.

### Ratings and plays

- **Rating:** a click on the stars in the panel, or a right click on a track. The same star again takes the rating away. The one of Serato is not read. A list sorted by rating does not move while its tracks are rated: it is put in order again the next time it is opened, sorted or searched.
- **Plays:** how many times the track [counted as played](library-for-the-night.md#already-played), at most once a night, plus those counted by Serato. Under the mouse the two are told apart, with the date of the last one in looped.
- **Last played:** the date of the last night of looped in which it was played.
- Nights before this version count too. **Not played** takes its night away.
- They belong to the track, whatever list it is in, and are found by its path: a file that is moved loses them.

## Not included

Changing the tags of the files, ratings of Serato, covers from the internet or from a picture in the folder, smart playlists, suggestions, different columns for each source.

## Acceptance criteria

The tests are in `crates/looped/tests/e2e/library_at_a_glance.rs`.

| ID | Criterion | End-to-end test |
|---|---|---|
| GLA-1 | Columns are shown, hidden, made wider and sorted, and are found again at the next start | `columns_are_chosen_and_remembered` |
| GLA-2 | In a narrow window the least important columns disappear, and nothing overlaps | `columns_give_way_in_a_narrow_window` |
| GLA-3 | Length, year and comment come from the files, also for Serato and in playlists, and are read again only if the file changes | `files_tell_their_length_year_and_comment` |
| GLA-4 | Covers are shown in the list, in the panel and on the deck. A missing or broken one leaves the disc | `covers_are_shown` |
| GLA-5 | Analyse and loading make the wave of a track, also if an older version had analysed it, and keep what was corrected | `waves_are_drawn` |
| GLA-6 | The panel follows the selection from mouse and console, loads the track, and can be hidden | `the_panel_shows_the_selected_track` |
| GLA-7 | A rating is given, changed, taken away and remembered | `tracks_are_rated` |
| GLA-8 | Plays and last played count past nights and Serato, and Not played corrects them | `plays_are_counted` |
| GLA-9 | Music files and library of Serato are identical after all this | `nothing_is_written_in_the_files` |
| GLA-10 | With 10,000 tracks, covers and waves do not slow down scrolling, and do not stop the music | `a_large_library_with_covers_stays_fast` |
| GLA-11 | A database of version 0.2.0 is opened with everything in it | `the_data_of_an_older_version_stays` |
