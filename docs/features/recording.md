# Recording the mix

## What it does

Records what the audience hears in a file, to listen to it again or share it.

## Behaviour

- **Rec**, at the top of the window, starts and stops. While it records it is red, with the time beside it. When it ends, the window says the name of the file.
- What is recorded is the master, after the limiter: decks, sampler and effects, with the volume of the master. Not the headphones.
- The file is a WAV, 24 bit, at the frequency of the sound card: about 16 MB per minute at 44.1 kHz.
- It goes into `looped` in the Music folder of the user, or in the folder chosen in the [preferences](preferences.md), with date and time as its name, for example `2026-12-28 21.30.05.wav`. "Show recordings" opens the folder. No file is ever overwritten.
- **The music comes first.** If the disk cannot keep up, the sound goes on, the missing part is recorded as silence so that the rest stays in time, and the window says how much is missing.
  The disk can stand still for 10 seconds before anything is lost.
- If the disk is full or disappears, the recording stops, what was recorded is kept, and the window says so.
- If the program or the PC stops suddenly, the file can still be opened, up to about a second before.
- Closing looped, or changing sound card, ends the recording and saves it.
- A WAV cannot be larger than 4 GB, more than four hours: beyond that the recording goes on in a second file, with the same name and a number, without losing anything.

## Not included

MP3 or other compressed formats, a list of the tracks played, recording the microphone or a single deck, cutting and editing, a button on the console, which has none for this.

## Acceptance criteria

| ID | Criterion | End-to-end test |
|---|---|---|
| REC-1 | The file contains exactly the samples sent to the master, from start to stop | `the_recording_is_what_was_heard` |
| REC-2 | Rec shows whether it is recording, and for how long | `the_window_shows_the_recording` |
| REC-3 | Every recording has a file of its own, and none is overwritten | `recordings_do_not_overwrite_each_other` |
| REC-4 | A slow disk does not touch the sound, and the missing part is reported | `a_slow_disk_does_not_stop_the_music` |
| REC-5 | If the file cannot be written, the recording stops, is kept and is reported | `a_full_disk_is_reported` |
| REC-6 | A recording cut short by a crash can be opened | `an_interrupted_recording_can_be_opened` |
| REC-7 | Closing and changing sound card save the recording | `the_recording_is_saved_on_closing` |
| REC-8 | Beyond the largest size it goes on in another file | `long_recordings_continue_in_another_file` |
