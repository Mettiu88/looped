# looped

**A DJ mixing application written from scratch in Rust**: four decks, a mixer, headphone cueing and coloured waveforms.

**[Website](https://looped-dj.vercel.app)** · [Guide](https://looped-dj.vercel.app/guide) · [Download](#download)

![The looped window in dark grey: two scrolling waveforms at the top, then the two tracks with their pads, the sampler, the decks with their jog wheels, the mixer, and the library. Everything of deck A is blue, everything of deck B is orange](docs/images/window.png)

> **Preview.** Everything below is built and covered by tests, but looped is young: try it at home before a night in public. It is developed and tested on Windows, with a Numark Mixtrack Platinum FX. The controls of the Mixtrack Pro FX are there too, but nobody has tried them on a real one yet. Other consoles work as sound cards only.

## Download

Get `LoopedDJ-win-Setup.exe` from the [latest release](https://github.com/Mettiu88/looped/releases) and open it. It installs for your user only, without asking for an administrator. You need Windows 10 or 11, 64 bit; it is tested on Windows 11.

**Windows may warn you**, because the installer is not signed yet. If it does, press **More info**, then **Run anyway**. If you prefer, [build it yourself](#build-it).

### Code signing policy

looped is not signed yet: we are asking the SignPath Foundation to accept it. If they do: free code signing provided by [SignPath.io](https://signpath.io), certificate by [SignPath Foundation](https://signpath.org). Committer, reviewer and approver: [Mettiu88](https://github.com/Mettiu88). Read the [whole policy](https://looped-dj.vercel.app/code-signing) and the [privacy page](https://looped-dj.vercel.app/privacy).

### Updates

When a new version comes out looped tells you, and installs it only when you press the button. Removing looped leaves your library and your recordings where they are.

## What it does

- **Finds your music:** add your folders, search as you type, load with the mouse or from the console.
- **Shows what a track is like before it is loaded:** its cover, the wave of the whole track, length, year and comment, the stars you gave it and how often you played it, in columns that you choose.
- **Brings what you already have:** if you use Serato DJ, its library and crates are there, with the cues and loops saved in your MP3s.
- **Helps during the night:** a queue of what comes next, playlists of your own, a mark on what was already played, the history of past nights, and **Matches**, which leaves in sight only the tracks that go well with the one playing.
- **Plays your files:** MP3, WAV, AIFF, FLAC and M4A (AAC), up to 30 minutes long. They are only read, never modified.
- **Shows the music:** two waveforms scroll one above the other on the same time scale, so you can see whether the beats line up. Bass is violet, mids are orange, treble is pale yellow.
- **Has four decks:** two on each side, with one set of controls that passes from one to the other. Each has its colour on everything that belongs to it.
- **Finds the beat:** BPM and beat grid of each track, drawn on the waveforms, with buttons to correct them behind **Grid**. **Sync** brings a deck in time with the other one.
- **Finds the key:** each track has its code, from 1A to 12B, and the library marks those that go well with what is playing.
- **Evens out the volume:** quiet and loud tracks sound equally loud, so the gain knob is left for taste. **Auto gain**, at the top, turns it off.
- **Jumps and repeats in time:** eight hot cues for each track, with names and colours, loops from a quarter of a beat to 32, saved loops, rolls and beat jump.
- **Plays jingles:** a sampler with eight slots over the mix, each with its volume and a mode: once, as long as it is held, or in a loop. Sixteen sounds are already there, from the air horn to the applause.
- **Matches the tempo by hand:** a fader for each deck, with a range of ±8%, ±16% or ±50% and steps as small as 0.01%, plus two buttons to push a track or slow it down for a moment. With **key lock** the pitch stays the same.
- **Mixes:** gain, three-band equaliser, filter and volume for each deck, crossfader, and a limiter that keeps the output from distorting.
- **Has six effects:** high pass, low pass, flanger, echo, reverb and phaser, in time with the track. Echo and reverb die away by themselves when a deck leaves them.
- **Scratches:** a hand on the jog wheel holds the track like a record, backspins included. The mouse does it on the waveform and, in a wide window, on jog wheels, with keys to cut the sound.
- **Works from the console:** play, cue, jog wheels, tempo, equaliser, faders, pads, lights and screens of the Mixtrack Platinum FX. Tracks are chosen and loaded from there too.
- **Records the mix:** what the audience hears, in a WAV file.
- **Starts again from where you were:** tracks on their decks, sound card, effects, library. If a cable comes loose and is put back within 30 seconds, the music goes on by itself.
- **Adapts to you:** behind the gear, a crossfader that fades or cuts, protection of the deck that plays, the keys of the keyboard, the folder of the recordings.
- **Previews in the headphones:** listen to the next track while the audience hears the current one, on a deck or straight from the library without loading it. It needs a sound card with four outputs, like those built into most DJ consoles.

Each feature, with its limits, is described in the [documentation](docs/README.md#features).

## First steps

1. Choose the sound card at the top. A Mixtrack console is selected by itself.
2. Choose a track in the library at the bottom and press the arrow of **Load** on a deck, or drag it there. If it is empty, press **Add folder** first.
3. Press **Play**, the large round button, on one deck.
4. Prepare the other one: while it is paused, drag its large waveform to put a beat on the centre line. **Cue point**, the round button near Play, plays from there as long as you hold it, then goes back. With a four-output card, press the headphones to hear it there.
5. Start it and press **Sync**, or match the tempo with its fader and line up the beats with the double arrows, **Push** and **Slow down**. Then move the crossfader.

Knobs turn by dragging up and down or with the mouse wheel. A double click brings them back to the centre. With the mouse over it, every button says its name and what it does.

## Your data

- **Your music is never modified**, and neither are the libraries of other programs: looped only reads them.
- Everything stays on your computer, in `%LOCALAPPDATA%\looped`. There is no account, and nothing is collected.
- **looped uses the Internet only for new versions**: it asks GitHub when it starts, and downloads one when you say so. The question can be turned off in the preferences. More in the [privacy page](https://looped-dj.vercel.app/privacy).

## Build it

You need [rustup](https://rustup.rs) and Visual Studio, or its Build Tools, with "Desktop development with C++". The right version of Rust installs itself.

```sh
git clone https://github.com/Mettiu88/looped
cd looped
cargo run --release
```

The first build takes a few minutes.

## How it is made

| Part | What it contains |
|---|---|
| [`crates/looped-engine`](crates/looped-engine) | The audio engine: decks, mixer, effects. No files, devices or windows, and no `unsafe` |
| [`crates/looped`](crates/looped) | The application: window, sound card, console, library, loading, waveforms |
| [`docs`](docs/README.md) | What each feature does, and how the code works |

One principle comes before all the others: **the audio never stops**. The audio thread never waits for anything, and development builds abort if it so much as allocates memory. Every feature is written down before it is built, and each of its criteria is checked by a test that uses the window and listens to the result.

looped is developed with the help of Claude, an AI model by Anthropic, under the direction and the ears of a person.

## Contribute

Bug reports, ideas and code are welcome: start from [CONTRIBUTING.md](CONTRIBUTING.md). A console we do not support yet is one of the most useful things you can bring.

## License

[GPL-3.0-or-later](LICENSE). looped is an independent project, not affiliated with Serato or Numark. Their names are trademarks of their owners.

The applause and the cheering are [recordings in the public domain](crates/looped/sounds/README.md); the other sounds are computed by looped. The window is written in [Inter](https://rsms.me/inter/), under the [SIL Open Font License](crates/looped/fonts/Inter-LICENSE.txt).
