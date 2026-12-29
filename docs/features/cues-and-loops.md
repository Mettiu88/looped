# Hot cues and loops

## What it does

Marks points in each track to jump there with a pad, repeats a part of it for as long as you like, and moves along it by beats. Everything is kept with the track, and what Serato saved in the files is found again here.

## Behaviour

### Hot cues

- Each deck has eight, shown on both waveforms with number, colour and name.
- An empty one is **set** at the current point. A full one **jumps** there:
  - while playing, the music goes on from that point;
  - while paused, it plays from there **as long as it is held**. On release it goes back to that point and pauses, unless Play was pressed meanwhile: then it goes on. The point also becomes the one of the Cue button.
- A right click opens its menu: name, colour among eight, delete. On the console Shift and the pad delete it.
- They are saved with the track, at once.

### Loops

- **Automatic:** repeats 1/4, 1/2, 1, 2, 4, 8, 16 or 32 beats from the current point. Choosing the same length again, or pressing the loop button, leaves it.
- **By hand:** In marks the beginning, Out the end, and the loop starts. They also work without a grid.
- **Saved:** each track has eight places. An empty one saves the loop being played, a full one starts its loop. They have a name and a colour, like hot cues.
- **Roll:** the loop lasts as long as it is held. On release the track goes on from where it would have been without the loop.
- Halving and doubling change the length while the loop plays.
- The part being repeated is coloured on the waveforms.
- The end of a loop goes back to its beginning without clicks, and exactly in time: after a hundred turns it is still on the beat.
- Jumping outside a loop leaves it.
- Choosing another length while a loop plays keeps its beginning.
- Loops shorter than a beat can begin on a fraction of it, also with quantise.

### Beat jump

Moves the track by 1, 2, 4 or 8 beats, forwards or backwards. If a loop is playing, the loop moves too. If there is no track that far, nothing happens.

### Quantise

One button for the whole window, the magnet at the top, on by default. When it is on and there is a [beat grid](beat-grid.md):

- hot cues and both ends of a loop are set on the nearest beat;
- a jump while playing keeps the beat: the track lands at the same distance from the beat it had before.

When it is off everything happens exactly where and when it is asked. Automatic loops, rolls and beat jump need a grid: without it they are disabled.

### Cues saved by Serato

- Serato writes hot cues and loops inside the music files. The first time a track is loaded they are read and copied into looped, with colours and names.
- From then on looped's own are used: changes made in one program do not reach the other. "Read from Serato again", the button "Serato" beside the loop buttons, brings Serato's back, replacing those of looped after asking.
- The files are only read, as always. This works for MP3 files.

### In the window

Each deck has a row of eight pads, and above it their five modes: Hot Cue, Auto Loop, Roll, Saved, Jump. On the console Roll is Auto Loop with Shift.

### On the console

| On the console | What it does |
|---|---|
| Pads in Hot Cue mode, the button Cue of the pads | The eight hot cues; with Shift they delete |
| Pads in Auto Loop mode | The eight lengths; with Shift they roll |
| Pads in Cue Loop mode, a long press of Auto Loop | The eight saved loops; with Shift they delete |
| Pads in Beat Jump mode, Shift and the button Cue of the pads | Jump back by 1, 2, 4, 8 on the first row, forward on the second |
| Loop button | Loops 4 beats, or leaves the loop |
| Loop 1/2 and x2 | Halve and double the loop; with Shift they are In and Out |

Pads are lit when they contain something or while their loop plays. Those that jump are lit as long as they are held. The window shows the same.

## Not included

Writing cues into the files or into Serato, cues in formats other than MP3, automatic cues, effects on the pads.

## Acceptance criteria

The tests are in `crates/looped/tests/e2e/cues_and_loops.rs`. The files with Serato's cues are written by the tests.

| ID | Criterion | End-to-end test |
|---|---|---|
| HOT-1 | A hot cue is set, jumped to while playing and paused, and deleted, from window and console | `hot_cues_are_set_and_used` |
| HOT-2 | Hot cues are drawn on both waveforms with their colour, and name and colour can be changed | `hot_cues_have_names_and_colours` |
| HOT-3 | Hot cues and saved loops are found again when the track is loaded later, also after closing looped | `cues_and_loops_are_remembered` |
| HOT-4 | Jumps make no clicks | `jumps_make_no_clicks` |
| HOT-5 | On a paused deck a hot cue plays as long as it is held, or goes on if Play is pressed meanwhile, from window and console | `hot_cues_play_as_long_as_they_are_held` |
| SER-1 | Cues and loops of Serato appear at the first load, and never replace those of looped without asking | `cues_of_serato_are_read` |
| SER-2 | Damaged or unknown data in a file is ignored, and the file is never changed | `damaged_cues_are_ignored` |
| LOP-1 | Every automatic length repeats exactly its beats, still in time after a hundred turns | `loops_stay_in_time` |
| LOP-2 | A loop makes no clicks, and leaving it goes on from where it is | `loops_are_clean` |
| LOP-3 | Halving and doubling work while the loop plays | `loops_can_be_halved_and_doubled` |
| LOP-4 | In and Out make a loop, also without a grid | `loops_can_be_set_by_hand` |
| LOP-5 | A loop is saved, started again and deleted | `loops_can_be_saved` |
| LOP-6 | After a roll the track is where it would have been | `a_roll_does_not_lose_time` |
| JMP-1 | Beat jump moves by the right number of beats, together with the loop | `beat_jump_moves_by_beats` |
| QNT-1 | With quantise, cues and loops start on the beat and jumps keep it; without, they are exact | `quantise_keeps_the_beat`, `a_loop_begun_without_the_grid_is_on_the_beat` |
| QNT-2 | Without a grid what needs it is disabled | `without_a_grid_what_needs_it_is_disabled` |
| PAD-1 | Pads and loop buttons of the console work in every mode, and their lights follow the state | `pads_work_and_light_up` |
| PAD-2 | A pad that jumps is lit while it is held on the console, also in the window, and never stays lit | `a_pad_that_jumps_is_lit_while_it_is_held` |
