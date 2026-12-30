# Library

`crates/looped/src/library/` finds the user's music and shows it. What the user sees is described in the feature sheets of the [library](../features/library.md) and of the [library for the night](../features/library-for-the-night.md), and in the one of the [library at a glance](../features/library-at-a-glance.md). Hearing a track without a deck has [its own](../features/prelisten.md).

| File | Contents |
|---|---|
| `mod.rs` | `Library`: sources, search, order, Matches, selection, browse knob |
| `lists.rs` | The lists of looped: queue, playlists, nights |
| `details.rs` | Length, year, comment and date of each track, with its rating and its plays |
| `columns.rs` | Which columns are shown, and how wide |
| `panel.rs` | The panel with the selected track in large |
| `rating.rs` | The stars to rate a track, in the panel and in the menu |
| `../covers.rs` | Reads the covers inside the files |
| `../prelisten.rs` | The track heard in the headphones without a deck |
| `serato.rs` | Reads the database of Serato |
| `folder.rs` | Looks for music in a folder |
| `view.rs` | Draws everything |

## Sources

A source is a name, a list of tracks and a `Kind`. They are always in this order: the queue, the playlists, the Serato library with its crates, the folders, the history of this night, the past nights. At the start the first one that is not ours is open, unless [another was](settings.md). Crates share the tracks of the library instead of copying them.

Everything is read on other threads, which send what they find through a channel. `Library::update` collects it before every redraw, so the window never waits for a disk. Dropping the receiver, for example with "Refresh library", ends the thread.

## The database of looped

