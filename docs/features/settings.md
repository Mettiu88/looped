# Settings and reconnection

## What it does

looped opens as it was left, and goes on by itself when a cable comes loose and is put back.

## Behaviour

Each thing is changed where it is used, and is simply found again. The few choices made once and for all are in the [preferences](preferences.md).

### What is found again

| What | How |
|---|---|
| Sound card | The one chosen by hand. If it is missing, see [below](#at-the-start) |
| Window | Size, place on the screen, maximised or not. If that screen is no longer there, it opens on the main one |
| Decks | The tracks, **paused** where they were, with their cue point. Also the deck chosen on each side, key lock, range of the tempo and mode of the pads |
| Mixer | Master, Cue/Mix, volume of the headphones |
| Effects | Which are chosen, Wet/Dry, beats |
| Sampler | Its volume, and whether its panel is open. Its slots too, as described in [sampler](sampler.md) |
| View | Zoom of the waveforms, quantise, elapsed or remaining time, chosen source and order of the library |

What could give an unpleasant surprise goes back to its place instead: volumes, gain, equaliser, filter, crossfader and tempo of the decks, headphones buttons, decks sent into the effects, and loops.

**The console still wins.** When it is connected, faders and knobs go where the real ones are, also those in the table.

Everything is saved a few moments after it changes, not only on exit: after a crash or a power cut looped opens almost where it was, at most 2 seconds earlier in a track.

A track that is no longer there leaves its deck empty, with a message, and is forgotten. If the saved data cannot be read, looped opens as the first time and says so.

### At the start

If the sound card chosen by hand is missing, looped uses the console or, without it, the default one, and says which card is missing. When that card appears:

- if no deck is playing, looped moves to it by itself;
- if something is playing, it does not touch the music: it says that the card is back, and Refresh moves to it.

"Playing" includes the sampler and a recording. The same happens to the console when it is turned on after looped, unless another card was chosen by hand: that choice stays until another one is made.

A card is recognised also in another USB port. One that appears but does not open, for example because another program has it, does not take the place of the one that works.

### When a cable comes loose

1. The sound stops, as it must, and the window says that it is waiting for that sound card. Every deck stays where it is.
2. looped looks for the card about once a second. It does **not** move to the speakers of the computer: in front of an audience it would be worse than silence. The user can still choose another card by hand, and then it stops waiting.
3. When the card is back, everything connects again: sound, controls, lights and screens.
4. Within **30 seconds**, the decks that were playing go on by themselves from where they stopped, together, so two tracks in time stay in time. After 30 seconds they stay paused: by then someone may have done something else, and music that starts by itself would be a surprise. They stay paused also if the card was lost because the computer was asleep, and so does a deck where another track was loaded meanwhile.

If only the controls of the console are lost, the music goes on, and they connect again by themselves.

A recording is saved up to the point of the interruption. If the decks go on by themselves, a new file begins by itself too, so the rest of the evening is not lost.

## Not included

More than one profile, keyboard shortcuts, choosing the outputs of the card, remembering volumes and equaliser, finding again tracks that were moved, copying the settings to another computer.

## Acceptance criteria

| ID | Criterion | End-to-end test |
|---|---|---|
| SET-1 | Everything in the table is found again when looped is opened | `the_window_is_found_as_it_was_left` |
| SET-2 | Volumes, knobs, crossfader, tempo and effects of the decks go back to their place | `nothing_surprising_is_remembered` |
| SET-3 | The tracks are on their decks, paused where they were, also without a regular exit | `tracks_are_found_where_they_were` |
| SET-4 | A missing track, or settings that cannot be read, are reported, and the rest works | `what_is_missing_is_reported` |
| SET-5 | With the console connected, its positions win over what was remembered | `the_console_wins_over_the_settings` |
| SET-6 | Without the chosen card another one is used, and the chosen one is taken when it appears, but not while something plays | `the_chosen_card_is_taken_when_it_appears` |
| SET-7 | Within 30 seconds the decks go on from where they stopped, in time with each other | `music_goes_on_after_a_loose_cable` |
| SET-8 | After 30 seconds they stay paused | `after_a_while_decks_stay_paused` |
| SET-9 | While it waits, looped does not play on another card, unless it is chosen by hand | `it_waits_for_the_same_card` |
| SET-10 | The controls of the console connect again by themselves, with lights and screens, and the music does not stop for them | `the_console_connects_again` |
| SET-11 | A recording that was interrupted goes on in a new file | `the_recording_goes_on_in_a_new_file` |

Refresh still works for who does not want to wait.
