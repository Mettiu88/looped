# Installer and updates

## What it does

looped is installed like any other program, without being an administrator. When there is a new version it says so, and installs it only if the user asks.

## Behaviour

### The installer

- One file, `LoopedDJ-win-Setup.exe`, in each release on GitHub. It installs for the current user only and opens looped. Nothing else is needed.
- It is not signed: Windows may warn that it does not know who made it. How it will be signed is in the [code signing policy](../../website/content/code-signing.mdx).
- Removing looped from the settings of Windows deletes the program. Library, cues, preferences and recordings stay: they are in other folders.
- The licence of looped, and those of the libraries and fonts it is made of, are installed beside the program.

### New versions

- At startup looped asks GitHub if there is a newer version. It is the only time it uses the Internet by itself, and nothing about the user or the library is sent. **Check at startup**, among the [preferences](preferences.md), turns it off.
- If there is one, a message at the top says so until the preferences are opened, and a green dot stays on their button. Nothing is downloaded.
- **Install and restart** downloads it, closes looped as if the user had closed the window, installs, and opens it again.
- The button is off while a deck or a sample plays, or a recording is being made or saved. If the music starts during the download, the new version waits, and the user presses again when ready. It is never installed by itself, not even at the next start.
- **Check now** looks again. Without a network, only who presses it is told: at startup nothing appears.
- A trial version, such as `0.2.0-beta.1`, is also told about the next trial versions. The others are not.
- A copy built from the source code does not update itself, and says so.

## Not included

Other systems than Windows, a version without installer, going back to an older version, updates without asking, the list of what changed inside looped: it is in the page of the release.

## Acceptance criteria

The tests are in `crates/looped/tests/e2e/updates.rs`.

| ID | Criterion | End-to-end test |
|---|---|---|
| UPD-1 | A newer version is announced by a message and a mark, and the preferences offer to install it, also in the smallest window | `a_new_version_is_announced` |
| UPD-2 | Nothing is downloaded or installed until the button is pressed. Then looped closes to install it | `nothing_is_installed_without_asking` |
| UPD-3 | It cannot be installed during music or a recording, and music that starts during the download is not stopped | `the_music_is_never_stopped_by_an_update` |
| UPD-4 | With the check off, remembered at the next start, there is no connection unless asked by hand | `without_the_check_there_is_no_connection` |
| UPD-5 | A failed check is silent at startup and explained after Check now. A failed download can be tried again | `a_failed_check_is_said_only_to_who_asked` |
| UPD-6 | A copy that was not installed never connects, and says so | `a_copy_that_was_not_installed_says_so` |
