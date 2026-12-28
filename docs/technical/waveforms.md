# Waveforms

`crates/looped/src/waveform.rs` measures the level of a track over time, `waveform_view.rs` draws it. What the user sees is described in the [feature sheet](../features/waveforms.md).

## Analysis

`Waveform::new` runs on the loading thread, on the decoded frames ([loading tracks](loading.md)):

1. left and right are averaged;
2. second-order filters split the sound into bass, mids and treble, at 200 and 2,500 Hz;
3. for each band, the highest level in every column of about 1/300 of a second is kept, in one byte.

It takes about 900 bytes per second of music, 240 KB for a track of 4.5 minutes. A second, shorter list of at most 1,024 columns covers the whole track.

The length of a column is a whole number of frames, so it depends slightly on the rate of the file. Times are always computed from the real length: two files at different rates stay aligned.

## Drawing

Each waveform is a single mesh, rebuilt at every redraw: up to three bars per column, the highest behind. The flag of the [cue point](console.md#cue-point) and the line of the position are drawn on top.

- **Scrolling:** `Waveform::part` gives the visible columns, joined into groups at least as wide as a point of the window. Groups always start at the same places in the track: otherwise the picture would shimmer while it scrolls.
- **Beats:** the lines of the [grid](beats.md) are drawn over the scrolling waveforms, grey, and red and thicker on the first beat of each bar.
- **Hot cues and loops:** each cue is a line of its colour with number and name at the bottom, on both waveforms. The part being repeated is covered in green, and In leaves a line until Out.
- **Whole track:** the bars before the position use dimmer colours. It behaves like a slider, and gives back the point under the pointer while the button is held.

There are two waveforms, or four of half the height as soon as deck C or D has a track. All of them receive the same `Zoom`, in seconds as they are heard. Each multiplies it by its tempo to know how much of the track to show, so tracks brought to the same tempo have beats at the same distance. Push and slow down are left out, or the picture would stretch at every touch.

While a deck is paused, dragging its large waveform sends a seek for every movement of the hand.

## A smooth position

The engine moves its position forward one audio block at a time, about every 10 ms: drawn as it is, the waveform would jerk. `Deck::follow` keeps a second position, only for drawing. It advances with the clock of the window, at the speed of the deck, and is pulled by a tenth of the difference towards the real one at every redraw. When the deck is paused, or they are more than 50 ms apart, it goes straight to the real one.

The position is that of the sound being computed. What comes out of the speakers is later by the delay of the sound card, about 30 ms: it is the same for every deck, and is not compensated.

## Speed

With four decks playing, preparing a redraw of the whole window takes about 1.5 ms on average and 3 ms at worst, in a development build on a recent desktop PC. A screen at 60 Hz allows 16.7 ms. The work of the graphics card is not included.
