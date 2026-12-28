# Effects

## What it does

Six effects to use on each deck from the effects section of the console: to leave a track with an echo, fill a pause, or make a passage rise.

## Behaviour

### The six effects

| Effect | What it does | What the beats change |
|---|---|---|
| High pass | Takes the lows away, more and more | Length of the sweep |
| Low pass | Takes the highs away, more and more | Length of the sweep |
| Flanger | The sound of an aeroplane passing by | Length of a turn |
| Echo | Repeats the sound in time, fainter and fainter | Time between repeats |
| Reverb | Puts the track in a large room | Length of the tail |
| Phaser | Like the flanger, softer and rounder | Length of a turn |

Names and order are those printed on the Mixtrack Platinum FX.

### On the console

| Control | What it does |
|---|---|
| Effect button | Chooses that effect and leaves the others. With Shift, adds it or takes it away |
| Lever of a deck, forward or back | Sends the deck into the chosen effects for as long as it is not in the centre |
| Wet/Dry | How much of the effect is heard, from nothing to only the effect |
| Beats | From 1/4 to 8 beats |

- The chosen effects, Wet/Dry and Beats are the same for all decks; the levers are one for each side, and act on the chosen deck.
- At startup Echo is chosen, with Wet/Dry at half and 1 beat.
- The buttons are lit when chosen, and blink while a lever is on.
- When a side passes to its other deck, the previous one leaves the effects. For the new one the lever has to go back to the centre and be moved again.
- Without a beat grid, the effects count at 120 BPM. With one, they follow the tempo of the deck. Pushing or slowing it down for a moment changes nothing.
- Wet/Dry acts as soon as it is turned: it does not wait to meet the value of the window.

### How they sound

- **High pass and low pass** start each time from the whole sound and close over the chosen beats: the first up to about 3,900 Hz, the second down to about 140. They stay there until the lever is released.
- **Echo** repeats at the chosen distance. Distances beyond 8 seconds, which only happen below 60 BPM, are halved, so that repeats stay in time.
- **Reverb** falls by 60 dB in the chosen beats.
- **Flanger and phaser** go up and down once in the chosen beats. They are deepest from about two seconds a turn, 4 beats at 120 BPM: quicker ones are lighter, so that voices stay in tune.
- **Wet/Dry at half** leaves the track at full and adds a full echo or reverb. Below, there is less of the effect; above, less of the track. For the other four it goes from one sound to the other.
- With more than one effect, the sound goes through them in this order: high pass, low pass, flanger, phaser, echo, reverb.
- **Tails go on:** when the lever is released, or the volume of the deck closed, echo and reverb die away by themselves. The effects are therefore after the volume of the deck and before the crossfader.
- Turning on and off, and changing effect or beats, make no clicks.
- The headphones hear the deck without effects, as they hear it before the volume.
- With no lever on, the sound is exactly the one without effects.

### In the window

In the middle of the mixer, three in a row as on the console: the six effects, Wet/Dry, Beats, and a button for each chosen deck, **Effects A** and **Effects B**, in place of its lever. The button stays on until it is pressed again. Shift with a click adds an effect.

## Not included

More than six effects, effects on the sampler or on the whole mix, the Tap button, settings other than Wet/Dry and Beats, effects in the headphones, VST plugins.

## Acceptance criteria

| ID | Criterion | End-to-end test |
|---|---|---|
| EFX-1 | Each effect changes the sound the way it should | `every_effect_does_its_job` |
| EFX-2 | Echoes arrive in time with the track, also after a change of tempo | `echoes_are_in_time` |
| EFX-3 | The lever acts in both directions until it is back in the centre, on its own deck only | `the_levers_send_a_deck_into_the_effects` |
| EFX-4 | Tails go on after the lever and the volume | `tails_die_away_by_themselves` |
| EFX-5 | Buttons, Shift and lights choose one or more effects | `effects_are_chosen_from_the_console` |
| EFX-6 | Without effects the sound is identical to that of the track | `no_effect_leaves_the_sound_alone` |
| EFX-7 | Nothing clicks, whatever is touched while playing | `effects_make_no_clicks` |
| EFX-8 | Window and console always agree | `effects_can_be_used_from_the_window` |
| EFX-9 | No combination, at any setting, grows without end | `effects_stay_under_control` |
