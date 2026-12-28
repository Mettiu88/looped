//! Reads the library of Serato DJ, from a copy: the original is never opened, only copied.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

use anyhow::{Context, Result};
use rusqlite::Connection;

use super::{Entry, Kind, Places, Source, root};
use crate::key::Key;
use crate::loader::Tags;

const DATABASE: &str = "master.sqlite";
/// The source with every track.
pub const WHOLE: &str = "Serato library";
/// Changes that Serato has not yet moved into the database.
const RECENT_CHANGES: &str = "master.sqlite-wal";

const TRACKS: &str = "
    SELECT asset.id, portable_id, name, artist, album, genre, bpm, database_uri, asset.key
    FROM asset LEFT JOIN connection ON connection.location_id = asset.location_id
    WHERE asset.type = 'audio' ORDER BY asset.id";
const CRATES: &str = "
    SELECT container.id, parent_id, container.name
    FROM container JOIN space ON space.id = container.space_id
    WHERE container.type = 1 AND space.name = 'Serato Library' ORDER BY list_order";
const CRATE_TRACKS: &str = "
    SELECT container_id, asset_id
    FROM container_asset
    JOIN location_container ON location_container.id = container_asset.location_container_id
    ORDER BY container_asset.list_order";

/// Held by whoever is using the copy. "Refresh library" may come while it is being read.
static COPY: Mutex<()> = Mutex::new(());

/// The whole library, then its crates. Nothing for who does not use Serato.
pub fn read(places: &Places) -> Result<Vec<Source>> {
    let _alone = COPY.lock().unwrap_or_else(PoisonError::into_inner);
    let original = places.serato.join(DATABASE);
    if !original
        .try_exists()
        .context("Cannot read the Serato library")?
    {
        return Ok(Vec::new());
    }
    let copy = copy(places).context("Cannot copy the Serato library")?;
    let sources = read_copy(&copy, &original).context("Cannot read the Serato library");
    // It is made again every time.
    let _ = fs::remove_dir_all(copy.parent().unwrap_or(&copy));
    sources
}

fn copy(places: &Places) -> Result<PathBuf> {
    let folder = places.data.join("serato-copy");
    if folder.exists() {
        fs::remove_dir_all(&folder)?;
    }
    fs::create_dir_all(&folder)?;
    let changes = places.serato.join(RECENT_CHANGES);
    if changes.exists() {
        fs::copy(changes, folder.join(RECENT_CHANGES))?;
    }
    fs::copy(places.serato.join(DATABASE), folder.join(DATABASE))?;
    Ok(folder.join(DATABASE))
}

fn read_copy(copy: &Path, original: &Path) -> Result<Vec<Source>> {
    let database = Connection::open(copy)?;
    let mut tracks = HashMap::new();
    let mut all = Vec::new();
    let mut statement = database.prepare(TRACKS)?;
    let mut rows = statement.query([])?;
    while let Some(row) = rows.next()? {
        // Paths do not say the drive: it is that of the database they come from.
        let relative: String = row.get(1)?;
        let database: Option<String> = row.get(7)?;
        let drive = root(database.as_deref().map_or(original, Path::new)).or(root(original))?;
        let path = drive.join(relative);
        let text = |column| -> rusqlite::Result<Option<String>> {
            let value: Option<String> = row.get(column)?;
            Ok(value.filter(|value| !value.trim().is_empty()))
        };
        let tags = Tags {
            title: text(2)?,
            artist: text(3)?,
            album: text(4)?,
            genre: text(5)?,
        };
        let bpm: Option<f64> = row.get(6)?;
        // What Serato says about missing files cannot be trusted.
        let exists = path.is_file();
        let entry = Arc::new(Entry {
            bpm: bpm.filter(|bpm| *bpm > 0.0),
            // Other programs write there whatever they like.
            written_key: text(8)?.as_deref().and_then(Key::read),
            ..Entry::new(path, tags, exists)
        });
        tracks.insert(row.get::<_, i64>(0)?, entry.clone());
        all.push(entry);
    }

    let mut contents: HashMap<i64, Vec<Arc<Entry>>> = HashMap::new();
    let mut statement = database.prepare(CRATE_TRACKS)?;
    let mut rows = statement.query([])?;
    while let Some(row) = rows.next()? {
        if let Some(entry) = tracks.get(&row.get(1)?) {
            contents.entry(row.get(0)?).or_default().push(entry.clone());
        }
    }

    let mut sources = vec![Source {
        name: WHOLE.into(),
        tracks: all,
        times: Vec::new(),
        kind: Kind::Serato,
    }];
    let mut statement = database.prepare(CRATES)?;
    let crates = statement.query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))?;
    let crates: Vec<(i64, Option<i64>, String)> = crates.collect::<rusqlite::Result<_>>()?;
    for (id, parent, name) in &crates {
        // A crate inside another says so in its name.
        let outer = crates.iter().find(|(id, ..)| Some(*id) == *parent);
        sources.push(Source {
            name: match outer {
                Some((_, _, outer)) => format!("{outer} / {name}"),
                None => name.clone(),
            },
            tracks: contents.remove(id).unwrap_or_default(),
            times: Vec::new(),
            kind: Kind::Serato,
        });
    }
    Ok(sources)
}
