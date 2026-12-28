# Screens and Fader Cuts

## What it does

The screens on the decks of the console show what is playing, so that a mix can be followed without looking at the computer. The Fader Cuts mode of the pads works too: it cuts the sound in rhythm, moving the crossfader by itself.

## Behaviour

### Screens

Each screen shows, for its deck:

| On the screen | What it is |
|---|---|
| BPM | The one being heard, so with the tempo applied. An [approximate one](beat-grid.md#analysis) is shown too, without the ~, because the screen only takes figures. 0 if it is not known |
| Tempo | Change from the original speed, as a percentage |
| Time | Elapsed or remaining, as chosen in the window |
| Position | How far the track is, on the ring around the platter |
| Platter | A mark that turns with the track, one turn every 1.8 seconds like a record at 33 1/3 |
| Arrows | Which way to move the tempo to reach the BPM of the other deck. Off when they are equal, or when one is not known or approximate: there they would say that two tracks are in time when they are not. As with SYNC, double and half count as equal |

- Numbers are the same as in the window, and change with it: tempo, SYNC, jumps, loops and jog wheel included.
- The window always shows both times. Clicking on one chooses it for the console, for both decks, and makes it brighter than the other. looped starts with elapsed.
- A deck without a track shows zeros. On exit the screens go back to zeros.
- Position and platter follow every redraw of the window, the numbers 30 times per second at most. Only what changes is sent, so that buttons and lights stay quick.

### Fader Cuts

- The button Fader Cuts chooses the mode and lights up, like the other modes.
- While a pad is held, **the console itself** moves the crossfader, each pad with its own rhythm. looped follows those movements, in sound and in the window. On release the crossfader goes back to where the real one is.
- The console is asked to use all eight pads: by itself it uses only the first four.
- In this mode the pads do nothing else.
- There is no such mode in the window, because the cuts are made by the console. While it is on, the pads in the window are disabled.
- If the console is unplugged during a cut, the crossfader goes back to its last real position.

The movements of the crossfader go [straight to the engine](../technical/architecture.md#window-and-console), so that the cuts are sharp.

## Not included

Rhythms chosen by the user, cuts tied to the BPM, other information on the screens such as key or title.

## Acceptance criteria

| ID | Criterion | End-to-end test |
|---|---|---|
| SCR-1 | The screens show BPM and tempo of each deck, and follow tempo fader and SYNC | `the_screens_show_bpm_and_tempo` |
| SCR-2 | The time follows the track, elapsed or remaining as chosen in the window | `the_screens_show_the_time` |
| SCR-3 | Position and platter follow the track, also after a jump | `the_screens_show_the_position` |
| SCR-4 | The arrows say which way the other BPM is, and go off when they are equal | `the_arrows_lead_to_the_other_bpm` |
| SCR-5 | Without a track, without a BPM and on exit the screens show zeros | `empty_screens_show_zeros` |
| SCR-6 | Nothing is sent when nothing changes, and the numbers no more than 30 times per second while playing | `the_screens_do_not_flood_the_console` |
| SCR-7 | The Fader Cuts button chooses its mode and lights up; its pads do not play hot cues | `fader_cuts_is_a_mode_of_the_pads` |
| SCR-8 | The cuts of the console are heard and seen, and on release the crossfader goes back to its place | `cuts_move_the_crossfader` |
| SCR-9 | Unplugging the console during a cut brings the crossfader back | `a_cut_does_not_stay_without_the_console` |
| SCR-10 | An approximate BPM is shown and follows the tempo, and the arrows stay off on both decks | `a_rough_bpm_has_no_arrows` |
