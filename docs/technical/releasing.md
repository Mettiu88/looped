# Releasing

1. Choose the version. `0.2.0-beta.1` is a trial: GitHub marks it as a pre-release, and only who has a trial version is told.
2. Write it in `Cargo.toml` (`workspace.package`), run `cargo check` to update `Cargo.lock`, and give its changes a title in `CHANGELOG.md`: `## 0.2.0 - 2027-01-31`.
3. Do the manual checks below.
4. Commit, then tag and push: `git tag v0.2.0`, `git push origin v0.2.0`.
5. The [release workflow](../../.github/workflows/release.yml) runs the checks, builds the installer and prepares a **draft** release with the text of the changelog.
6. Download the installer from the draft and try it: install, open, remove, and check that the library is still there.
7. Publish the draft. From that moment looped offers it to its users.

A published release is never changed: a mistake is corrected with a new version.

The files of a release must all stay there: `releases.win.json` tells looped what is available, and the `.nupkg` is what it downloads.

## Manual checks

What tests cannot verify: sound, feel, a real console. Use a sound card with four outputs, headphones and a console.

| Check | What to expect |
|---|---|
| Endurance test, see [testing](testing.md) | No dropouts, no drift |
| Mix ten tracks from the console, with headphones | No clicks or gaps, the headphones play only what is cued |
| Prelisten a few tracks during a mix, jumping on their waves | They are only in the headphones, without clicks, and the mix is not disturbed |
| Scratch on a deck, with the sharp crossfader too | The sound follows the hand without delay |
| Scratch with the mouse, on the jog wheel and on the waveform, in a window as wide as the screen and in a narrow one | It sounds smooth, and follows the hand |
| On a laptop, open looped for the first time and use it with the trackpad | The window fits in the screen, and every control can be taken easily |
| Cut with Z and X while scratching with the mouse, with the sharp crossfader | The cuts are clean and in time with the fingers |
| Key lock on, tempo at ±8% | The key stays, voices and drums are clean |
| Move every knob, pad and fader | Each does what is written on it, and the lights agree |
| Unplug the console during a track, plug it in again | The window says so, and it works again by itself |
| Record a mix of at least ten minutes and listen to it | It is what was heard, without gaps |
| Use looped for a session like your usual ones, with nothing else | Memory and response stay the same |
| From the version before, update from the preferences | looped opens again, with library and preferences as they were |
