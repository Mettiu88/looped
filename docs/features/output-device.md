# Output device

## What it does

Chooses the sound card the mix is played on, and copes when it is missing or disappears.

## Behaviour

- At startup the application opens the card [chosen by hand](settings.md#at-the-start) the time before, or the console; if it is not there, the system's default device; otherwise the first one available.
- The window shows sample rate, channels, seconds played and dropouts.
- Choosing another device opens it straight away, with both decks paused.
- If the device disappears, the audio stops and the window says so. **Refresh** looks for devices again and opens the preferred one. looped also [does it by itself](settings.md#when-a-cable-comes-loose), and Refresh prefers the card chosen by hand.

## Not included

Choosing which outputs of the device are used, and two devices at the same time.

## Acceptance criteria

The tests are in `crates/looped/tests/e2e/output_device.rs`.

| ID | Criterion | End-to-end test |
|---|---|---|
| OUT-1 | The console is preferred to the default device | `picks_the_console_over_the_default_device` |
| OUT-2 | Without the console, the application warns and uses the default device; Refresh finds the console once connected | `without_the_console_it_warns_and_uses_the_default_device` |
| OUT-3 | The application opens even without any device | `opens_without_any_device` |
| OUT-4 | Unplugging the device is reported, and Refresh recovers | `unplugging_the_device_is_reported_and_refresh_recovers` |
| OUT-5 | Changing device moves the output and pauses the decks | `changing_device_moves_the_output_and_pauses_the_decks` |
| OUT-6 | A device that does not open shows the reason | `a_device_that_does_not_open_shows_the_reason` |
| OUT-7 | Dropouts are shown | `dropouts_are_shown` |
