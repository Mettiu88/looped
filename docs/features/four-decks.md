# Four decks

## What it does

Two more decks, C and D, behind A and B: a third track, an a cappella or a long effect can be added without giving up the next track. On the console Shift with the Scratch button, which is also Deck Select, passes a side from one deck to the other.

## Behaviour

- **A and C are on the left, B and D on the right.** All four can play together. Each has everything: tempo, SYNC, cues, loops, pads, headphones, scratching.
- They keep letters, not numbers, because pads and samples are already numbered.

### Choosing the deck of a side

- With Shift and Deck Select on the console, or with the buttons A/C and B/D in the window. Both always agree.
- The controls of that side, on the console and in the window, act on the chosen deck. The other one goes on as it was.
- looped starts on A and B, and the console is told so, even if it had been left on the others.
- A button held while the side changes counts as released.

### Faders and knobs after the change

Volume, gain, equaliser, filter and tempo of the console are one set for two decks. After a change each one **does nothing until it reaches the position it has on the new deck**, as the tempo fader does after SYNC. Otherwise changing deck would change the sound. In the window a control that is waiting is drawn dimmer, and says why when the mouse is over it. Without a console nothing waits.

### In the window

- The panels below the waveforms show the chosen deck of each side.
- At the top there are two waveforms. When C or D has a track there are four, each half as high, in the order A, C, B, D, with their letter.
- The mixer shows the two chosen decks. When a hidden one has a track, its level is above the buttons that choose it, beside its letter in its colour, so that nothing plays unseen.
- A track dropped or loaded goes to the chosen deck of that side.

### Mixer and SYNC

- C is on the side of A for the crossfader, D on that of B.
- SYNC follows the chosen deck of the other side if it is playing, otherwise another one that is playing, the first in the order A, B, C, D, even on the same side. If nothing plays, the chosen deck of the other side.
- The arrows on the screens refer to the same deck.

## Not included

Choosing the side of the crossfader for each deck, four faders visible at once, a console with four channels, more than four decks.

## Acceptance criteria

| ID | Criterion | End-to-end test |
|---|---|---|
| DCK-1 | Four tracks play together, each with its own controls | `four_tracks_play_together` |
| DCK-2 | The side changes from console and window, and the hidden deck goes on unchanged | `a_side_passes_from_a_deck_to_the_other` |
| DCK-3 | Everything on that side of the console, pads and wheel included, acts on the chosen deck | `the_console_follows_the_chosen_deck` |
| DCK-4 | After a change, faders and knobs wait until they reach the position of the new deck | `controls_wait_after_a_change` |
| DCK-5 | Lights, meters and screens of all four decks are right | `the_console_shows_four_decks` |
| DCK-6 | The crossfader has A and C on one side, B and D on the other | `the_crossfader_has_two_decks_on_each_side` |
| DCK-7 | SYNC follows the deck it should, with any combination playing | `sync_chooses_the_right_deck` |
| DCK-8 | Buttons held during a change are released | `nothing_stays_pressed_after_a_change` |
| DCK-9 | With C and D empty, the window has two waveforms, and shows C and D only in the buttons to choose them | `two_decks_are_as_simple_as_before` |
| DCK-10 | The level of a hidden deck is shown with its letter and colour, and only if it has a track | `the_level_of_a_hidden_deck_says_whose_it_is` |
