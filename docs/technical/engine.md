# Engine

Crate `looped-engine`. It takes commands and produces samples. It knows nothing about files, devices or windows, and forbids `unsafe`.

## Interface

| Function | Purpose |
|---|---|
| `Engine::new(sample_rate)` | Creates the engine at the device's rate |
| `apply(command)` | Changes what the engine is doing |
| `next_frame()` | Computes the next stereo frame of master and headphones |
| `take_levels()` | Highest levels since the previous call, and whether the limiter has worked |
| `take_replaced()` | A track that a load has replaced, to be freed elsewhere |
| `progress(deck)` | Position, completed jumps and spontaneous stops of a deck |
| `sample_progress(slot)` | Whether a slot of the sampler is playing |
| `prelisten_progress()` | Whether the prelisten is playing, and where |

Everything but `new` runs on the audio thread, so it never allocates, locks, does I/O or logs ([why](architecture.md#the-audio-thread)).

Tracks are never freed here. `apply` returns one that was overtaken by another load before its turn, `take_replaced` those that were on a deck. Until the replaced track is taken, the next load on that deck waits.

A new engine has empty decks, volumes at full, crossfader in the centre, **master and headphones closed**: nothing is heard until the application says how loud.

## Commands

| Command | Values |
|---|---|
| `Load(deck, track)` | A decoded `Track`, from the beginning. A playing deck goes on playing |
| `Seek(deck, seconds)` | Any point of the track |
| `Align(deck, own, other, beats)` | The beats of the deck, the deck to follow and its beats. Beats are a time and a distance in seconds |
| `Move(deck, seconds)` | A distance, backwards if negative. Nothing happens if it leads out of the track |
| `Hold(deck, held)` | A hand on the platter, or not any more |
| `Turn(deck, seconds)` | How far the wheel went. Ignored without a hand |
| `Drag(deck, seconds, time)` | How far the mouse went, and in how many seconds, 0.1 at most. The same |
| `SetLoop(deck, start, end)` | In seconds, at least 20 ms apart |
| `LeaveLoop(deck)`, `LeaveRoll(deck)` | From where the deck is, or from where it would be without the loop |
| `SetPlaying(deck, playing)` | |
| `SetSpeed(deck, speed)` | 0.25 to 2, where 1 is the original speed |
| `SetKeyLock(deck, on)` | Whether the pitch stays the original one |
| `SetGain(deck, gain)` | 0 to 40, multiplies the level: +12 dB of the knob and +20 of the [correction](key-and-loudness.md#loudness) |
| `SetEqualiser(deck, band, gain)` | 0 to 2, multiplies the level of a band |
| `SetFilter(deck, position)` | -1, only the deepest lows, to 1, only the highest highs. 0 is no filter |
| `SetVolume(deck, volume)` | 0 to 1 |
| `SetCrossfader(position)` | -1, only A and C, to 1, only B and D |
| `SetSharpCrossfader(on)` | Whether it cuts instead of fading |
| `SetEffect(effect, on)` | One of the six, for all decks |
| `SetEffectMix(mix)` | 0, no effects, to 1, only the effects. For all decks |
| `SetEffectBeats(beats)` | 1/4 to 8, for all decks |
| `SetEffectSend(deck, on)` | Whether a deck goes into the chosen effects |
| `SetBeat(deck, seconds)` | Time between its beats as they are heard, 0.2 to 2 |
| `SetMaster(volume)` | 0 to 1 |
| `SetCue(deck, on)` | |
| `SetCueMix(position)` | 0, only the decks chosen with `SetCue`, to 1, only the mix |
| `SetHeadphones(volume)` | 0 to 1 |
| `LoadSample`, `PlaySample`, `StopSample`, `TrySample`, `SetSampleVolume`, `SetSamplerVolume`, `SetSamplerCue` | See [sampler](sampler.md#in-the-engine) |
| `Prelisten(track, gain)`, `SeekPrelisten(seconds)` | See [prelisten](library.md#prelisten) |

Commands set a value, they never toggle or add: sending one twice does no harm. `Align` too: the second time the beats are already together. The exceptions are `Move`, `Turn` and `Drag`, which must be exact whatever the delay on the way, and `PlaySample`, which starts again from the beginning. Values out of range are brought back into range, and those that are not numbers are ignored.

## Signal path

```text
deck ─► gain ─► equaliser ─► filter ─┬─► volume ─► effects ─► crossfader ─► mix
                                     ├─► level of the deck
                                     └─► cue

sampler ─► its volume ─► mix
        └► cue

mix ─► master volume ─► limiter ─► master ─► mix level
cue + mix, by cue/mix ─► headphone volume ─► limiter ─► headphones
```

- **Equaliser:** two fourth-order Linkwitz-Riley crossovers, at 200 and 2,500 Hz, split the sound into three bands, which are multiplied by their gains and added again. With equal gains every frequency keeps its level. Only the phase changes, which cannot be heard. An all-pass filter gives the lows the same phase as the rest: without it there would be a dent near 2,500 Hz.
- **Filter:** a fourth-order low-pass or high-pass, made of two state variable filters, which stay stable while their frequency moves. The cutoff goes from 20 kHz down to 60 Hz to the left, and from 20 Hz up to 10 kHz to the right. In the centre the sound does not go through it.
- **Silence:** filters would ring for ever below any audible level. When their input is silent and what is left is under -120 dB, they are emptied.
- **Crossfader and cue/mix:** gains are the cosine and sine of an angle between 0° and 90°, so the sum of their squares is always 1. A sharp crossfader lets both sides through at full volume, and each closes in a straight line in the last twentieth of the way. The application uses the same function, `crossfader_gains`, to know what is heard.
- **Limiter:** delays the sound by 2 ms, so it knows about a peak before it comes out, and lowers the volume along a slope that ends with it. Then it takes about 0.1 s to go back up by two thirds. Within the maximum, samples are untouched.
- **Ramps:** every control goes through `Ramp`, which crosses its whole range in 10 ms (40 ms for the filter, which would thump). For the crossfader the ramps are on what it lets through of each side, not on its position: with the sharp curve a fast cut would otherwise open a deck in half a millisecond, with a click. The change of curve goes through them too. The price is that a leap from one end to the other lowers the volume for less than 10 ms.

## Decks

A `Track` holds all its frames in memory, at the file's own rate. A deck reads it at a position with a fractional part, which advances by *file rate / device rate × speed* per frame. The speed changes gradually, so pushing or moving the tempo fader never makes the sound jump.

The sound between two frames is computed by `Interpolator` from the 32 nearest ones, weighted by a sinc curve inside a Kaiser window. The weights are prepared when the engine is created, for 512 points between two frames, and blended in between. Exactly on a frame, the result is that frame: at the original speed and rate, the sound is the file untouched.

A cubic curve through 4 frames, the usual choice, is not enough. Measured with pure tones at 44.1 kHz, at speeds from 0.92 to 1.5:

| | Noise at 1 kHz | at 10 kHz | at 14 kHz | Level at 14 kHz |
|---|---|---|---|---|
| Cubic, 4 frames | -87 dB | -26 dB | -17 dB | -1.3 dB |
| Sinc, 32 frames | below -100 dB | -100 dB | -95 dB | unchanged |

Two mono sounds at 48 kHz take about 0.2% of a processor core.

There is no filter against aliasing: sounds that would end up above half the device's rate fold back. It matters only for a 96 kHz file on a 44.1 kHz card, or for very high speeds: at +8% it concerns sounds above 20.4 kHz, at +50% those above 14.7 kHz.

- **Pause** fades out, then the position stops.
- **Seek and load** fade out, jump and fade in, 10 ms each way. In silence they are immediate. If several arrive during the fade, only the last counts.
- **Align** is a jump too, of less than half a beat. Where it goes is worked out when the sound has faded out, from where both decks are at that moment, so no delay on the way can spoil it.
- **Move and loops** pass from one point to the other by hearing both for 10 ms, without a hole: see [cues and loops](cues-and-loops.md#in-the-engine).
- **End:** the deck pauses at the end of the track and counts a stop. Asked to play while at the end, or empty, it counts another stop: whoever controls it learns that nothing is playing.
- **Jumps** counts completed loads, seeks, alignments, moves and ends of loops. Comparing it with those sent tells whether the position is already the new one.

## Key lock

`Stretcher` (`stretch.rs`) gives the sound of a track at a position and a speed, at its original pitch. It is a phase vocoder, made for a track that is whole in memory: after a jump the sound is right from the first frame, without a delay. The simplest method, joining pieces of the track where they look alike, moved the hits by up to 18 ms. This one keeps them within 1.6 ms at ±8% and 4.5 ms at ±16%.

- **The position is that of the deck.** Tempo, loops, jumps and SYNC work as before, and do not know whether key lock is on. The stretcher only decides what is heard there.
- **Windows** of 70 ms are read at the original speed, one every quarter of a window, each around the point where the track will be when its middle is heard. They become spectrums, with left and right as the two parts of a complex number, so one calculation does both.
- **Phases:** for each window the stretcher also reads what comes a quarter of a window before it. That is the sound that would lead into it: comparing it with what was really heard tells how much to turn each frequency. Frequencies next to each other turn together, and so do left and right.
- **Hits:** when a fifth of the spectrum was not there in the window before, the phases are not turned.
- **Jumps:** if the deck is not where the stretcher expects it, it starts again from there and prepares at once all the windows needed. A deck has two, one for each of the points heard during a [crossfade](cues-and-loops.md#in-the-engine).
- **At the original speed, under a hand, and while the hand's speed fades away**, the track is read directly. From one to the other there is a crossfade of 10 ms.

Every method leaves a trace. Long notes very close to each other, below 200 Hz, tremble slightly, and very high notes with vibrato waver, more so at ±16%. A longer window would help the first and harm the second. The unit tests of `stretch.rs` hold the limits.

## Effects

`Effects` (`effects.rs`) comes after the volume of a deck and before the crossfader. Each deck has its own, because tails and turns are its own; the settings are the same for all. What each effect does is in the [feature sheet](../features/effects.md#how-they-sound).

- **Amount:** choosing an effect and sending a deck into it are two ramps, multiplied. At zero the effect is not computed, and the sound is the one that came in, bit by bit.
- **Filters** are those of the channel, moved along their scale by the beats. They start again from the open end once the sound has left them.
- **Flanger** adds a copy that is 0.5 to 5.5 ms late. Its delay changes by 0.8% at most, or notes would be heard out of tune: turns quicker than two seconds are shallower. The **phaser** adds one that has gone through four all-pass filters, between 440 and 4,400 Hz at most. For the same reason they never move a note by more than 3 Hz, and turns quicker than a second and a half are narrower.
- **Volume:** flanger and phaser lower the sound by what their copy adds on average, at any Wet/Dry. A single note can still grow by 3 dB or fade away: that is the effect.
- **Echo** reads 8 seconds of memory at the distance of the beats. When the distance changes it passes from one to the other in 20 ms; a further change waits for that to end.
- **Reverb** has eight delays between 30 and 73 ms, each of which feeds all the others, after two short filters that blur the hits. What comes back depends on the wanted length, and so does the level, or long tails would also be louder.
- **Tails** are fed by the amount, but heard regardless of it: that is how they outlive the lever. Under -120 dB they are emptied and are not computed any more.

## Under a hand

`Hand` (`hand.rs`) knows where the wheel has brought the track, and at each frame says how far the track goes to get there. It behaves like a spring that never goes past its target, so the track ends up exactly where the steps say, and nothing is lost on the way.

- **Steps** arrive in groups, one for each block: each group is spread over 10 ms. The spring adds 12 to 15 ms of delay. A stiffer one would let the single steps be heard as a tremble.
- **The mouse** is read once for each redraw, too seldom for that: at 60 Hz the pitch of a steady movement would go up and down by 10%, and spreading each movement over a longer time only trades it for delay. So `Drag` says how long a movement took, and `Movements` plays them one after the other, each at its own speed, beginning 12 ms late. Commands only arrive between two blocks, and in that time the next one is there. A steady movement then has a steady pitch, within 0.1%. Movements that pile up beyond 60 ms are hurried.
- **Touching** brakes the track without ever sending it back. Below a tenth of the original speed the sound fades, and still it is silent.
- **At the ends** the wheel slips: turning back, the track comes back at once.
- **Loops and the end of the track** do not stop a hand. Jumps move the track and the point where the hand is, together.
- **Release:** the track goes on if the wheel is still or slow. It keeps following a wheel that is faster than the track by 0.3 times the original speed, or that goes backwards faster than that. For the first 80 ms it follows any wheel that moves, because the console can lose the touch. A paused track waits until the wheel stops.
- **Afterwards** the speed goes back to the tempo in about 10 ms, to avoid a click.

## Cost

With two decks playing, equalisers, one filter and headphones in use, 20 seconds of sound took 0.15 s to compute on a recent desktop PC, in a development build: less than 1% of a processor core. A block of 10 ms takes 104 µs with two decks playing and everything on, 131 with four, and 138 with four of them under a hand.

Key lock, on four decks at +7%, takes an average block from 135 to 213 µs, and the longest one to 0.45 ms. With files at another rate than the card, 0.43 ms on average and 0.94 at most. A jump costs five windows at once, about 1 ms. The worst case found, four loops of 50 ms on files at another rate, takes 3.7 ms.

The six effects together, on four decks, add 0.28 ms on average. The most expensive is the reverb, 0.12 ms.

## Tests

Next to the code, at 44.1, 48 and 96 kHz where the rate matters: pitch and level, crossfader curve, no jumps when moving any control, levels, wrong values, headphones. For the filters: response at several frequencies and rates. For the limiter: delay, highest level, distortion, release. For the interpolation: noise and level of pure tones at several speeds, edges of the track. For decks: speed, pause, end, seeks, replaced tracks, loops over many turns and changed at any moment, moves, rolls. For the key lock: level and purity of chords at several rates, hits, vibrato, stereo, first frame after a jump, loops. For the effects: distance of the echoes and length of the reverb at every rate, tails that end in exact silence, level of a noise through each of them, notes that stay in tune through flanger and phaser, which do not change the volume either, wrong values. For the hand: speed and exact position, braking, lost touches, backspin, both ends, jumps and loops.
