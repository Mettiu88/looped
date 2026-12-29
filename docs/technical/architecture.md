# Architecture

How looped is divided, and the choices that hold it together. Each part has a document of its own in the [index](../README.md#technical-documents).

## Building blocks

```text
 MIDI CONSOLE
   │      ▲
 events  LEDs
   ▼      │                                          ┌─► channels 1-2: master
 INTERFACE ────── commands ─►  ENGINE ──► OUTPUT ────┤
      ▲                       decks A ┐              └─► channels 3-4: headphones
      │                      B, C, D ┴► mixer
      │                          ▲  │
      └──── position, levels ◄───┼──┘
                                 │ decoded tracks
 LIBRARY ──► LOADING ────────────┘
             decoding, waveform, BPM
```

| Block | Responsibility | Knows nothing about |
|---|---|---|
| **Engine** | Decks, mixer, effects: takes commands, produces samples | Files, sound cards, windows, MIDI |
| **Output** | Opens the device and calls the engine | What a deck is |
| **Loading** | Decodes and analyses tracks in the background | Playback |
| **Interface** | Shows the state, sends commands | Audio samples |
| **Console** | Turns MIDI into events, and state into LEDs | The engine |
| **Library** | List, search and metadata of the tracks | The engine |

The interface holds the state of every control, and the console acts on that same state: whichever is used, the other one follows.

## Code structure

```text
crates/
├── looped-engine/    library: the engine, no I/O
└── looped/           application: everything else, one module per block
```

The engine is separate so that it can be tested without a sound card: commands in, samples out. The other blocks are modules of the application and become crates only if needed.

## Threads

| Thread | What it does | May it block? |
|---|---|---|
| Audio | Computes the next block of samples | **Never** |
| Interface | Draws, handles clicks and messages from the console | Briefly |
| MIDI | Receives messages, sends wheel and crossfader to the engine, wakes the interface up | Briefly |
| Loading, analysis | Read, decode, find beats and key | Yes |
| Recording | Writes the mix | Yes |
| Updates | Asks GitHub for a new version | Yes |

## The audio thread

The system asks for a new block of samples every 10 ms. If it arrives late, there is an audible gap. A lock or an allocation is usually fast, but nothing guarantees that it always is. So the audio thread **does not allocate, free memory, take locks, access files or write logs**.

- Commands arrive through a fixed-size queue. The threads that send them share its entrance with a lock that the audio thread never takes. If the queue is full, the sender knows: nobody waits.
- State comes out as atomic values: position, levels, play. The interface reads them at every redraw.
- Tracks arrive already decoded. The one being replaced goes back through another queue, and is freed elsewhere.
- Development builds abort if the audio thread allocates.

Every feature of the engine is therefore made of commands and state.

## Window and console

Messages from the console are handled by the thread of the window. With a queue of its own to the engine, the console would change things that the window does not know about, and the state of each control would live in two places. The price is a wait of 3-4 ms on average, about a tenth of the delay of the sound card.

**Wheel and crossfader are the exception.** While a wheel is turned a step arrives every 3 ms, and what is heard is the time between one step and the next: taken in irregular groups by the window, they would make the pitch of a scratch tremble. They go from the MIDI thread straight to the engine. The window receives them too, to show them, but does not send them again. There is one queue for both senders, because with two the order between them is lost, and an old position of the crossfader could cover a newer one. The [jog wheels of the window](interface.md#jog-wheels) cannot do the same: the mouse is only read at each redraw.

## Audio choices

- **The whole track stays in memory**, as stereo `f32`: about 21 MB per minute at 44.1 kHz. Seeking, loops and scratching are then immediate.
- **The engine runs at the sound card's rate.** A deck reads its track with interpolation, at a speed that covers both the tempo and the difference between file rate and card rate. One mechanism, no separate resampling.
- **Changing the tempo also changes the pitch**, as on a turntable, unless the [key lock](engine.md#key-lock) of the deck is on.
- **Every change of volume is gradual**, to avoid clicks.
- On Windows the sound goes through WASAPI in shared mode, with blocks of 10 ms. ASIO would be quicker, but needs a driver and its own tools to build.

## Libraries

| Task | Library |
|---|---|
| Sound card | `cpal` |
| Decoding | `symphonia` |
| Window | `eframe` / `egui`: redrawn at every frame from the current state, a good fit for what changes all the time, and can be driven by tests |
| Console | `midir` |
| Queues without locks | `rtrb` |
| Spectrums, for key lock and key | `rustfft` |
| Database, and reading that of Serato | `rusqlite` |
| Installer and updates | `velopack` |

The engine depends only on `rustfft`. Every library must have a licence compatible with GPL-3.0-or-later.
