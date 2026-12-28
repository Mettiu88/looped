# Key and loudness

## What it does

Shows which tracks go well together, and plays them all at the same volume. looped finds the musical key of each track and marks in the library those that agree with what is playing. It also measures how loud each track sounds, and evens it out before the gain knob, which is left for taste.

## Behaviour

### Key

- It is found together with the BPM: when a track is loaded, and with **Analyse** for a whole source. Tracks analysed by a version that did not look for the key are done again, without losing the corrections of their grid.
- It is written as a code from 1A to 12B, the one DJs use, with its musical name beside it on the deck: "8A Am". A stands for minor, B for major. In the library there is the code, and the name is under the mouse.
- **Two tracks agree** if they have the same code, if the letter is the same and the number is one more or one less (12 is next to 1), or if the number is the same and the letter is not. So 8A agrees with 7A, 9A and 8B.
- In the library, the **Key** column can be sorted, by number and then by letter. While a deck plays, the tracks that agree with it have a mark beside their code, not only a colour. If more than one deck plays, the last one started counts. One that is only heard by holding Cue or a pad has not started.
- **The tempo changes the key** when key lock is off: about 6% is a semitone. The deck shows the key that is heard, the nearest one, and the library follows that. With key lock the key stays the same.
- A wrong key is corrected in the panel opened by **Grid**: **Key...** opens a list of all the 24. **Reset**, at its end, goes back to the one found. Corrections are saved at once.
- Tracks not analysed yet show the key written by Serato, if there is one, as with the BPM.
- Without a clear key, for example for drums alone or speech, there is a dash.

### Loudness

- It is measured as radio and streaming services do (the standard is ITU-R BS.1770), over the whole track. A low note and a high one of the same strength do not sound equally loud, and pauses do not count.
- Every track is brought to **−14 LUFS**: louder ones go down, quieter ones go up. None goes up so far that its peaks would be over full scale, so a few very dynamic tracks stay a little quieter. And none goes up by more than 20 dB: that would be a recording of almost nothing, with a deafening noise.
- It is measured while the file is read, so it is ready before the track can be played: the volume never changes by itself while something plays.
- **The gain knob does not move.** It stays at the centre, on the console too, and adds to this. Levels in the window and on the console show the result.
- **Auto gain**, a button beside Quantise, turns it off for who prefers to do everything by hand. It is on at the beginning, and is [remembered](settings.md). A deck that is playing takes the change at its next track, even if it is paused meanwhile; a paused one at once.
- The files are never changed. Neither are the samples of the sampler, which have a volume of their own.

## Not included

Changing the key of a track, SYNC of the key, keys that change during a track, writing key or loudness in the files, evening out inside a track (compression).

## Acceptance criteria

The tests are in `crates/looped/tests/e2e/key_and_loudness.rs`, on synthetic tracks whose key and loudness are known.

| ID | Criterion | End-to-end test |
|---|---|---|
| KEY-1 | The key of simple music is found in all the 24 keys, and shown on deck and in the library | `the_key_is_found` |
| KEY-2 | Without a clear key there is a dash | `noise_has_no_key` |
| KEY-3 | The key shown follows the tempo, but not with key lock | `the_key_follows_the_tempo` |
| KEY-4 | The library marks the tracks that agree with the last deck started, and sorts by key | `tracks_that_agree_are_marked` |
| KEY-5 | A key can be corrected and reset, and is remembered | `the_key_can_be_corrected` |
| KEY-6 | Tracks analysed before get their key from Analyse, and keep the corrections of the grid | `old_tracks_get_their_key` |
| VOL-1 | Quiet and loud tracks come out equally loud, within 0.5 dB, from the first sample | `tracks_sound_equally_loud` |
| VOL-2 | No peak goes over full scale because of it | `quiet_tracks_do_not_go_over` |
| VOL-3 | The gain knob stays at the centre, and adds to it | `the_gain_knob_adds_to_it` |
| VOL-4 | Auto gain can be turned off, never touches a playing deck, and is remembered | `auto_gain_can_be_turned_off` |