One SQLite file, `%LOCALAPPDATA%\looped\looped.sqlite`, holds what looped has to remember: [beats](beats.md#database), [key](key-and-loudness.md#database), [cues and loops](cues-and-loops.md#remembering), [samples](sampler.md), [settings](settings.md#settings), the lists below, [ratings](#ratings-and-plays) and [what the files say](#what-the-files-say).

- **Why not in the music files:** the data would follow a file that is moved, but a mistake of ours could damage the music.
- **Tracks are recognised by their path.** A file that is moved or renamed loses its data. Recognising the contents would mean reading every file from beginning to end.
- **Changes to the tables keep the data** of who already uses looped: `user_version` is there for this. A database made by a newer version is refused.

## Lists of our own

They are in the database. `playlist` and `playlist_track` hold the playlists, and the queue is the one with number 0. `night` and `played` hold what was played. A list keeps title, artist and the rest of each track, so that it can be shown even when Serato or the folder are no longer there. BPM and key found by looped are not copied: they are looked for by path, as for any other track.

`Library` does not know the database. Each action adds a `Change` to a list, which `App::save_lists` empties and writes at every update. A playlist is written again as a whole, a track played is one row more.

**Played.** `App::update_night` adds up, for each deck, the time in which the audience hears it: it plays by itself and not because Cue is held, there is a sound card, the master is not closed, and volume and crossfader together let through at least a tenth of the level. The crossfader follows the same curve as the engine, `crossfader_gains`. After the time in the [preferences](settings.md#preferences), 30 seconds if untouched, the track goes to the history and leaves the queue. The count starts again when a track is loaded. `Deck::is_counted` says that it has already gone there, so that changing the time does not count it twice.

**Nights.** A night ends when the last track of its history is older than the preferences say, 6 hours if untouched. This is checked at the start, at every track that counts, and while the window is drawn. New night ends it at once, and writes it in the column `ended`, or it would go on at the next start. Time comes from `Desktop::now`, which the tests replace.

**Order.** The column chosen for the lists of ours is separate from the one of the other sources, and is forgotten when another source is opened. Tracks can be moved only when there is none, and no search or Matches.

## What the files say

`AllDetails` knows length, year, comment and date of the tracks by the key of their path, so every source shows the same, also the playlists, which do not save them.

- When the sources have been read, a thread with low priority opens the files that are new or changed. Nothing is decoded: `loader::read_details` takes the length from the header and the rest from the tags. The comments in which iTunes writes numbers of its own are left out.
- The table `file` remembers what was found, with size and time of the last change: at the next start a file with the same two is not opened. A file that cannot be read is remembered too, and tried again only when it changes.
- `seen` is when looped first saw the file. It is the date shown for the tracks that are not in Serato.
- Loading or analysing a track measures its length exactly, and that one replaces what the header said.
- For year, comment and date Serato comes first, since the user may have written them there. For the length the file comes first: Serato often does not know it.
- The list is put in order again only at the end of the reading, or it would keep moving under the hand.

## Ratings and plays

`AllDetails` holds these too, by the key of the path.

- **Rating:** the column `rating` of the table `track`, from 1 to 5, or empty. `Library::rate` does not put the list in order again, or the track would run away from the hand.
- **Plays:** nothing is saved for them. At the start they are counted from the rows of `played`, so past nights are there without any conversion, and each track that counts adds one. Not played takes away the last, which is the one of this night. The `dj_play_count` of Serato is added when it is shown.

## Columns

`Columns` holds what the user has chosen, and is saved in the [settings](settings.md#settings). `Columns::layout` takes the width there is and gives the place of each column: those that matter least are left out until the title has 170 points, and the title takes what remains. The headings and the rows use the same places.

## Covers

`Covers` reads them only for the tracks in sight. Whoever draws asks for one, and until it is there gets nothing and draws a disc.

- What is missing at a redraw becomes the whole queue of two threads with low priority. So a fast scroll does not leave behind a long queue of tracks that nobody sees any more.
- The picture can be JPEG or PNG, up to 8,000 pixels a side. It is cut to a square and made small, 64 pixels for rows and decks and 480 for the panel. A picture that is broken, or that makes the decoder panic, is as if it were not there.
- 400 small ones and 6 large ones are kept, and then those seen the longest ago go away. Nothing is saved: reading them again is quick. **Refresh library** forgets them.

## Waves

`Waveform::wave` is the whole track in 512 columns at most, 1.5 KB, in the column `wave` of the table `track`. Analyse makes it, since it decodes the track anyway, and so does loading on a deck. They are all read at the start. A track without one counts as not analysed: this is how those analysed by an older version get theirs. Each row draws a column of the wave for every point of its width.

## Prelisten

In the engine it is one more slot of the [sampler](sampler.md#in-the-engine), `prelisten`, added to the cue and never to the mix. So it cannot reach the audience or the recording, and it does not count as played, which only decks do.

- A jump starts a second voice at the new point while the first one fades out. Unlike a short sound it rises from silence in 10 ms, or beginning in the middle of the music would click. If more jumps come before the old voice is gone, the last one counts.
- The gain that brings it to the common loudness is part of that rise, so a new track never changes the level of the one that is fading.
- The engine tells how many commands it has carried out, whether it is playing and where. As with the sampler, the window does not trust it until the number matches its own.

In the window, `Prelisten` has one track at most: its path, the `Loading` that reads it as for a deck, and the place. `App::update_prelisten` compares the path with the selected one at every update, so whatever changes the selection stops it, from the mouse or from the console. At the end, or when it stops, the engine is given nothing in its place: that is what frees the memory, about 20 MB a minute.

The buttons of the rows are drawn after all the rows. Otherwise one that appears would change the numbers that egui gives to the rows below it.

## Matches

`Library::matches` leaves in the list the tracks that [agree in key](key-and-loudness.md#which-tracks-agree) and whose BPM, or its half or double, is within the tolerance in the preferences, 6% if untouched. It compares with the BPM and the key that are heard now, those that the deck shows, and not with the ones of the file.

`App::going_on` gives the deck, the same that decides the marks of the keys. `Library::follow` takes another deck at once, but a new tempo only after it has been still for a second: otherwise the list would change at every step of the fader.

## Serato

`master.sqlite` is copied to looped's folder, together with `master.sqlite-wal`, which holds the changes that Serato has not yet moved into it. Only the copy is opened, then it is deleted. One reading at a time: with a quick second "Refresh library", two would use the same copy. So Serato can be running, and nothing of ours can damage its library. The tables we use are described in [files of Serato](serato-files.md#library).

Whether a file is there is checked on the disk: the mark of Serato is often wrong. Videos are left out.

## Folders

Files are listed first, one folder at a time, with their names as titles. Then the tags are read one file after the other. Links are not followed, because they could go round in circles.

The added folders are written in `%LOCALAPPDATA%\looped\folders.txt`, one per line. They are read again at every start.

## Search and order

For each track a simplified text is prepared once, without capitals and accents, with everything that can be searched. A search is then a simple look for each word. The list of the tracks to show is made again only when something changes, and only the rows in sight are drawn.

The BPM is the one of looped, if it has analysed the track, otherwise that of Serato, otherwise the [rough one](beats.md#analysis) of looped, with a ~ before it. "Analyse" passes to a [`Batch`](beats.md#many-tracks) the tracks of the source that looped has not analysed yet, whose key it has not looked for, or that have no [wave](#waves).

The key too is that of looped, or that of Serato for tracks not analysed. But if looped has found no clear key, there is a dash and not the key of Serato. The order is that of the codes, by number and then A before B. Which rows are marked is explained in [Key and loudness](key-and-loudness.md#which-tracks-agree).

## Loaded tracks

`App` tells `Library::show` which file is on each deck, and the rows show the letters of the decks where their file is, also the hidden ones. They are compared by path, so a copy of the same song is not marked.

## Browse knob

The list keeps the selected track in the middle, except near its two ends, where the list stands still and the selection moves. The distance is limited by us: egui would go past the end for one redraw, and the list would bounce.

Turns less than 0.04 s apart count as a fast turn: the longer it goes on, the more tracks each step skips, up to 16. A slow turn always moves by one.

Pressed, it goes from the sources to the tracks and back. Pressed with Shift, it puts the selected track in the queue or takes it out; without a selection nothing happens. If the queue itself is open, the next track is selected, so several can be taken out in a row.

The list of the sources shows only whole rows, as many as there is room for, or in the smallest window the last one would be cut.

## Speed

Measured with a library of about 5,000 tracks, in a development build on a recent desktop PC:

| What | Time |
|---|---|
| Copying and reading Serato's library, and looking for every file | 0.4 s, in the background |
| Searching, and redrawing three times | 6 ms |
| Changing the order, and redrawing three times | 6 ms |
