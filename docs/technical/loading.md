# Loading tracks

`crates/looped/src/loader.rs` reads an audio file into memory. `desktop.rs` asks the operating system for folders and for the position of the pointer.

## From the file to the deck

```text
library ──────┐
              ├─► Loading (own thread) ─► LoadedTrack ─► Command::Load ─► engine
dropped file ─┘
```

1. `Deck::load` starts a `Loading`. The deck goes on with the track it has.
2. A thread decodes the whole file with symphonia into stereo `f32` frames, at the file's own rate, then computes its [waveform](waveforms.md), measures its [loudness](key-and-loudness.md#loudness) and reads the [cues of Serato](cues-and-loops.md#reading-serato).
3. At a later redraw the window takes the result: it keeps title, artist, waveform and audio, and sends the audio to the engine.
4. If the database does not know the [beats](beats.md) or the [key](key-and-loudness.md) of the track, another thread starts looking for them. The track can already be played.

Replacing a `Loading` drops the previous one: its thread is told to stop, and its result has nowhere to arrive. That is why the last load always wins.

The window keeps its own reference to the audio, so that it can hand the track to a new engine when the device changes. Tracks replaced in the engine come back through a queue ([audio output](audio-output.md)).

## Files

| Topic | Choice |
|---|---|
| Formats | MP3, WAV, AIFF, FLAC, M4A (AAC). The extension decides whether to try, the content how to decode |
| Channels | Mono goes to both sides, stereo as is, more are refused |
| Length | At most 30 minutes, 30 seconds for the [sampler](sampler.md), checked on the declared length and again while decoding |
| Damage | A damaged packet is skipped. If the file cannot be followed any further, what was read so far is kept |
| Title, artist | From the tags; without a title, the file name |
| Errors | One sentence for the user, followed by the cause given by the system or the decoder |

Files are opened read-only.

## Speed

An MP3 of 4.5 minutes takes about 0.3 s to load, in a development build on a recent desktop PC.

## Folder dialog and dropped files

`Desktop` is a trait, so tests can answer in place of the user. `SystemDesktop`:

- opens the dialog on its own thread (`rfd`), because it blocks until the user answers. macOS only allows dialogs on the main thread: to be revised when we support it;
- reads the position of the pointer from Windows. The window library does not follow the pointer while a file is being dragged, so it would not know on which deck the file was dropped. This, and lowering the priority of the threads that analyse many tracks, are the only `unsafe` code in the project.
