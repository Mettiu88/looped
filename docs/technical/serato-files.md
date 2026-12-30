# Files of Serato

What looped reads of Serato DJ on Windows, and how it is made. There is no public description: this was worked out by looking at the files, and may change with a new version of Serato. looped **only reads**: the database from a copy, the music files without writing.

## Library

- The database is `%LOCALAPPDATA%\Serato\Library\master.sqlite`. Older versions have `_Serato_` folders, with `database V2` and crates, in the Music folder and in the root of the other drives: looped does not read them.
- `asset` has a row for each track, with `portable_id` as the path without the drive. The drive is that of the `database_uri` of its location, in `connection`.
- `asset` has also `year`, which is a text and can be anything, `comments`, `time_added` in seconds since 1970, `length_ms` and `length_sec`, often empty, and `dj_play_count`, how many times it was played. If a version of Serato lacks one of these, looped reads the rest.
- Crates are in `container`, with type 1, and reach their tracks through `location_container` and `container_asset`, which also has the order.
- The mark of a missing file cannot be trusted: files that are there can have it.

## Cues, loops and beat grid

They are inside the MP3s, in the `GEOB` fields of the ID3 tag: `Serato Markers2` for cues and loops, `Serato BeatGrid` for the grid.

`Serato Markers2` is text in Base64, broken into lines and without the final padding. Decoded, it has two bytes of version and then entries: a name up to a zero, a length in four bytes, the data. Numbers have the highest byte first.

- `CUE`: place at byte 1, milliseconds at 2-5, red, green and blue at 7-9, name from 12 up to a zero.
- `LOOP`: place at byte 1, start and end in milliseconds at 2-5 and 6-9, colour at 15-17, name from 20.

`Serato BeatGrid` holds the position of the first beat in seconds and the BPM, as 32-bit numbers.

**The times of both do not leave out the silence added by the encoder.** Decoders like ours cut it when the `Xing` or `Info` header of the MP3 tells how long it is. In those files the times of Serato are about 50 ms later than ours: 1,152 frames of the header plus, usually, 1,105 of the encoder, at 44.1 kHz. In the other files they agree.
