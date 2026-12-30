//! What looped remembers of each track, in a database of its own. See
//! `docs/technical/library.md`.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, ensure};
use looped_engine::SAMPLES;
use rusqlite::{Connection, OptionalExtension, Params, Row, params};

use crate::beats::{Found, Grid, Tempo, TrackBeats};
use crate::desktop::Moment;
use crate::key::{Key, TrackKey};
use crate::library::{Change, FileInfo, Known, List, Night, Played, Record, Saved};
use crate::points::{Kind, Point, Points, SLOTS};
use crate::sampler::{Mode, Sample};
use crate::settings::Settings;
use crate::waveform::Wave;

const FILE: &str = "looped.sqlite";
/// To be increased with every change of the tables.
const VERSION: i64 = 10;
/// Since version 1.
const TRACKS: &str = "
    CREATE TABLE track (
        path TEXT PRIMARY KEY,
        analysed INTEGER NOT NULL DEFAULT 0,
        found_bpm REAL,
        found_first_beat REAL,
        bpm REAL,
        first_beat REAL
    );";
/// Since version 2. `kind` is 0 for hot cues and 1 for loops.
const POINTS: &str = "
    ALTER TABLE track ADD COLUMN has_points INTEGER NOT NULL DEFAULT 0;
    CREATE TABLE point (
        path TEXT NOT NULL,
        kind INTEGER NOT NULL,
        slot INTEGER NOT NULL,
        start REAL NOT NULL,
        end REAL,
        name TEXT NOT NULL,
        colour INTEGER NOT NULL,
        PRIMARY KEY (path, kind, slot)
    );";
/// Since version 3. The slots of the sampler: `mode` is the place in `Mode::ALL`.
const SAMPLE_SLOTS: &str = "
    CREATE TABLE sample (
        slot INTEGER PRIMARY KEY,
        path TEXT NOT NULL,
        name TEXT NOT NULL,
        volume REAL NOT NULL,
        mode INTEGER NOT NULL
    );";

/// Since version 4. A single row: the text of `Settings`.
const SETTINGS: &str = "
    CREATE TABLE settings (
        id INTEGER PRIMARY KEY CHECK (id = 1),
        value TEXT NOT NULL
    );";

/// Since version 5. Keys are written as codes, like 8A. `has_key` is 0 for the tracks analysed
/// before, which must be looked at again.
const KEYS: &str = "
    ALTER TABLE track ADD COLUMN has_key INTEGER NOT NULL DEFAULT 0;
    ALTER TABLE track ADD COLUMN found_key TEXT;
    ALTER TABLE track ADD COLUMN key TEXT;";

/// Since version 6. The queue is the playlist 0. Tracks keep their titles, to be shown even if they
/// are nowhere else; `path` is as it is written, and `track` the same as in the table above.
const LISTS: &str = "
    CREATE TABLE playlist (id INTEGER PRIMARY KEY, name TEXT NOT NULL);
    CREATE TABLE playlist_track (
        playlist INTEGER NOT NULL,
        place INTEGER NOT NULL,
        path TEXT NOT NULL, title TEXT NOT NULL, artist TEXT NOT NULL, album TEXT NOT NULL,
        genre TEXT NOT NULL, bpm REAL, key TEXT,
        PRIMARY KEY (playlist, place)
    );
    CREATE TABLE night (id INTEGER PRIMARY KEY, ended INTEGER NOT NULL DEFAULT 0);
    CREATE TABLE played (
        id INTEGER PRIMARY KEY,
        night INTEGER NOT NULL,
        track TEXT NOT NULL,
        seconds INTEGER NOT NULL,
        time TEXT NOT NULL,
        path TEXT NOT NULL, title TEXT NOT NULL, artist TEXT NOT NULL, album TEXT NOT NULL,
        genre TEXT NOT NULL, bpm REAL, key TEXT
    );";

/// Since version 7. The tracks in which no regular beat was found are to be looked at again.
const ROUGH_BPM: &str = "
    ALTER TABLE track ADD COLUMN rough_bpm REAL;
    UPDATE track SET has_key = 0 WHERE found_bpm IS NULL;";

