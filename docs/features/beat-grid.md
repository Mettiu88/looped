# BPM, beat grid and SYNC

## What it does

Finds the tempo and the beats of each track, draws a line on every beat of the waveforms, and brings a deck in time with the other one by pressing SYNC. When the computer is wrong, the grid is corrected by hand and the correction is kept.

## Behaviour

### Analysis

- A track is analysed when it is loaded, in the background: it can be played at once, and BPM and grid appear as soon as they are ready.
- "Analyse" in the library does the same for all the tracks of the chosen source that still need it, so that the BPM column is filled. It shows its progress, can be stopped, and leaves the computer free enough for the music to go on.
- When it ends it says so, and how many files could not be read: those are tried again the next time. If there was nothing to do, it says "Nothing left to analyse".
- Results are saved: a track is analysed only once.
- The tempo is taken as constant for the whole track, between 70 and 180 BPM. If no regular beat is found, there is no grid and the window says so.
- **A track played by hand** often has a tempo that moves by one or two percent. It gets an **approximate BPM**, written as ~128, if at least three quarters of its parts, 20 seconds each, agree within 3%. It counts in the BPM column and in [Matches](library-for-the-night.md#matches), and follows the tempo fader. The console [shows it](screens.md), without arrows. It gives no grid, so no lines and no SYNC: they would soon be out of time. If Serato has a BPM for the track, that one is shown in the library.

### On the decks

- Each deck shows its BPM, following the tempo fader: a track of 120 BPM at +5% shows 126.0.
- The large waveforms have a thin line on every beat, and a stronger one on the first of every four.

### Correcting the grid

| Button | What it does |
|---|---|
| ×2, ÷2 | Doubles or halves the BPM, when the count is right but twice as fast or slow |
| BPM − and + | Changes the BPM by 0.01 |
| Beat 1 here | Moves the grid so that the first beat of a bar is at the centre line |
| Tap | Pressed on the beat at least four times, sets the BPM by hand, also where no beat was found. Only while playing |
| Reset | Goes back to what the computer found |

Corrections are saved at once.

### SYNC

- Pressing SYNC, in the window or on the console, gives the deck the tempo of the other one **and** lines up the beats. It is done once: from then on both controls are free, and jog wheel and pitch bend still work.
- Double and half tempos count as equal: 87 BPM goes with 174.
- While playing, the track jumps by less than half a beat, without clicks. While paused, only the tempo changes.
- If the tempo needed is outside the range of the fader, the range grows.
- If only one of the two is playing, the beats are not lined up: there is nothing to hear yet.
- After SYNC the tempo fader of the console is no longer where the tempo is. It takes over only when it reaches it, so that touching it does not break the mix. It is an exception to "the console always wins", like the change of [deck](four-decks.md#faders-and-knobs-after-the-change).
- **Loading a track on that deck, or pressing Shift and Sync on the console, undoes SYNC:** the tempo goes back to where the fader is, with the range of before. Without this, two very different tracks could leave a deck far from its speed, with no way back from the console.
- Without a grid on both decks SYNC is disabled.

### Saved data

BPM, grid and corrections of each track are in the [database of looped](../technical/library.md#the-database-of-looped), found again by path. Music files and Serato's library are never changed.

## Not included

Tracks with a changing tempo, SYNC that keeps following the other deck, reading the grids saved by Serato, metronome.

## Acceptance criteria

The tests are in `crates/looped/tests/e2e/beat_grid.rs`, on synthetic tracks whose tempo is known.

| ID | Criterion | End-to-end test |
|---|---|---|
| BPM-1 | The BPM of tracks between 70 and 180 is found within 0.05, and the beats within 10 ms | `bpm_and_beats_are_found` |
| BPM-2 | A track without a beat has no grid, and the window says so | `tracks_without_a_beat_have_no_grid` |
| BPM-3 | The BPM shown follows the tempo | `the_bpm_follows_the_tempo` |
| BPM-4 | Lines are drawn on the beats, stronger on the first of four, at every zoom and tempo | `the_grid_is_drawn_on_the_beats` |
| BPM-5 | Every correction does what the table says | `the_grid_can_be_corrected` |
| BPM-6 | Results and corrections are found again at the next start | `the_grid_is_remembered` |
| BPM-7 | Analysing a source fills its BPM column, can be stopped, and causes no dropouts | `a_source_can_be_analysed`, `analyse_says_how_it_ended` |
| BPM-8 | A track played by hand has an approximate BPM, without grid and SYNC, that Matches accepts | `a_track_played_by_hand_has_a_rough_bpm` |
| SYN-1 | SYNC matches tempo and beats, also between double and half tempos, from window and console | `sync_matches_tempo_and_beats` |
| SYN-2 | SYNC makes no clicks and stays in time for minutes | `sync_is_clean_and_stays_in_time` |
| SYN-3 | After SYNC the fader of the console takes over only when it reaches the tempo | `the_fader_takes_over_after_sync` |
| SYN-4 | Without two grids SYNC is disabled | `sync_needs_two_grids` |
| SYN-5 | Loading a track, or Shift and Sync on the console, gives the tempo back to the fader | `the_tempo_goes_back_to_the_fader` |
