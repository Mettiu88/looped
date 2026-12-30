# Contributing

Thank you for looking here. These rules apply to everyone, people and AI agents alike.

## Before you start

- **A bug:** open an issue with what you did, what you expected and what happened. The file `%LOCALAPPDATA%\looped\looped.log` helps. It contains names of files and devices of yours: read it before attaching it.
- **A feature:** open an issue first, so that we agree on what it does before you write it.
- **Another console:** open an issue with its model. [Messages of the Mixtrack Platinum FX](docs/technical/mixtrack-platinum-fx.md) shows what we need to know, and in `crates/looped/src/console/` each console has a file of its own. If you have a Mixtrack Pro FX, [this list](docs/technical/mixtrack-pro-fx.md#to-be-checked) is waiting for you.
- **A small correction:** go straight to the pull request.

## Setup

You need [rustup](https://rustup.rs) and, on Windows, Visual Studio with the C++ tools. Then, once per clone:

```sh
git config core.hooksPath .githooks
```

The hooks run the checks below at each commit that touches code.

## A change, from beginning to end

1. **Write what it does.** A new feature has a sheet in `docs/features/`, from [the template](docs/features/_template.md), with numbered acceptance criteria. A change to a feature updates its sheet.
2. **Build the simplest version** that works from end to end. No abstractions for the future.
3. **Test it.** The logic has unit tests. Every criterion has at least one [end-to-end test](docs/technical/testing.md) that names it, for example `/// MIX-2`. A bug fix starts from a test that failed before the fix.
4. **Document it.** The documents in `docs/technical/` match the code, in the same commit. What users will notice goes in [CHANGELOG.md](CHANGELOG.md), under "Unreleased", and in the [guide](website/content/guide) if they do something differently.

If a commit changes `crates/` and no document needs to change, add a line `No-docs: <reason>` to its message.

Never delete, ignore or weaken a test to make the checks pass. If something needs ears or a console and you could not try it, say so in the pull request.

## Checks

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

After changing the engine or the audio output, also run the [endurance test](docs/technical/testing.md#device-test). It mixes for 5 minutes on your sound card, in silence.

## Website

The home page and the guide for users are in [`website`](website), made with Nextra. You need Node.js:

```sh
cd website
npm install
npm run dev
```

The pictures of the window are in `docs/images`, and "What's new" is the changelog: `from-repo.mjs` copies them, so change the originals. The names of the buttons in the guide are the ones in the window.

## Code

- **The audio thread never waits.** No allocation or deallocation, locks, file access or logging. [Why](docs/technical/architecture.md#the-audio-thread).
- `looped-engine` knows nothing about files, devices, windows or MIDI, and contains no `unsafe`.
- Anything that touches hardware or the network sits behind a trait, so end-to-end tests can replace it.
- The user's music files and other programs' libraries are read, never modified.
- Every new dependency needs a licence compatible with GPL-3.0-or-later.
- No code, icons, sounds or texts of other programs, unless their licence allows it and they are credited.
- Everything in the repository is in English: code, interface, documents and commit messages.

## AI tools

You may use them, and looped does. You answer for what you send: read it, understand it and try it, as if you had written every line.

## Licence

By contributing you agree that your work is published under the licence of looped, [GPL-3.0-or-later](LICENSE).
