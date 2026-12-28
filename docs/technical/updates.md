# Installer and updates

What the user sees is in [the feature sheet](../features/updates.md), how a release is made in [releasing](releasing.md).

Both are made with [Velopack](https://velopack.io), a library in the program (`updates.rs`) and a tool, `vpk`, that packages it. They must have the same version: the release workflow reads it from `Cargo.lock`.

## Folders

| Folder in `%LOCALAPPDATA%` | What is in it | Who owns it |
|---|---|---|
| `LoopedDJ` | The program | The installer, which **deletes all of it** when looped is removed |
| `looped` | Database, settings, log | The user |

The two names must stay different, or removing the program would delete the library. A test compares the package name in `updates.rs`, the one in the release workflow and the folder of the data.

## Startup

`answer_the_installer()` is the first instruction of `main`: the installer sometimes runs the program only to tell it something, and it must end at once. Velopack would also install by itself, at startup, what was downloaded before. That is turned off: an update that was put off must not start in front of the audience.

## The check

- `Updates` is the trait: check, download, install. `GithubUpdates` reads the releases of the repository, whose address is in `Cargo.toml`. End-to-end tests use a fake.
- `Updater` follows one operation at a time on its own thread with low priority, and the window reads its `State` at every frame. The audio thread is not involved.
- Velopack compares the checksum of what it downloads with the one in the release.
- To install, a helper program waits for looped to close, replaces it and opens it again. looped closes through the window, so everything is saved as always.
- A copy that is not in the folder of the installer has no `UpdateManager`, so it never connects.

## The program

In a release build there is no terminal: messages and crashes are written to `looped.log`, beside the database. The log of the previous time is kept as `looped.old.log`. The icon is `icon/looped.svg`, exported to `looped.ico` for Windows and `looped.png` for the window.