/// Since version 8. What the files say, so as not to open them all at every start. `size` and
/// `modified` tell whether a file has changed, and are missing if it was not read yet.
const FILES: &str = "
    CREATE TABLE file (
        path TEXT PRIMARY KEY,
        seen INTEGER NOT NULL,
        size INTEGER,
        modified INTEGER,
        seconds REAL,
        year INTEGER,
        comment TEXT NOT NULL
    );";

/// Since version 9. The columns of the wave shown in the library, three bytes each.
const WAVES: &str = "ALTER TABLE track ADD COLUMN wave BLOB;";

/// Since version 10. From 1 to 5, or missing.
const RATINGS: &str = "ALTER TABLE track ADD COLUMN rating INTEGER;";

pub struct Database {
    connection: Connection,
}

/// The name of a file in the database: the same however its path is written.
pub fn key(path: &Path) -> String {
    let path: PathBuf = path.components().collect();
    let path = path.to_string_lossy();
    // Windows does not tell capitals apart.
    if cfg!(windows) {
        path.to_lowercase()
    } else {
        path.into_owned()
    }
}

impl Database {
    pub fn open(folder: &Path) -> Result<Self> {
        fs::create_dir_all(folder)?;
        Self::prepare(Connection::open(folder.join(FILE))?)
    }

    /// Forgets everything at the end.
    pub fn in_memory() -> Result<Self> {
        Self::prepare(Connection::open_in_memory()?)
    }

    fn prepare(mut connection: Connection) -> Result<Self> {
        // Saving takes less than a millisecond, and a crash can only lose the last changes.
        connection.pragma_update(None, "journal_mode", "wal")?;
        connection.pragma_update(None, "synchronous", "normal")?;
        let version: i64 = connection.pragma_query_value(None, "user_version", |row| row.get(0))?;
        ensure!(
            version <= VERSION,
            "it was made by a newer version of looped"
        );
        if version < VERSION {
            let changes = connection.transaction()?;
            let all = [
                TRACKS,
                POINTS,
                SAMPLE_SLOTS,
                SETTINGS,
                KEYS,
                LISTS,
                ROUGH_BPM,
                FILES,
                WAVES,
                RATINGS,
            ];
            for (since, tables) in (1..).zip(all) {
                if version < since {
                    changes.execute_batch(tables)?;
                }
            }
            changes.pragma_update(None, "user_version", VERSION)?;
            changes.commit()?;
        }
        Ok(Self { connection })
    }

    /// None if the track has not been analysed yet.
    pub fn beats(&self, path: &Path) -> Result<Option<TrackBeats>> {
        let query = "SELECT found_bpm, found_first_beat, bpm, first_beat, rough_bpm FROM track
            WHERE path = ? AND analysed = 1";
        let beats = self
            .connection
            .query_row(query, [key(path)], |row| {
                Ok(TrackBeats {
                    found: grid(row, 0)?,
                    corrected: grid(row, 2)?,
                    rough_bpm: row.get(4)?,
                })
            })
            .optional();
        beats.context("Cannot read the data of the track")
    }

    /// None if the key of the track has not been looked for yet.
    pub fn key(&self, path: &Path) -> Result<Option<TrackKey>> {
        let query = "SELECT found_key, key FROM track WHERE path = ? AND has_key = 1";
        let found = self
            .connection
            .query_row(query, [key(path)], |row| {
                Ok(TrackKey {
                    found: read_key(row, 0)?,
                    corrected: read_key(row, 1)?,
                })
            })
            .optional();
        found.context("Cannot read the key of the track")
    }

