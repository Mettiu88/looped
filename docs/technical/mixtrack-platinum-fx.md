# Messages of the Mixtrack Platinum FX

What the Numark Mixtrack Platinum FX sends and understands, over MIDI. It was recorded from a console while moving every control, and agrees with the mapping of [Mixxx](https://github.com/mixxxdj/mixxx). What was taken from there without being recorded is marked.

As a sound card it has four outputs, 44.1 kHz: channels 1-2 are the master, 3-4 the headphones. The name of its MIDI ports contains `MixTrack Platinum FX`.

Numbers are hexadecimal; `n` is 0 for deck A and 1 for deck B, then 2 for C and 3 for D; `m` is 4, 5, 6 and 7. How they are used is in [console](console.md).

| Control | Message |
|---|---|
| Play, Cue | `9n 00`, `9n 01` |
| Sync, the same with Shift | `9n 02`, `9n 03` |
| Cue with Shift | `9n 05` |
| Shift | `9n 20` |
| Scratch, the same with Shift: Deck Select | `9n 07`, `9n 08` |
| Headphone button | `9n 1B` |
| Pitch bend − and +, the same with Shift | `9n 0C`, `9n 0B`; `9n 2C`, `9n 2B` |
| Jog wheel: touch, turn | `9n 06`, `Bn 06` (relative) |
| Tempo | `Bn 09` and `Bn 29` (14 bits) |
| Gain, high, mid, low, filter, volume | `Bn 16`, `17`, `18`, `19`, `1A`, `1C` |
| Browse knob: turn, press, press with Shift | `BF 00` (relative), `9F 07`, `9F 06` |
| Pads 1-8, the same with Shift | `9m 14` to `1B`, `9m 1C` to `23` |
| Pad modes, as printed: Cue, Auto Loop, Fader Cuts, Sample | `9m 00`, `9m 0D`, `9m 07`, `9m 0B` |
| Shift and the Cue of the pads | `9m 02` |
| Loop, Loop 1/2, Loop x2 | `9m 40`, `9m 34`, `9m 35` |
| Loop 1/2 and x2 with Shift | `9m 36`, `9m 37` |
| Load A, Load B; with decks 3 and 4 | `9F 02`, `9F 03`; `9F 04`, `9F 05` |
| Effects: High Pass, Low Pass, Flanger | `98 00`, `98 01`, `98 02` |
| Effects: Echo, Reverb, Phaser | `99 03`, `99 04`, `99 05` |
| Levers of the effects, left and right | `B8 03`, `B9 03`: 0 in the centre, 1 and 2 at the two ends (which is which is not certain) |
| Wet/Dry; Beats (relative) | `B8 04` and `B9 04`; `B8 05` and `B9 05`, always both |
| Tap | `98 09` and `99 09`, always both |
| Crossfader, headphone volume, cue mix | `BF 08`, `BF 0C`, `BF 0D` |
| Master volume | `BE 23` |
| Level meter (to the console) | `Bn 1F` |
| Lights (to the console) | Same message as the button, value `7F` lit, `01` dim |
| Light of Fader Cuts (to the console, value from Mixxx) | `9m 07`, value `09` lit |
| Numbers on the screens (to the console, from Mixxx like the next two) | `F0 00 20 7F <n + 1> <what> <digits> F7` |
| Elapsed or remaining time; position, platter | `9n 46` with `00` or `7F`; `Bn 3F` from 0 to 52, `Bn 06` from `40` to `73` |
| Arrows up, down | `8n 09`, `8n 0A`, value 1 lit |
| Key lock | `8n 0D`, value `7F` lit. Taken from Mixxx, and seen on the console |
| All eight pads, or only the first four, for Fader Cuts | `F0 00 20 7F 03 F7`, `F0 00 20 7F 13 F7` |
| End of the light show, request for the positions | `F0 7E 00 06 01 F7`, `F0 00 20 7F 03 01 F7` |
| Goodbye | `F0 00 20 7F 02 F7` |

- The numbers on the screens are `01` BPM in hundredths, `02` tempo in hundredths of a percent, `03` duration and `04` elapsed time in milliseconds. Each byte is a hexadecimal digit, the highest first: 6 for the first two, 8 for the others. Except for the BPM, the first digit is the sign: 8 positive, 7 negative.
- Buttons send `7F` when pressed. When released, most send `8n` with the same number; the touch of the jog wheel sends `9n 06 00`.
- Knobs and faders go from 0 to `7F`, with the centre at `40`.
- The tempo goes from 0, at the top, to 16,383, with the centre at 8,192. The coarse part comes first. The fader at rest can be a couple of steps away from the centre.
- The jog wheel sends the steps since the last message: 1, 2, 3... clockwise, `7F`, `7E`, `7D`... anticlockwise. A turn is about 1,000 steps, and messages can be 3 ms apart.
- **Decks 3 and 4:** with Shift, the Scratch button gives that side of the console to the other deck. From then on `n` is 2 or 3, and `m` is 6 or 7. The console says which deck it is now with `9n 08`. Sent to the console, the same message with `7F` switches it, and it does not answer. It has only one position for each fader: from then on it gives it as that of the new deck. Shift is let go with the number of the deck that is there at that moment, not of the one where it was pressed.
- **Jog wheel with Shift:** touch and steps are the same as without it. Only the message of Shift tells them apart.
- **Jog wheel let go while turning:** it goes on sending steps for about a second, slower and slower. The touch can also be lost for a moment, for less than 0.1 seconds, during a slow turn.
- **Fader Cuts:** the console moves the crossfader by itself. While one of the first four pads is held it sends `Bn 08`, even 5 ms apart or less, and on release the real position with `BF 08`. The other four only say that they are pressed.
- The light of Scratch is `9n 07`, like the button.
- The level meters are full at `5A`.
- The answer to the request for the positions arrives at once.
