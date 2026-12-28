# Mixer and headphones

## What it does

Prepares the next track in the headphones while the audience hears the other one, then blends the two: levels them with the gain, makes room with the equaliser, brings one in or out with the filter.

## Behaviour

### Channel of each deck

The sound goes through gain, equaliser, filter, volume and crossfader, in this order.

- **Gain:** from -12 to +12 dB, to bring tracks recorded at different levels to the same one. It starts at 0 dB, on top of the [automatic gain](key-and-loudness.md#loudness).
- **Equaliser:** three knobs, low, mid and high, with the same limits as the colours of the waveforms: 200 and 2,500 Hz. Fully left the band disappears, in the centre it is unchanged, fully right it is 6 dB louder.
- **Filter:** one knob. In the centre it does nothing. To the left it takes away the highs, more and more, down to the deepest bass; to the right the lows, up to the highest treble.
- The deck's meter shows the level **after** gain, equaliser and filter and before the volume: it is the one to look at when matching two tracks.
- Knobs are turned by dragging up and down or with the mouse wheel. A double click goes back to the centre. The value is shown while the knob is turned or under the mouse.
- Nothing changes when loading a track or changing device: the knobs stay where they are, as on a real mixer.

### Headphones

- Each deck has a **Cue** button: when it is on, the deck is heard in the headphones, whatever its volume and the crossfader. Both can be on together.
- **Cue/Mix** goes from the chosen decks only, on the left, to what the audience hears, on the right. It starts on the left.
- **Headphone volume** starts at half. The master volume does not affect the headphones.
- They come out of **channels 3-4** of the sound card. On a device with only two channels the headphone controls are disabled, and the window says why. Nothing of the headphones ever reaches the master.

### Limiter

- Cutting what exceeds the maximum would distort. The limiter lowers the volume for a moment instead, on master and headphones separately. It acts only when needed: below the maximum the sound is untouched.
- To act before the peak arrives, it delays the sound by about 2 ms.
- While it works, "limiting" appears under the meter of the mix: a sign to lower the gains.

## Not included

Choice of the equaliser's frequencies, headphones on a second sound card, split headphones (cue in one ear and mix in the other), microphone.

## Acceptance criteria

The tests are in `crates/looped/tests/e2e/mixer.rs`.

| ID | Criterion | End-to-end test |
|---|---|---|
| EQF-1 | With every knob in the centre, the sound of each deck has the level and the balance of the file | `centred_knobs_change_nothing` |
| EQF-2 | The gain changes the level of its deck by the value shown | `the_gain_changes_the_level` |
| EQF-3 | Each equaliser knob removes or raises its own band and leaves the others | `each_equaliser_knob_acts_on_its_band` |
| EQF-4 | The filter removes highs to the left and lows to the right, more and more | `the_filter_removes_highs_or_lows` |
| EQF-5 | Moving any knob while playing makes no clicks | `knobs_move_without_clicks` |
| EQF-6 | Dragging, wheel and double click move the knobs | `knobs_follow_the_mouse` |
| EQF-7 | Knobs keep their place when loading a track and when changing device | `knobs_survive_loads_and_devices` |
| EQF-8 | A deck's meter shows its level after gain, equaliser and filter, before the volume | `deck_meters_include_the_knobs` |
| CUE-1 | Cue sends a deck to channels 3-4, whatever its volume and the crossfader, and never to the master | `cue_is_heard_in_the_headphones_only` |
| CUE-2 | Cue/Mix goes from the chosen decks to the mix | `cue_mix_blends_decks_and_master` |
| CUE-3 | Headphone and master volumes are independent | `headphone_volume_is_independent` |
| CUE-4 | With two channels the headphone controls are disabled with the reason, and work again on a device with four | `headphones_need_four_channels` |
| LIM-1 | Within the maximum the sound is untouched; beyond it, the output stays within the maximum without the distortion of a cut | `the_limiter_avoids_distortion` |
| LIM-2 | The window says when the limiter is working | `the_window_shows_the_limiter` |
