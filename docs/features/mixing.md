# Mixing two decks

## What it does

Mixes two decks with play, volumes and a crossfader. What the decks play is described in [playing real tracks](tracks.md).

## Behaviour

- **Decks:** each has a Play/Pause button. Pausing holds the position.
- **Volumes:** one per deck, from silence to full. They start at full.
- **Crossfader:** fully left only A is heard, fully right only B. In between, the combined power stays constant: in the centre each deck is 3 dB lower. It starts in the centre. A sharper curve, to scratch, is among the [preferences](preferences.md).
- **Master:** overall volume. It starts at half, to protect the ears.
- **Level meters:** one per deck, measured **before** its volume and after its [knobs](mixer.md), so a closed deck can still be checked; one for the master, measured at the output. The number, shown with the mouse over it, is in dBFS.
- **Protection:** the output never exceeds the maximum the sound card accepts. A [limiter](mixer.md#limiter) takes care of it.
- Every change is gradual (10 ms from one end to the other), to avoid clicks.
- Without an open device or a track, Play is disabled. Volumes, crossfader and master can still be moved and are applied to the next device.
- The top of the window holds the device controls, then the space for the waveforms, then deck A, mixer and deck B side by side.

## Not included

Keyboard shortcuts, remembering the volumes between sessions, other volume curves.

## Acceptance criteria

The tests are in `crates/looped/tests/e2e/mixing.rs`.

| ID | Criterion | End-to-end test |
|---|---|---|
| MIX-1 | At startup nothing is heard | `is_silent_at_startup` |
| MIX-2 | Each deck plays its own track, on channels 1-2 only | `each_deck_plays_its_own_tone_on_the_master_only` |
| MIX-3 | Pause silences one deck and leaves the other playing | `pause_silences_only_that_deck` |
| MIX-4 | A deck's volume changes only that deck, down to silence | `a_volume_changes_only_its_deck` |
| MIX-5 | At each end of the crossfader only one deck is heard | `crossfader_ends_isolate_a_deck` |
| MIX-6 | Along the crossfader the combined power stays constant | `crossfader_keeps_the_power_constant` |
| MIX-7 | The master changes everything, down to silence | `master_changes_the_whole_mix` |
| MIX-8 | With everything at full, the output stays within the maximum | `the_output_never_exceeds_the_maximum` |
| MIX-9 | Meters show each deck before its volume and the actual output, and fall back when the sound stops | `meters_follow_the_sound` |
| MIX-10 | Without a device, Play is disabled | `play_is_disabled_without_a_device` |
| MIX-11 | Positions set earlier apply to a newly opened device | `positions_survive_a_device_change` |
| MIX-12 | Moves made while the device is stuck are applied when it resumes | `moves_are_not_lost_when_the_device_is_stuck` |
