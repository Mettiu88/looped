# Recording

`crates/looped/src/recorder.rs` writes the master to a file. What the user sees is in the [feature sheet](../features/recording.md).

## From the engine to the disk

1. The audio thread puts every frame of the master in a queue, as it is sent to the device. The queue is created with the output and holds 10 seconds, about 5 MB at 44.1 kHz.
2. A thread, started for each recording, empties it, turns the samples into whole numbers of 24 bits and writes them, up to 4,096 frames at a time. When there is nothing to do it sleeps for 20 ms.
3. `Recorder::update` follows that thread at every redraw, and takes the queue back when it has finished.

The audio thread never waits for the disk. If the queue is full, `Tap` counts the frames that do not fit, and as soon as there is room it sends that number: the writer puts as many silent frames in their place. So what comes later is where it should be, and the window can tell how much is missing.

## Beginning and end

An atomic value says what the window wants: nothing, record, or end. It is the audio thread that goes from "end" back to "nothing", after putting `Recorded::End` in the queue. With a simple on and off, a recording that fails before the next block of sound would be started and stopped without the audio thread knowing, and nobody would ever send the end.

If the output is closed, because the program ends or the sound card changes, its side of the queue disappears: the writer saves what is left and finishes. If the music [goes on by itself](settings.md#connections), another recording starts at once, or as soon as the first is saved. It may miss the first hundredths of a second, before the window has asked for it. The window waits for it only when the program closes, and that is why `App` declares the recorder after the output.

## The folder

`Recorder::chosen` is the folder in the [preferences](settings.md#preferences), if there is one; otherwise it is that of `Disk`, `looped` in the Music folder. The usual one is created when needed. A chosen one is not: if it is missing the recording does not start, because a folder created where a disk was to be plugged in would hide the mistake. The writing thread checks it, since a disk far away may take its time to answer, and keeps it until the end of the recording.

## The file

A WAV with whole numbers of 24 bits, which hold every sample as the sound card receives it, but for a rounding at -144 dB. The header contains the length, so once a second it is written again and the system is asked to put everything on the disk. After a sudden stop the file is valid up to that moment.

| Problem | What happens |
|---|---|
| The file exists | The name gets a number: `(2)`, `(3)` |
| 4 GB reached, the most that a WAV can describe | The file is completed and the next number follows, from the next frame |
| Writing fails | The header is written for what was there before, then what arrives is thrown away until the end |

## Tests

The disk is a trait, `Disk`. End-to-end tests use one that writes real files in a folder of their own, and can stand still, be full or have a low limit for the size of a file. They compare every sample of the file with what the sound card received.
