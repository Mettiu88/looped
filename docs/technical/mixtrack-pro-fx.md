# Messages of the Mixtrack Pro FX

What the Numark Mixtrack Pro FX sends and understands, over MIDI. **Nothing here was recorded from a console:** it comes from the mapping of [Mixxx](https://github.com/mixxxdj/mixxx), compared with that of the [Platinum FX](mixtrack-platinum-fx.md). Whoever has one can help by checking the list at the end.

Everything that looped uses has the same message as on the Platinum FX, except:

| | Platinum FX | Pro FX |
|---|---|---|
| Cue mix, headphone volume | `BF 0D`, `BF 0C` | `BE 27`, `BE 2F` |
| Shift with Scratch | `9n 08`, and the side passes to another deck | `9n 08`, and nothing else changes |
| Channels of the decks, `n` and `m` | 0 to 3, 4 to 7 | 0 and 1, 4 and 5 |
| Load | `9F 02` to `9F 05` | `9F 02`, `9F 03` |
| Screens, light of the key lock | Yes | Not in the mapping, so nothing is sent |

End of the light show, pads for Fader Cuts, request for the positions and goodbye are the same too.

## To be checked

| What | What we suppose |
|---|---|
| Name of the MIDI ports | It contains `MixTrack Pro FX`. Nobody has confirmed it, and without it the console is not found |
| Steps in a turn of the wheel | About 1,000. The mapping of Mixxx is set to 1,024, which is a setting and not a measure |
| Answer to the request for the positions | One message for each control, at once |
| Fader Cuts | All eight pads, with `Bn 08` while held and `BF 08` on release |
| Level meters | Full at `5A` |
| Sound card | Four outputs, with the headphones on 3 and 4 |
