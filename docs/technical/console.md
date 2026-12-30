# Console

`crates/looped/src/console/` turns the messages of the Numark Mixtrack Platinum FX and Pro FX into events, and the state of the decks into lights. What the user sees is described in the feature sheets, [console](../features/console.md) and [Mixtrack Pro FX](../features/mixtrack-pro-fx.md), the messages in documents of their own, [one](mixtrack-platinum-fx.md) for [each](mixtrack-pro-fx.md).

| File | Contents |
|---|---|
| `mod.rs` | `Console`, `Model`, the events, and the traits `Midi` and `Port` |
| `platinum_fx.rs` | The messages of the Platinum FX, and nothing else |
| `pro_fx.rs` | The Pro FX, translated into the messages of the other one |
| `hands.rs` | What a wheel is being used for, and the direct path to the engine |
| `screens.rs` | What a screen shows, whatever the messages |
| `system.rs` | The real MIDI ports, through midir |

## From the hand to the sound

1. midir calls us from its own thread. Wheel and crossfader are sent to the engine at once, as described [below](#the-direct-path). `Decoder` turns each message into an `Event`, with positions already scaled from 0 to 1 or from -1 to 1. Every event then goes into a queue and the window is woken up.
2. `App::logic` empties the queue.
3. `App::handle` changes the state and sends the command to the engine, exactly as the mouse does. That is why window and console cannot disagree.

`logic` runs before every redraw, and also while the window is minimised, when nothing is drawn. Why the console goes through the window is explained in [architecture](architecture.md#window-and-console).

Unknown, incomplete and longer messages are ignored. The tempo comes in two messages, and moves only at the second one.

## Connection

The console is looked for by name, that of each `Model` in turn, at startup, with Refresh, and once a second as long as it is not there. We send it the end of its light show, the choice of all eight pads for Fader Cuts, the deck of each side, and a request for its positions: it answers with a message for every fader and knob, which are handled like any other. Nothing special happens if it does not answer.

Windows does not say when a MIDI device is unplugged, so once a second we check that the port is still in the list, which takes 0.3 ms. See also [connections](settings.md#connections). Buttons and platters that were held at that moment are released, or a deck would stay pushed or still for ever.

## The direct path

`Direct::receive` runs on the thread of midir. It sends the touch of the platter, the steps of the wheel and the crossfader to the engine, through the same queue as the window ([why](architecture.md#window-and-console)). The window sees the same events later: it shows the crossfader and the position, without sending them again.

`Hands` is what the two threads share: the queue of the engine that is playing now, which decks have scratching turned off and, for the Pro FX, the deck of each side.

## Jog wheels

A turn is about 1,000 steps. `Wheels` decides what each message is for. The thread of the console and the window have one each and, as they see the same events, they agree.

| Use | When | Who acts |
|---|---|---|
| Hold, scratch | The platter is touched, Scratch is on, Shift is not held | The engine, through the direct path. Each step is 1.8 ms of track. [How it follows](engine.md#under-a-hand) |
| Travel | Shift is held, touching or not | The window: each step is 30 ms, and those of one update make a single move |
| Push | Everything else | The window, as below |

Steps that arrive after the platter was let go are sent to the engine too, which ignores them unless the wheel is still carrying the track. While it is, the window does not take them as a push.

- **Paused**, each step of a push moves the track by 1.8 ms: a turn is a turn of a record at 33 1/3.
- **Playing**, each step of a push moves the track by 0.1 ms compared to where it would be, by changing its speed for a moment. `Tempo` keeps the distance still to go, and covers a part of it at every update: the faster the wheel turns, the greater the change, up to 40%. All of the distance is covered, whatever the rhythm of the updates.

These amounts are constants in `app.rs` and `hands.rs`.

## Sides

The console has two sides for four decks, and its messages already say which deck they are for. It tells when a side passes to another deck with Deck Select, and obeys when the window does it: `choice_messages` goes out with the lights, when it changes, and before asking for the positions. Lights and screens are always sent for all four decks, and the console shows those it needs.

The hand may be on the platter, or on Shift, when the deck changes, and leave on the other one. So `Wheels` keeps Shift by side, and a touch that ends frees both decks of its side.

**The Pro FX only knows A and B.** `pro_fx::translate` puts in each message the deck that is chosen for that side, and makes of Shift with Scratch a request for the other one. `Hands` keeps the choice, so that the next message is already for the new deck even if the window is busy. From there on it is as if a Platinum FX had spoken. Lights go the other way: each side shows its chosen deck.

## Cue point

`Deck` keeps the point and whether the deck is only being previewed, that is playing as long as Cue is held. Releasing Cue goes back only in that case, so pressing Play meanwhile makes the track go on. The button in the window calls the same function.

## Pads

The console sends the number of the pad, not its meaning: the mode is kept by `Deck`, and window and console share it. The buttons of the modes are lit by us. The message of Shift only matters for the wheels: pads and buttons send another number while it is held, so a pad pressed with Shift may be released without it.

Holding Auto Loop for half a second leads to the saved loops. `App::logic` measures it, because the console only tells when the button goes down and up. What the pads do is in [cues and loops](cues-and-loops.md) and [sampler](sampler.md).

## Lights

At every update the wanted lights are computed from the state and compared with those already sent: only the differences go out. When the program closes, the lights are dimmed and the console is told that we are leaving.

## Screens

Only for the Platinum FX: the Pro FX has none.

`App::screen` says what each deck shows, and `mark_messages` and `number_messages` turn it into messages, again sending only what has changed. The marks go out at every redraw: the platter has 52 for each turn of 1.8 seconds, so about 29 per second. While a track plays the time always changes, and its messages are longer, so numbers are updated 30 times per second at most: `Console::show_screens` counts the time since the last one. What changes meanwhile is sent at the next update.

Measured on the console, sending a time and two marks for each deck 20 times per second: 0.3 ms for a time and 0.04 ms for a mark on average, 0.8 ms at worst. At 30 times per second it is about 2% of the time of the window.

The mark of the key lock is one of those: its number comes from Mixxx, and works on the console. The button is Pitch Bend + with Shift, which has a number of its own.

The console computes the remaining time by itself, from position and duration. The arrows use the same rule as SYNC, `beats::closest`.

## Effects

Buttons, levers and knobs arrive on two channels, `8` for the left and `9` for the right, but only the levers belong to a side. Wet/Dry and Beats send the same message on both, so one is ignored: Beats would go two steps at a time.

A lever becomes `Event::Lever` with on or off: which end it is at makes no difference. The buttons send the same message with Shift, so `App` asks `Wheels` whether it is held, on either side. The six lights follow the same rules as the others, in `effect_messages`. They are lit or dim, and `Effects::lights` makes them blink with the clock of the application.

If the console disappears, both levers count as released.

## Fader Cuts

The movements of the crossfader made by the console arrive with a message of their own, `Event::Cut`. The first one keeps the position of before in `before_cut`; the real position, sent on release, forgets it. If the console disappears during a cut, that is where the crossfader goes back.

The messages are 5 ms apart or less, and take the direct path: the engine sees them at the next block, whatever the window is doing.

## Delay

Wheel and crossfader skip the first row of this table; under a hand, the smoothing adds 12 to 15 ms. For everything else, measured by asking the console for its positions seven times per second while the window redrew as if music were playing:

| From | To | Time |
|---|---|---|
| Message received | Command sent to the engine | 3-4 ms on average, 7 ms in 95% of the cases, 16 ms at worst once started |
| Command | Next audio block | Up to 10 ms |
| Audio block | Speakers, as reported by the sound card | 32 ms |

About **40 ms** in all. The time the console takes to notice the hand is not included. A window covered by another one makes no difference. **While it is minimised, the first part can take up to 110 ms**: eframe slows down windows that cannot be seen, and does not let us change it.
