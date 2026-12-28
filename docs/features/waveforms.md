# Waveforms

## What it does

Shows the sound of the two tracks: the point being played, scrolling, to compare the beats of the two decks at a glance; and the whole track, to see its structure and move around it.

## Behaviour

### Scrolling waveforms

- At the top of the window, across its full width, one above the other: deck A above, deck B below. With [four decks](four-decks.md) there are four.
- A fixed line in the centre marks the point being heard. The sound to come is on the right, the past on the left. The waveforms scroll underneath, and stand still when the deck is paused.
- **Both always use the same time scale**, so that beats that sound together are aligned vertically. It is the time as it is heard, at the [tempo](tempo.md) of each deck.
- **Zoom** is common to both: from 2 to 32 seconds across the window, 8 at the start. It changes with the − and + buttons or the mouse wheel over the waveforms.
- Before the beginning and after the end of a track there is only a flat line, and so on a deck without a track.

### Whole track

- Each deck shows the whole track in a small waveform: clicking or dragging on it moves the track.
- A line marks the current position, and the part already played is dimmer.

### Colours

- The sound is split into three bands, drawn one in front of the other, each as high as its level: **bass** (below 200 Hz) in violet, **mids** in orange, **treble** (above 2,500 Hz) in pale yellow.
- The three colours also differ in brightness, from dark to light, so they can be told apart without distinguishing the hues. They are the same on both decks.
- Heights are proportional to the level in the file: a quiet track looks smaller.

### Loading

The waveform is computed while the track loads, and appears together with it.

## Not included

Vertical waveforms, customisable colours, saving the analysis to disk, compensating for the delay of the sound card.

## Acceptance criteria

The tests are in `crates/looped/tests/e2e/waveforms.rs`. They read what the window draws, with tracks made on purpose: silence, single tones, short beats.

| ID | Criterion | End-to-end test |
|---|---|---|
| WAV-1 | Without a track there is a flat line, on both decks | `an_empty_deck_has_a_flat_waveform` |
| WAV-2 | A loaded track shows its waveforms, silent where the track is silent and high where it is loud | `the_waveform_follows_the_level` |
| WAV-3 | Bass, mids and treble have their own colours | `each_band_has_its_colour` |
| WAV-4 | The beat being heard is under the centre line, at the start, along the track and at the end | `the_centre_line_marks_what_is_heard` |
| WAV-5 | Playing makes the waveform scroll to the left, pausing stops it | `the_waveform_scrolls_while_playing` |
| WAV-6 | Beats at the same distance from the centre in time are aligned on the two decks, even with files at different rates | `both_decks_share_the_time_scale` |
| WAV-7 | Zoom changes both waveforms, within its limits, with buttons and wheel | `zoom_changes_both_waveforms` |
| WAV-8 | Clicking and dragging on the whole track moves it, playing or paused | `the_whole_track_moves_the_position` |
| WAV-9 | The whole track shows the position and dims what has been played | `the_whole_track_shows_the_position` |
| WAV-10 | Loading another track replaces both waveforms | `a_new_track_replaces_the_waveforms` |
