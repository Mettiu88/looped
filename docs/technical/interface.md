# Interface

`main.rs` [answers the installer](updates.md#startup), sets up logging and the window, whose place is [remembered](settings.md), and starts `App` with the real hardware. `app.rs` contains `App`, the only screen, drawn with egui. `style.rs` and `icons.rs` contain its [style](#style). `deck.rs` holds what the window knows about a deck, `tempo.rs` contains the tempo fader with its buttons, `channel.rs` the knobs of a deck in the mixer, `effects.rs` the [effects](#effects), `fader.rs` and `knob.rs` the [faders](#faders) and the [knobs](#knobs) themselves, `jog.rs` the [jog wheels](#jog-wheels), `pickup.rs` the [controls that wait](#controls-that-wait), `meter.rs` draws the level meters, `pads.rs` the [pads](cues-and-loops.md), `sampler.rs` the panel of the [sampler](sampler.md), and `waveform_view.rs` the [waveforms](waveforms.md). The lower part of the window belongs to the [library](library.md): it takes all the height left by the decks, and the window opens at 1160 × 1080 points. The panel of the sampler, when it is open, takes its height from the library. Where less than `MIN_LIBRARY_HEIGHT` would be left, the waveforms get lower, and in a [low window](#low-windows) the sampler takes the place of the library. Reading files is described in [loading tracks](loading.md).

## Style

`style::apply` gives egui fonts and colours once, at the start. The style is dark whatever the colours of Windows are.

**Colours of the decks.** Inside `own`, everything belongs to a deck: it gets an identity of its own, and `selection.bg_fill` becomes the colour of the deck. Any control that is on takes its colour from there, ours and egui's alike, and outside it is light grey. Hot cues are the exception, with the colours chosen by the user. A unit test checks that texts can be read on all these colours, with the contrast that the accessibility guidelines ask for.

**Buttons.** `style::Button` has an icon, a word or both. It must be given a name and a hint: the name is for tests and screen readers, and both appear under the mouse, as "Load A: puts here the track selected in the library". The two are never the same text, or tests could not tell the button from its hint.

**Icons** are made of polygons, blocks and arcs on a square of 24 × 24. egui fills only convex shapes, so a star is two rhombuses, one over the other.

**Figures** such as BPM, key and time are written digit by digit, each in the same room: in Inter the 1 is narrow, and the numbers would tremble while they change.

**Places.** Heading, decks and mixer have a fixed size and put their parts in rectangles of their own, with `child`. The one thing that depends on the width is whether there are [jog wheels](#jog-wheels), and on the height whether decks and mixer are [low](#low-windows).

The fonts are Inter Regular and SemiBold 4.1, in `crates/looped/fonts` with their licence, the SIL Open Font License, and are part of the program. After them come those of egui, for the characters they do not have.

## Low windows

Below `LOW_WINDOW` points of height `App::is_low` is true, and heading, decks and mixer have a second set of sizes: `LOW_ROWS` for the parts of a deck, small knobs, narrower volumes. The controls are the same, drawn by the same code, so there is nothing to keep in agreement.

- `App::ui` shares out the height: heading and decks have theirs, then come the least of the waveforms, the library up to five tracks, the waveforms up to their most, and the library again. Messages take theirs from the waveforms.
- **Large library:** `show_decks` is not called. The panels of the decks also send the speed to the engine at every redraw, so without them `ui` does it. The button is read once for each redraw: its panel is drawn before the decks.
- **First opening:** the height of the screen is known only once the window is there. `App::fit_screen` compares them once, and leaves 80 points for title bar and taskbar.
- An area of egui remembers its size, so the window of the preferences has another `Id` for each height.

## State

`App` holds the [connections](settings.md#connections), the open `Output`, the last error, the zoom of the waveforms and the position of every control: crossfader, master, headphones and four `Deck`s with track, volume, tempo, knobs, play and position. **This is what the engine should be doing**, and the engine follows it:

- moving a control updates the state and sends one command;
- opening a device creates a new engine, which receives everything: tracks and positions too. Decks are paused first, unless the music goes on after a loose cable; the other controls stay put.

Two things come back from the engine at every redraw: the position of each deck, and whether it has stopped by itself. The other controls do not have to: the [console](console.md) goes through `App` too.

While the user holds the small waveform of the whole track, the deck shows where they are holding it rather than where the track is, and the track jumps only when the hand moves.

## Sides

`App::chosen` is the deck that the controls of each side are for: panels, mixer and console. `App::choose` changes it: it lets go of everything held on the previous deck, and passes the controls of the console to the new one. Everything else works on all four decks, chosen or not.

What is drawn for a deck has an identity of its own in egui, so that a mouse holding a fader does not pass to another deck when the console changes it.

## Preferences

The button with the gear opens [their window](settings.md#preferences), drawn after everything else. It is modal: the mouse does not reach what is behind, which is still drawn and still follows the console.

## Controls that wait

A fader of the console is in one place, but serves two decks. `Pickup` remembers where it is and whether it is waiting: then it does nothing until it comes close to the value of the deck, or goes past it between two messages. Close means 0.02 on a scale from -1 to 1, and 0.01 for the tempo, which is finer. There is one for each fader and knob of each deck, and `take_from` passes the position from the previous deck. SYNC makes the tempo wait in the same way.

## Update and drawing

`logic` does everything that must go on with the window minimised: following the engine, taking loaded tracks, updating meters and console. `ui` only draws and reacts to the mouse. While the window is hidden its clock stands still, so `logic` measures the time by itself.

## Tempo

`Tempo` keeps the value of the fader in hundredths of a percent, as a whole number: the speed heard is exactly the one shown. Push and slow down are added to it while their button is held, in the window or on the console, and so is the [jog wheel](console.md#jog-wheels); the engine only receives the resulting speed, when it changes. The exception is [SYNC](beats.md#sync), which needs more precision than the text can show.

The key lock is a value of `Deck`, not of `Tempo`: the speed is the same with it or without.

Those two buttons, the one of the cue point and the pads of the rolls also accept dragging, even if it does nothing. egui considers a click over after 0.8 seconds, and the push would end by itself.

## Effects

They are in the middle of the mixer, with the same things on both sides, as on the console.

`Effects` keeps what is the same for all decks: chosen effects, Wet/Dry and beats. Whether a deck is in them is a value of `Deck`, so that a new engine finds it again. `Deck::beat` is the time between the beats at the tempo of the fader, without pushes: at every update, if it has changed, the engine is told.

`App::release` takes a deck out of the effects when its side passes to the other one.

## Faders

`Fader` is the slider of egui, made invisible, with a drawing of ours on top: a cap between two rows of notches. So mouse, keyboard and screen readers work as egui does them. The end positions leave room for half a cap: the crossfader takes 220 points, and goes from one end to the other in 200.

## Knobs

egui has no knobs, so `Knob` draws its own. It goes from one end to the other in 200 points of dragging or 40 notches of the wheel, and sticks slightly to its place, as if it had a click there. To tests and screen readers it is a slider, with its value as text. In the window the value takes the place of the name only while the knob is held or under the mouse.

Without channels 3-4, Cue buttons and headphone knobs are disabled but keep their state, and work again when a suitable device is opened.

## Keyboard

`keyboard.rs` has `Keys`, the key of each action, and remembers those that are held. `app/keys.rs` turns them into the same `Event`s as the console, so a key, a button and the console cannot do different things. It runs at the beginning of `ui`, before anything is drawn, and not in `logic`, which is also called while the window is hidden and would see the same keys again.

- egui gives the place of a key as well as what is printed on it: the place counts.
- A held key keeps the deck it was pressed for: a change of deck ends what it does, and its going up is then ignored.
- The crossfader remembers where it was before the first cut, as with [Fader Cuts](console.md#fader-cuts). Moving it by hand or on the console forgets it.
- When the window is no longer in front nobody says that the keys went up, so `logic` lets go of all of them.
- The hints of the buttons take the key from the same `Keys`, through `Button::key`.
- `Keys` is a part of the [preferences](settings.md#preferences), and is changed by `preferences/keys.rs`. No key is ever in two places: `Keys::set` swaps them.
- egui has no name for letters such as Ò. What is printed on a chosen key is the text that comes right after it in the same redraw, and is kept with the key.

## Jog wheels

`Jog`, one for each deck, turns the movements of the mouse around the centre into turns, and draws the wheel. It adds up every movement since the last redraw, not only the last position, because a quick hand can go around a good part of the wheel in between. `App` decides what the turns do.

- **Scratching** sends `Hold` when the wheel is taken and let go, and `Drag` at every redraw in between, also with no movement, so that the engine knows how long each one took. The waveform does the same.
- **Pushing** is that of the console: `App::nudge` serves both.
- **Backspin:** a wheel of the console goes on sending steps when it is let go, the mouse does not. `Jog::spin` does it in its place, slowing down by 2.3 times the original speed each second, as measured on the console.
- **Letting go:** `Jog::grip` says what the mouse holds. The console, a change of deck, another window in front and a narrower window take it away, and the mouse has to press again. A narrower window does not take away the waveform, which can be scratched without wheels too.

While a wheel is held or spins, the window is redrawn at every refresh, also with the track paused.

## Redraw

Every redraw reads the state and draws the whole window. While a deck plays or a jog wheel is held, at every refresh of the screen, so that the waveforms scroll smoothly. Otherwise every 16 ms while a deck loads or a meter is moving, and at least every 100 ms the rest of the time, so counters and errors stay current.

## Meters

A meter rises at once and falls by 40 dB per second. Its number is a peak in dBFS, and reads "silent" from -60 down.

The bar is not proportional to the number: `along` puts 0 dB at 80% and gives each dB the same room down to -20, 1/30 of the bar. Below, the scale is closer. A scale straight from -60 to 0 would be nearly full all the time: a loud modern track stays between -11 and -1 dB. With this one it moves between 45 and 76% of the bar.

A deck can exceed 0 dB, for example with the gain up: the segments above 80% are red, and the bar is full at +6 dB. The mix cannot, because of the limiter: its last segment and "limiting" are lit for half a second after the limiter has worked. The console receives the same part of the bar, on its scale from 0 to 90.

## Rules

- `App` receives its `Backend`, `Desktop`, `Midi`, `Disk` and `Updates` from outside, so tests can use fake ones.
- Every control has a unique accessible name: tests find controls by it, and fail if one is missing. That is why it is "Play A" and "Play B", even if only an icon is shown. What is drawn by hand says what it is with `style::say`. Texts shown under the mouse can be found too, even without the mouse.
- Controls must fit in the smallest window, 1160 × 640 points, and in one of 940, where the layout changes: tests look for anything that is cut or over something else.
- Text uses only characters in Inter or in egui's bundled fonts. Others depend on the system, and the tests fail on them.
- States are never shown by colour alone.

## Logging

`tracing`, to the terminal in development builds and to [a file](updates.md#the-program) in the others: information from looped, warnings from libraries, only errors from `wgpu_hal`, which is very chatty.
