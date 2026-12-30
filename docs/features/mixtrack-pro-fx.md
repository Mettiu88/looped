# Mixtrack Pro FX

## What it does

Controls looped from the Numark Mixtrack Pro FX too, the console with two decks and no screens that is closest to the Platinum FX. Everything the two have in common works in the same way: see [console](console.md), [pads and loops](cues-and-loops.md#on-the-console), [scratch](scratch.md), [effects](effects.md#on-the-console) and [Fader Cuts](screens.md#fader-cuts).

**Not tried on a real console.** Its messages come from the mapping of [Mixxx](https://github.com/mixxxdj/mixxx), not from a recording. Website and changelog say so until somebody has tried it.

## Behaviour

### Which console is connected

- Each model is recognised by its own name, `MixTrack Platinum FX` or `MixTrack Pro FX`, in capitals or not. The window says which one is connected.
- Any other console, other Mixtracks included, is only a sound card: its controls are not connected. Until version 0.2.0 every Mixtrack was taken for a Platinum FX.
- With both models plugged in, looped takes the Platinum FX at startup and with Refresh. One that is already connected stays.

### What is different from the Platinum FX

| | On the Pro FX |
|---|---|
| Cue mix, headphone volume | The same controls, with messages of their own |
| Screens | There are none, and nothing is sent for them |
| Light of the key lock | There is none. The button, Pitch Bend + with Shift, works |
| Decks C and D | The console does not know them: looped does the change by itself, as below |

### Four decks

- Shift with Scratch passes that side to its other deck, as on the Platinum FX. The buttons in the window do the same.
- From then on the controls of that side, wheel included, act on the chosen deck, and its lights and level meter show that deck.
- Faders and knobs wait to reach the position of the new deck, [as they already do](four-decks.md#faders-and-knobs-after-the-change).
- A button or platter held during the change counts as released.

### To be checked on a real console

- The name of its MIDI ports, without which it is not found.
- How many steps a turn of the wheel has. It is taken to be about 1,000, as on the Platinum FX: otherwise scratching would be too fast or too slow.
- Whether it answers the request for its positions. If not, each control is aligned the first time it is moved.
- Lights, level meters, and Fader Cuts on all eight pads.
- That its sound card has the headphones on outputs 3 and 4.

## Not included

Two consoles at the same time, consoles of other families, mapping chosen by the user, the Tap button, playing in reverse with Shift and Scratch as Numark intended.

## Acceptance criteria

The tests are in `crates/looped/tests/e2e/mixtrack_pro_fx.rs`, with a console that exists only in memory. They check that looped follows the messages known from Mixxx, not that the real console sends them.

| ID | Criterion | End-to-end test |
|---|---|---|
| PFX-1 | The Pro FX is found, also when plugged in later, and the window says which console is connected | `the_pro_fx_is_found` |
| PFX-2 | The controls of another Mixtrack are not connected | `other_mixtracks_are_only_sound_cards` |
| PFX-3 | Decks, mixer, pads, effects and library work from the Pro FX | `a_mix_works_from_the_pro_fx` |
| PFX-4 | Cue mix and headphone volume move the same controls in the window | `the_headphone_knobs_of_the_pro_fx_work` |
| PFX-5 | Lights and meters follow the state, and nothing is sent for the screens | `the_pro_fx_has_lights_but_no_screens` |
| PFX-6 | Shift with Scratch, or the window, passes a side to its other deck: controls, wheel and lights follow | `a_side_of_the_pro_fx_can_pass_to_another_deck` |
| PFX-7 | A platter held while the side changes is released | `the_platter_of_the_pro_fx_is_released_by_the_change` |