    /// BPM and key of every analysed track, by the key of its path.
    pub fn all_known(&self) -> Result<HashMap<String, Known>> {
        let query = "SELECT path, coalesce(bpm, found_bpm), has_key, coalesce(key, found_key),
                rough_bpm
            FROM track WHERE analysed = 1";
        let mut statement = self.connection.prepare(query)?;
        let rows = statement.query_map([], |row| {
            let known = Known {
                bpm: row.get(1)?,
                key: match row.get(2)? {
                    true => Some(read_key(row, 3)?),
                    false => None,
                },
                rough_bpm: row.get(4)?,
            };
            Ok((row.get(0)?, known))
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// The waves of the tracks that were analysed or loaded, by the key of their path.
    pub fn waves(&self) -> Result<HashMap<String, Wave>> {
        let query = "SELECT path, wave FROM track WHERE wave IS NOT NULL";
        let mut statement = self.connection.prepare(query)?;
        let rows = statement.query_map([], |row| {
            let columns = row.get_ref(1)?.as_blob()?.as_chunks().0.to_vec();
            Ok((row.get(0)?, columns))
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn save_wave(&self, path: &Path, wave: &Wave) -> Result<()> {
        let query = "INSERT INTO track (path, wave) VALUES (?1, ?2)
            ON CONFLICT (path) DO UPDATE SET wave = ?2";
        self.save(query, params![key(path), wave.as_flattened()])
    }

    /// Saves the result of the analysis. Corrections stay.
    pub fn save_found(&self, path: &Path, found: &Found) -> Result<()> {
        let query = "INSERT INTO track
                (path, analysed, found_bpm, found_first_beat, has_key, found_key, rough_bpm)
            VALUES (?1, 1, ?2, ?3, 1, ?4, ?5) ON CONFLICT (path) DO UPDATE
            SET analysed = 1, found_bpm = ?2, found_first_beat = ?3, has_key = 1, found_key = ?4,
                rough_bpm = ?5";
        let Tempo { grid, rough_bpm } = found.tempo;
        let (bpm, first_beat) = (grid.map(|g| g.bpm), grid.map(|g| g.first_beat));
        let found_key = found.key.map(Key::code);
        let values = params![key(path), bpm, first_beat, found_key, rough_bpm];
        self.save(query, values)
    }

    pub fn save_corrected(&self, path: &Path, corrected: Option<Grid>) -> Result<()> {
        let query = "INSERT INTO track (path, bpm, first_beat) VALUES (?1, ?2, ?3)
            ON CONFLICT (path) DO UPDATE SET bpm = ?2, first_beat = ?3";
        let (bpm, first_beat) = (corrected.map(|g| g.bpm), corrected.map(|g| g.first_beat));
        self.save(query, params![key(path), bpm, first_beat])
    }

    pub fn save_corrected_key(&self, path: &Path, corrected: Option<Key>) -> Result<()> {
        let query = "INSERT INTO track (path, key) VALUES (?1, ?2)
            ON CONFLICT (path) DO UPDATE SET key = ?2";
        self.save(query, params![key(path), corrected.map(Key::code)])
    }

    /// None if the track has never been on a deck.
    pub fn points(&self, path: &Path) -> Result<Option<Points>> {
        self.read_points(&key(path))
            .context("Cannot read the cues of the track")
    }

    fn read_points(&self, key: &str) -> Result<Option<Points>> {
        let query = "SELECT 1 FROM track WHERE path = ? AND has_points = 1";
        if !self.connection.prepare(query)?.exists([key])? {
            return Ok(None);
        }
        let mut points = Points::default();
        let query = "SELECT kind, slot, start, end, name, colour FROM point WHERE path = ?";
        let mut statement = self.connection.prepare(query)?;
        let mut rows = statement.query([key])?;
        while let Some(row) = rows.next()? {
            let (kind, slot): (u8, u8) = (row.get(0)?, row.get(1)?);
            let (kind, slot) = (usize::from(kind), usize::from(slot));
            let [_, colour @ ..] = row.get::<_, u32>(5)?.to_be_bytes();
            let point = Point {
                start: row.get(2)?,
                end: row.get(3)?,
                name: row.get(4)?,
                colour,
            };
            if let Some(kind) = Kind::ALL.get(kind)
                && slot < SLOTS
            {
                *points.slot(*kind, slot) = Some(point);
            }
        }
        Ok(Some(points))
    }

    /// Replaces all the points of a track.
    pub fn save_points(&mut self, path: &Path, points: &Points) -> Result<()> {
        self.write_points(&key(path), points)
            .context("Cannot save the cues of the track")
    }

    fn write_points(&mut self, key: &str, points: &Points) -> Result<()> {
        let changes = self.connection.transaction()?;
        let query = "INSERT INTO track (path, has_points) VALUES (?, 1)
            ON CONFLICT (path) DO UPDATE SET has_points = 1";
        changes.execute(query, [key])?;
        changes.execute("DELETE FROM point WHERE path = ?", [key])?;
        for kind in Kind::ALL {
            for (slot, point) in points.all(kind) {
                let [red, green, blue] = point.colour;
                let colour = u32::from_be_bytes([0, red, green, blue]);
                changes.execute(
                    "INSERT INTO point VALUES (?, ?, ?, ?, ?, ?, ?)",
                    params![
                        key,
                        kind as i64,
                        slot as i64,
                        point.start,
                        point.end,
                        point.name,
                        colour
                    ],
                )?;
            }
        }
        changes.commit()?;
        Ok(())
    }

    pub fn samples(&self) -> Result<[Option<Sample>; SAMPLES]> {
        let mut samples = [const { None }; SAMPLES];
        let query = "SELECT slot, path, name, volume, mode FROM sample";
        let mut statement = self.connection.prepare(query)?;
        let mut rows = statement.query([])?;
        while let Some(row) = rows.next()? {
            let (slot, mode): (u8, u8) = (row.get(0)?, row.get(4)?);
            if let Some(place) = samples.get_mut(usize::from(slot)) {
                *place = Some(Sample {
                    path: row.get::<_, String>(1)?.into(),
                    name: row.get(2)?,
                    volume: row.get(3)?,
                    mode: Mode::ALL
                        .get(usize::from(mode))
                        .copied()
                        .unwrap_or_default(),
                });
            }
        }
        Ok(samples)
    }

    /// Saves a slot of the sampler, or that it is empty.
    pub fn save_sample(&self, slot: usize, sample: Option<&Sample>) -> Result<()> {
        let slot = slot as i64;
        let saved = match sample {
            Some(sample) => self.connection.execute(
                "INSERT OR REPLACE INTO sample VALUES (?, ?, ?, ?, ?)",
                params![
                    slot,
                    // As it is written: here it is used to open the file.
                    sample.path.to_string_lossy(),
                    sample.name,
                    sample.volume,
                    sample.mode as i64
                ],
            ),
            None => {
                let query = "DELETE FROM sample WHERE slot = ?";
                self.connection.execute(query, [slot])
            }
        };
        saved.context("Cannot save the sampler")?;
        Ok(())
    }

    fn files(&self) -> Result<HashMap<String, FileInfo>> {
        let query = "SELECT path, seen, size, modified, seconds, year, comment FROM file";
        let mut statement = self.connection.prepare(query)?;
        let rows = statement.query_map([], |row| {
            let (size, modified): (Option<i64>, Option<i64>) = (row.get(2)?, row.get(3)?);
            let info = FileInfo {
                seen: row.get(1)?,
                stamp: size.zip(modified),
                seconds: row.get(4)?,
                year: row.get(5)?,
                comment: row.get(6)?,
            };
            Ok((row.get(0)?, info))
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// By the key of the path.
    fn ratings(&self) -> Result<HashMap<String, u8>> {
        let query = "SELECT path, rating FROM track WHERE rating BETWEEN 1 AND 5";
        let mut statement = self.connection.prepare(query)?;
        let rows = statement.query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Queue, playlists, nights, ratings, and what was read in the files.
    pub fn lists(&self) -> Result<Saved> {
        let mut saved = Saved {
            files: self.files()?,
            ratings: self.ratings()?,
            ..Default::default()
        };
        let mut statement = self
            .connection
            .prepare("SELECT id, name FROM playlist ORDER BY id")?;
        let lists = statement.query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?;
        let query = "SELECT path, title, artist, album, genre, bpm, key FROM playlist_track
            WHERE playlist = ? ORDER BY place";
        let mut statement = self.connection.prepare(query)?;
        for list in lists {
            let (id, name) = list?;
            let tracks = statement.query_map([id], |row| record(row, 0))?;
            let tracks = tracks.collect::<rusqlite::Result<_>>()?;
            saved.lists.push(List { id, name, tracks });
        }
        let query = "SELECT night, ended, seconds, time,
                path, title, artist, album, genre, bpm, key
            FROM played JOIN night ON night.id = night ORDER BY night, played.id";
        let mut statement = self.connection.prepare(query)?;
        let mut rows = statement.query([])?;
        while let Some(row) = rows.next()? {
            let id = row.get(0)?;
            if saved.nights.last().is_none_or(|night| night.id != id) {
                saved.nights.push(Night {
                    id,
                    ended: row.get(1)?,
                    tracks: Vec::new(),
                });
            }
            if let Some(night) = saved.nights.last_mut() {
                night.tracks.push(Played {
                    at: Moment {
                        seconds: row.get(2)?,
                        text: row.get(3)?,
                    },
                    track: record(row, 4)?,
                });
            }
        }
        Ok(saved)
    }

    pub fn save_change(&mut self, change: &Change) -> Result<()> {
        self.write_change(change)
            .context("Cannot save the lists of tracks")
    }

    fn write_change(&mut self, change: &Change) -> Result<()> {
        let changes = self.connection.transaction()?;
        let delete_list = |id: i64| {
            changes.execute("DELETE FROM playlist WHERE id = ?", [id])?;
            changes.execute("DELETE FROM playlist_track WHERE playlist = ?", [id])
        };
        match change {
            Change::List(list) => {
                delete_list(list.id)?;
                let query = "INSERT INTO playlist VALUES (?, ?)";
                changes.execute(query, params![list.id, list.name])?;
                let query = "INSERT INTO playlist_track VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)";
                let mut statement = changes.prepare(query)?;
                for (place, track) in list.tracks.iter().enumerate() {
                    statement.execute(params![
                        list.id,
                        place as i64,
                        track.path.to_string_lossy(),
                        track.title,
                        track.artist,
                        track.album,
                        track.genre,
                        track.bpm,
                        track.key.map(Key::code)
                    ])?;
                }
            }
            Change::DeleteList(id) => {
                delete_list(*id)?;
            }
            Change::Played(night, Played { track, at }) => {
                changes.execute("INSERT OR IGNORE INTO night (id) VALUES (?)", [night])?;
                changes.execute(
                    "INSERT INTO played VALUES (NULL, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
                    params![
                        night,
                        key(&track.path),
                        at.seconds,
                        at.text,
                        track.path.to_string_lossy(),
                        track.title,
                        track.artist,
                        track.album,
                        track.genre,
                        track.bpm,
                        track.key.map(Key::code)
                    ],
                )?;
            }
            Change::NotPlayed(night, track) => {
                let query = "DELETE FROM played WHERE night = ? AND track = ?";
                changes.execute(query, params![night, track])?;
                // Without tracks it was not a night, and its number is free.
                let query = "DELETE FROM night
                    WHERE id = ?1 AND NOT EXISTS (SELECT 1 FROM played WHERE night = ?1)";
                changes.execute(query, [night])?;
            }
            Change::EndNight(id) => {
                changes.execute("UPDATE night SET ended = 1 WHERE id = ?", [id])?;
            }
            Change::Rating(track, stars) => {
                let query = "INSERT INTO track (path, rating) VALUES (?1, ?2)
                    ON CONFLICT (path) DO UPDATE SET rating = ?2";
                changes.execute(query, params![track, stars])?;
            }
            Change::Files(files) => {
                let query = "INSERT OR REPLACE INTO file VALUES (?, ?, ?, ?, ?, ?, ?)";
                let mut statement = changes.prepare(query)?;
                for (path, info) in files {
                    statement.execute(params![
                        path,
                        info.seen,
                        info.stamp.map(|(size, _)| size),
                        info.stamp.map(|(_, modified)| modified),
                        info.seconds,
                        info.year,
                        info.comment
                    ])?;
                }
            }
        }
        changes.commit()?;
        Ok(())
    }

    /// None the first time.
    pub fn settings(&self) -> Result<Option<Settings>> {
        let query = "SELECT value FROM settings";
        let read = self.connection.query_row(query, [], |row| row.get(0));
        let text: Option<String> = read.optional()?;
        text.map(|text| Settings::read(&text)).transpose()
    }

    pub fn save_settings(&self, settings: &Settings) -> Result<()> {
        let query = "INSERT OR REPLACE INTO settings VALUES (1, ?)";
        let saved = self.connection.execute(query, [settings.write()?]);
        saved.context("Cannot save the settings")?;
        Ok(())
    }

    fn save(&self, query: &str, values: impl Params) -> Result<()> {
        let saved = self.connection.execute(query, values);
        saved.context("Cannot save the data of the track")?;
        Ok(())
    }
}

/// A track of a list, from the column of its path.
fn record(row: &Row, path: usize) -> rusqlite::Result<Record> {
    Ok(Record {
        path: row.get::<_, String>(path)?.into(),
        title: row.get(path + 1)?,
        artist: row.get(path + 2)?,
        album: row.get(path + 3)?,
        genre: row.get(path + 4)?,
        bpm: row.get(path + 5)?,
        key: read_key(row, path + 6)?,
    })
}

fn read_key(row: &Row, column: usize) -> rusqlite::Result<Option<Key>> {
    let code: Option<String> = row.get(column)?;
    Ok(code.as_deref().and_then(Key::read))
}

fn grid(row: &Row, column: usize) -> rusqlite::Result<Option<Grid>> {
    let (bpm, first_beat): (Option<f64>, Option<f64>) = (row.get(column)?, row.get(column + 1)?);
    let grid = bpm.zip(first_beat);
    Ok(grid.map(|(bpm, first_beat)| Grid { bpm, first_beat }))
}

#[cfg(test)]
mod tests {
    use super::*;

    const GRID: Grid = Grid {
        bpm: 128.0,
        first_beat: 0.25,
    };

    #[test]
    fn analysis_and_corrections_do_not_overwrite_each_other() {
        let database = Database::in_memory().unwrap();
        let path = Path::new("D:/music/song.mp3");
        assert_eq!(database.beats(path).unwrap(), None);
        assert_eq!(database.key(path).unwrap(), None);
        database.save_found(path, &Found::default()).unwrap();
        assert_eq!(database.beats(path).unwrap(), Some(TrackBeats::default()));
        let mut rough = Found::default();
        rough.tempo.rough_bpm = Some(127.0);
        database.save_found(path, &rough).unwrap();
        let beats = database.beats(path).unwrap().unwrap();
        assert_eq!((beats.grid(), beats.rough_bpm), (None, Some(127.0)));
        let known = &database.all_known().unwrap()[&key(path)];
        assert_eq!((known.bpm, known.rough_bpm), (None, Some(127.0)));
        let corrected = Grid { bpm: 64.0, ..GRID };
        database.save_corrected(path, Some(corrected)).unwrap();
        let a_minor = Key::read("Am");
        let found = Found {
            tempo: Tempo {
                grid: Some(GRID),
                rough_bpm: None,
            },
            key: a_minor,
            seconds: 0.0,
        };
        let other = Key::read("4B");
        database.save_corrected_key(path, other).unwrap();
        database.save_found(path, &found).unwrap();
        let expected = TrackKey {
            found: a_minor,
            corrected: other,
        };
        assert_eq!(database.key(path).unwrap(), Some(expected));
        let beats = database.beats(path).unwrap().unwrap();
        assert_eq!((beats.found, beats.rough_bpm), (Some(GRID), None));
        assert_eq!(beats.corrected, Some(corrected));
        let known = &database.all_known().unwrap()[&key(path)];
        assert_eq!((known.bpm, known.key), (Some(64.0), Some(other)));
        database.save_corrected_key(path, None).unwrap();
        assert_eq!(database.key(path).unwrap().unwrap().key(), a_minor);
        database.save_corrected(path, None).unwrap();
        assert_eq!(database.beats(path).unwrap().unwrap().grid(), Some(GRID));
    }

    #[test]
    fn points_are_replaced_all_together() {
        let mut database = Database::in_memory().unwrap();
        let path = Path::new("song.mp3");
        assert_eq!(database.points(path).unwrap(), None);
        let point = |start, end| Point {
            start,
            end,
            name: "Voice".into(),
            colour: [1, 2, 255],
        };
        let mut points = Points::default();
        *points.slot(Kind::HotCue, 7) = Some(point(1.25, None));
        *points.slot(Kind::Loop, 0) = Some(point(2.0, Some(3.5)));
        database.save_points(path, &points).unwrap();
        assert_eq!(database.points(path).unwrap(), Some(points.clone()));
        // It does not count as analysed.
        assert_eq!(database.beats(path).unwrap(), None);
        *points.slot(Kind::HotCue, 7) = None;
        database.save_points(path, &points).unwrap();
        assert_eq!(database.points(path).unwrap(), Some(points));
        assert_eq!(database.points(Path::new("other.mp3")).unwrap(), None);
    }

    #[test]
    fn a_database_of_version_1_keeps_its_data() {
        let connection = Connection::open_in_memory().unwrap();
        connection.execute_batch(TRACKS).unwrap();
        connection.pragma_update(None, "user_version", 1).unwrap();
        let insert = "INSERT INTO track VALUES ('song.mp3', 1, 128.0, 0.25, NULL, NULL)";
        connection.execute(insert, []).unwrap();
        let mut database = Database::prepare(connection).unwrap();
        let path = Path::new("song.mp3");
        assert_eq!(database.beats(path).unwrap().unwrap().found, Some(GRID));
        // Its key was never looked for.
        assert_eq!(database.key(path).unwrap(), None);
        assert_eq!(database.all_known().unwrap()[&key(path)].key, None);
        assert_eq!(database.points(path).unwrap(), None);
        database.save_points(path, &Points::default()).unwrap();
        assert_eq!(database.points(path).unwrap(), Some(Points::default()));
        assert_eq!(database.beats(path).unwrap().unwrap().found, Some(GRID));
    }

    #[test]
    fn the_slots_of_the_sampler_are_saved_one_by_one() {
        let database = Database::in_memory().unwrap();
        assert!(database.samples().unwrap().iter().all(Option::is_none));
        let mut sample = Sample {
            path: "D:/Sounds/Horn.wav".into(),
            name: "Horn".into(),
            volume: 0.25,
            mode: Mode::Loop,
        };
        database.save_sample(7, Some(&sample)).unwrap();
        database.save_sample(0, Some(&sample)).unwrap();
        sample.mode = Mode::Held;
        database.save_sample(7, Some(&sample)).unwrap();
        database.save_sample(0, None).unwrap();
        let samples = database.samples().unwrap();
        assert_eq!(samples[7], Some(sample));
        assert_eq!(samples.iter().flatten().count(), 1);
    }

    #[test]
    fn lists_and_nights_are_read_as_they_were_written() {
        let mut database = Database::in_memory().unwrap();
        let track = |name: &str| Record {
            path: format!("D:/Music/{name}.mp3").into(),
            title: name.into(),
            artist: "Zoe".into(),
            album: String::new(),
            genre: "House".into(),
            bpm: Some(124.5),
            key: Key::read("8A"),
        };
        let list = |id, tracks: &[&str]| List {
            id,
            name: format!("List {id}"),
            tracks: tracks.iter().map(|name| track(name)).collect(),
        };
        let played = |name, seconds| Played {
            track: track(name),
            at: Moment {
                seconds,
                text: format!("at {seconds}"),
            },
        };
        for change in [
            Change::List(list(0, &["a", "b"])),
            Change::List(list(1, &["b"])),
            Change::List(list(2, &["a"])),
            Change::List(list(0, &["b", "a", "c"])),
            Change::DeleteList(1),
            Change::Played(1, played("a", 10)),
            Change::Played(1, played("b", 20)),
            Change::EndNight(1),
            Change::Played(2, played("c", 30)),
            Change::Played(2, played("a", 40)),
            Change::NotPlayed(2, key(&track("c").path)),
        ] {
            database.save_change(&change).unwrap();
        }
        let saved = database.lists().unwrap();
        assert_eq!(saved.lists, [list(0, &["b", "a", "c"]), list(2, &["a"])]);
        let night = |id, ended, tracks| Night { id, ended, tracks };
        let expected = [
            night(1, true, vec![played("a", 10), played("b", 20)]),
            night(2, false, vec![played("a", 40)]),
        ];
        assert_eq!(saved.nights, expected);
    }

    #[test]
    fn tracks_without_a_beat_of_version_6_are_looked_at_again() {
        let connection = Connection::open_in_memory().unwrap();
        for tables in [TRACKS, POINTS, SAMPLE_SLOTS, SETTINGS, KEYS, LISTS] {
            connection.execute_batch(tables).unwrap();
        }
        let rows = "INSERT INTO track (path, analysed, found_bpm, found_first_beat, bpm,
                first_beat, has_key, key)
            VALUES ('steady', 1, 128, 0.25, NULL, NULL, 1, NULL),
                ('by hand', 1, NULL, NULL, 64, 0.25, 1, '4B')";
        connection.execute(rows, []).unwrap();
        connection.pragma_update(None, "user_version", 6).unwrap();
        let database = Database::prepare(connection).unwrap();
        let known = database.all_known().unwrap();
        assert!(known["steady"].key.is_some() && known["by hand"].key.is_none());
        // What was corrected is still there.
        assert_eq!(known["by hand"].bpm, Some(64.0));
        let path = Path::new("by hand");
        database.save_found(path, &Found::default()).unwrap();
        let key = database.key(path).unwrap().unwrap();
        assert_eq!(key.corrected, Key::read("4B"));
    }

    #[test]
    fn the_data_of_version_7_stay_and_files_are_added() {
        let connection = Connection::open_in_memory().unwrap();
        for tables in [
            TRACKS,
            POINTS,
            SAMPLE_SLOTS,
            SETTINGS,
            KEYS,
            LISTS,
            ROUGH_BPM,
        ] {
            connection.execute_batch(tables).unwrap();
        }
        let rows = "INSERT INTO track (path, analysed, found_bpm, found_first_beat, has_key, key)
                VALUES ('song', 1, 128, 0.25, 1, '4B');
            INSERT INTO playlist VALUES (1, 'Party');
            INSERT INTO playlist_track VALUES (1, 0, 'song', 'Song', '', '', '', NULL, NULL);
            INSERT INTO night VALUES (1, 1);
            INSERT INTO played VALUES
                (1, 1, 'song', 50, 'then', 'song', 'Song', '', '', '', NULL, NULL);";
        connection.execute_batch(rows).unwrap();
        connection.pragma_update(None, "user_version", 7).unwrap();
        let mut database = Database::prepare(connection).unwrap();
        let known = &database.all_known().unwrap()["song"];
        assert_eq!((known.bpm, known.key), (Some(128.0), Some(Key::read("4B"))));
        let saved = database.lists().unwrap();
        assert_eq!(saved.lists[0].tracks[0].title, "Song");
        assert_eq!(saved.nights[0].tracks[0].track.title, "Song");
        assert!(saved.files.is_empty());

        let read = FileInfo {
            seen: 100,
            stamp: Some((5_000_000_000, 7)),
            seconds: Some(61.5),
            year: Some(1_999),
            comment: "loud".into(),
        };
        let unread = FileInfo {
            seen: 101,
            ..Default::default()
        };
        let files = vec![("song".into(), read), ("other".into(), unread)];
        for _ in 0..2 {
            let change = Change::Files(files.clone());
            database.save_change(&change).unwrap();
        }
        assert_eq!(database.lists().unwrap().files, files.into_iter().collect());

        assert!(database.waves().unwrap().is_empty());
        let wave = vec![[1, 2, 3], [255, 0, 4]];
        database.save_wave(Path::new("song"), &wave).unwrap();
        let waves = database.waves().unwrap();
        assert_eq!(waves, [("song".into(), wave)].into());

        assert!(database.lists().unwrap().ratings.is_empty());
        for (track, stars) in [
            ("song", Some(2)),
            ("song", Some(5)),
            ("other", Some(1)),
            ("new", Some(3)),
            ("other", None),
        ] {
            let change = Change::Rating(track.into(), stars);
            database.save_change(&change).unwrap();
        }
        let ratings = database.lists().unwrap().ratings;
        assert_eq!(ratings, [("song".into(), 5), ("new".into(), 3)].into());
        assert_eq!(database.all_known().unwrap()["song"].bpm, Some(128.0));
        // A track that was only rated is still to be analysed.
        assert!(!database.all_known().unwrap().contains_key("new"));
    }

    #[test]
    fn a_newer_database_is_refused() {
        let connection = Connection::open_in_memory().unwrap();
        connection.pragma_update(None, "user_version", 99).unwrap();
        assert!(Database::prepare(connection).is_err());
    }

    #[cfg(windows)]
    #[test]
    fn a_file_has_one_key_however_it_is_written() {
        let expected = key(Path::new("D:\\DJ\\Song.mp3"));
        assert_eq!(key(Path::new("d:/dj/./song.mp3")), expected);
    }
}
