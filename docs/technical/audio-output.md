# Audio output

Module `crates/looped/src/audio/`. It chooses a device and runs the engine on it.

| Type | Role |
|---|---|
| `Backend` | Trait: lists devices, at once or on another thread, gives their format, starts a stream |
| `SystemAudio` | Real backend, through cpal (`system.rs`) |
| `Output` | An open device. Used by the interface; dropping it stops the audio |
| `Renderer` | Owns the engine and fills the device's buffers. Lives on the audio thread |
| `Events` | How a backend reports dropouts and errors |

End-to-end tests replace `SystemAudio` with an in-memory backend ([testing](testing.md)).

## Opening a device

The master goes to channels 1-2 and the headphones to channels 3-4. Devices with fewer than four channels have no headphones (`Format::has_headphones`).

`Output::open` asks the backend for the device's default format, creates engine and renderer at that rate, then hands them to `Backend::start`. The commands it receives are in the queue before the device starts: the engine takes them all together before its first block. Only `f32` samples are supported: it is what WASAPI offers in shared mode.

`preferred` picks the first device whose name contains "mixtrack", then the system default, then the first in the list. When it is used, and when the card chosen by hand comes first, is described in [settings and connections](settings.md#connections).

## Communication between threads

| Direction | What | How |
|---|---|---|
| Interface and console → audio | Commands | Lock-free queue of 1,024 (`rtrb`). The two senders share its entrance with a lock |
| Audio → interface | Frames played, dropouts, levels, limiter at work, progress of the decks, whether a hand is on them | Atomics |
| Audio → interface | Replaced tracks, to be freed | Lock-free queue of 256 |
| Audio → recording | Frames of the master, only while [recording](recording.md) | Lock-free queue of 10 seconds |
| Audio → interface | Stream errors | Queue of 16; if it is full, the error is dropped |

The renderer empties the command queue at the start of every block, so a command takes effect within one block (10 ms on WASAPI). `Output::send` never waits for the audio: if the queue is full, which only happens when the device is stuck, commands are kept aside in order, and `Output::update` sends them at the next redraws.

`Output::sender` gives the entrance of the queue to the thread of the console ([direct path](console.md#the-direct-path)). There is one queue and not two so that commands arrive in the order in which things happened.

A command may hand back a track, so the renderer takes one only if there is room to return it. At the end of each block it also collects the tracks replaced on the decks. `Output::update` empties that queue, and there the memory is freed.

`Output::position` is unknown while a load or a seek is on its way: the position published by the audio thread is still the one before the jump. `Output::stopped` tells once that a deck has stopped by itself.

A level is the highest since it was last read, so the interface does not miss peaks between two redraws.

`Renderer::render` runs inside `assert_no_alloc`: in development builds the program aborts if the audio thread allocates or frees memory. The check is not present in release builds.

## Errors

A fatal error means the audio has stopped: the interface closes the output, shows the message and [waits for the card](settings.md#connections). A device change, a denied real-time priority and a dropout reported by cpal are only logged.

## Dropouts on Windows

cpal 0.18 does not report interruptions of WASAPI output, so `DeviceBuffer` detects them:

1. The first request finds the device's buffer empty, so it reveals its full size.
2. In later requests, the part not requested is the audio still queued: the time left to deliver the new block.
3. If rendering takes longer than that, it counts as a dropout.

Verified by blocking the audio thread on purpose for 100 ms. On other systems nothing is counted. With ASIO, which asks for fixed-size blocks, the method must be revised.
