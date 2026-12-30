//! The user's music: the Serato library and the folders they added.

mod columns;
mod details;
mod folder;
mod lists;
mod panel;
mod rating;
mod serato;
mod view;

pub use columns::{Column, Columns};
pub use details::{FileInfo, year};
pub use lists::{Change, List, Night, Played, Record, Saved};
pub use view::{Around, Dragged, Request};

use std::collections::{HashMap, HashSet};
use std::fs;
use std::ops::RangeInclusive;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, TryRecvError, channel};

use anyhow::{Context, Result};
use unicode_normalization::{UnicodeNormalization, char::is_combining_mark};

use crate::beats;
use crate::covers::{Covers, Size};
use crate::database::key;
use crate::key::Key;
use crate::loader::{Tags, file_name};
use crate::preferences::Preferences;
use crate::waveform::Wave;
use details::{AllDetails, Wanted};
use eframe::egui;
use lists::QUEUE;
use looped_engine::DeckId;

const FOLDERS_FILE: &str = "folders.txt";
/// Turns of the browse knob closer than this, in seconds, go faster and faster.
const FAST_BROWSING: f64 = 0.04;
const FASTEST_BROWSING: i32 = 16;
/// For how long the tempo must stay still before Matches follows it, in seconds.
const STILL: f64 = 1.0;

/// Where things are on this computer.
#[derive(Clone)]
pub struct Places {
    /// The folder with Serato's database. It is only read.
    pub serato: PathBuf,
    /// What looped saves.
    pub data: PathBuf,
}

impl Places {
    pub fn of_this_computer() -> Self {
        let home = std::env::var_os("LOCALAPPDATA").or_else(|| std::env::var_os("HOME"));
        let home = PathBuf::from(home.unwrap_or_default());
        Self {
            serato: home.join("Serato").join("Library"),
            data: home.join("looped"),
        }
    }
}

/// A track in a list.
pub struct Entry {
    pub path: PathBuf,
    /// Of the path, in the database.
    key: String,
    /// The file name, if there is no title.
    pub title: String,
    pub artist: String,
    pub album: String,
    pub genre: String,
    /// According to Serato.
    bpm: Option<f64>,
    written_key: Option<Key>,
    /// Whether the file is there.
    pub exists: bool,
    /// Everything that can be searched, simplified.
    search: String,
}

impl Entry {
    fn new(path: PathBuf, tags: Tags, exists: bool) -> Self {
        let name = file_name(&path);
        let text = |value: Option<String>| value.unwrap_or_default();
        let title = tags.title.unwrap_or_else(|| name.clone());
        let (artist, album, genre) = (text(tags.artist), text(tags.album), text(tags.genre));
        let search = simplified(
            &[&title, &artist, &album, &genre, &name]
                .map(|s| &**s)
                .join("\n"),
        );
        Self {
            key: key(&path),
            path,
            title,
            artist,
            album,
            genre,
            bpm: None,
            written_key: None,
            exists,
            search,
        }
    }
}

/// What looped knows of a track it has analysed.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Known {
    /// None if there is no regular beat.
    pub bpm: Option<f64>,
    /// None if it has not been looked for yet, and None inside it if there is no clear key.
    pub key: Option<Option<Key>>,
    /// Without a regular beat there may still be a tempo.
    pub rough_bpm: Option<f64>,
}

/// Without capitals and accents.
fn simplified(text: &str) -> String {
    let letters = text.nfd().filter(|letter| !is_combining_mark(*letter));
    letters.flat_map(char::to_lowercase).collect()
}

struct Source {
    name: String,
    tracks: Vec<Arc<Entry>>,
    /// When each one was played, in a night.
    times: Vec<String>,
    kind: Kind,
}

enum Kind {
    /// The queue or a playlist, by its number.
    List(i64),
    /// The library of Serato, or one of its crates.
    Serato,
    /// Added by the user.
    Folder(Folder),
    /// What was played in this night.
    Tonight,
    /// The same of a past one, by its number.
    Night(i64),
}

/// The track to go on from, as it is heard.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Playing {
    pub deck: DeckId,
    pub key: Option<Key>,
    pub bpm: Option<f64>,
}

struct Folder {
    path: PathBuf,
    news: Option<Receiver<folder::News>>,
}

#[derive(Clone, Copy, PartialEq)]
enum Focus {
    Sources,
    Tracks,
}

pub struct Library {
    places: Places,
    /// The queue, the playlists, those of Serato, the folders, and the nights from the last one.
    sources: Vec<Source>,
    /// Number of this night and when the last track was played, if any was.
    tonight: Option<(i64, i64)>,
    /// Number of the last night, this one included.
    last_night: i64,
    /// When the tracks of this night were played, by the key of their path.
    played: HashMap<String, String>,
    /// The places in the queue, from 1, in the same way.
    queued: HashMap<String, usize>,
    /// What is still to be saved.
    changes: Vec<Change>,
    /// Whether only the tracks that go well with what is playing are listed.
    matches: bool,
    /// What Matches compares with.
    matching: Option<Playing>,
    /// What is playing, and since when it is like this.
    playing: (Option<Playing>, f64),
    /// How far from it a BPM can be, in percent.
    close_tempo: u32,
    /// A night is over after as many hours without music.
    night_ends: u32,
    /// How many tracks Matches could not look at.
    unknown: usize,
    /// What is being written as the name of a playlist.
    name: String,
    /// What would happen to the track being dragged, if it were let go now.
    drop_hint: Option<String>,
    serato: Option<Receiver<Result<serato::Found>>>,
    details: AllDetails,
    /// There are files that nobody has looked into.
    wants_details: bool,
    pub columns: Columns,
    covers: Covers,
    /// By the keys of the paths.
    waves: HashMap<String, Wave>,
    /// Whether the panel of the track is there, in a window that has room for it.
    pub shows_panel: bool,
    /// The tracks analysed by looped, by the key of their path.
    analysed: HashMap<String, Known>,
    /// Why there is nothing from Serato, or why the folders cannot be saved.
    message: Option<String>,
    /// How the last analysis went, or why a track cannot be heard, until another source is chosen.
    pub notice: Option<String>,
    source: usize,
    /// The last source chosen, to find it again.
    wanted: PathBuf,
    search: String,
    /// The column that gives the order, and whether it is reversed.
    order: Option<(Column, bool)>,
    /// The same for the lists of looped, which open as they were made.
    own_order: Option<(Column, bool)>,
    /// The tracks to show, as indexes in the source.
    shown: Vec<usize>,
    selected: Option<PathBuf>,
    /// What the browse knob moves.
    focus: Focus,
    /// Whether the selection must be brought into view.
    reveal: bool,
    /// When the browse knob was last turned, and how many times in a row.
    browsed: (f64, i32),
}

impl Library {
    pub fn new(
        places: Places,
        analysed: HashMap<String, Known>,
        waves: HashMap<String, Wave>,
        mut saved: Saved,
    ) -> Self {
        let usual = Preferences::default();
        let mut library = Self {
            close_tempo: usual.close_tempo,
            night_ends: usual.night_ends,
            sources: Vec::new(),
            tonight: None,
            last_night: 0,
            played: HashMap::new(),
            queued: HashMap::new(),
            changes: Vec::new(),
            matches: false,
            matching: None,
            playing: (None, 0.0),
            unknown: 0,
            name: String::new(),
            drop_hint: None,
            serato: None,
            details: AllDetails::new(
                std::mem::take(&mut saved.files),
                std::mem::take(&mut saved.ratings),
            ),
            wants_details: true,
            columns: Columns::default(),
            covers: Covers::default(),
            waves,
            shows_panel: true,
            analysed,
            message: None,
            notice: None,
            source: 0,
            wanted: PathBuf::new(),
            search: String::new(),
            order: None,
            own_order: None,
            shown: Vec::new(),
            selected: None,
            focus: Focus::Tracks,
            reveal: false,
            browsed: (f64::NEG_INFINITY, 0),
            places,
        };
        library.restore(saved);
        library.refresh();
        library
    }

    /// Reads everything again, in the background.
    pub fn refresh(&mut self) {
        self.message = None;
        self.covers.forget();
        self.wants_details = true;
        let folders = fs::read_to_string(self.places.data.join(FOLDERS_FILE)).unwrap_or_default();
        let is_own = |source: &Source| source.is_own();
        self.sources.retain(is_own);
        self.look_for_own_files();
        for path in folders.lines() {
            self.insert_folder(path.into());
        }
        let (sender, serato) = channel();
        let places = self.places.clone();
        std::thread::spawn(move || {
            let _ = sender.send(serato::read(&places));
        });
        self.serato = Some(serato);
        self.find_wanted();
    }

    /// Goes back to the source that was open, after they have changed.
    fn find_wanted(&mut self) {
        let mut sources = self.sources.iter();
        let index = sources.position(|source| source.key() == self.wanted);
        // Otherwise the first with music that was not put there by looped.
        let first = || self.sources.iter().position(|source| !source.is_own());
        self.source = index.or_else(first).unwrap_or(0);
        self.list();
    }

    /// After the other ones. Returns its place.
    fn insert_folder(&mut self, path: PathBuf) -> usize {
        self.wants_details = true;
        let is_after = |source: &Source| matches!(source.kind, Kind::Tonight | Kind::Night(_));
        let index = self.sources.iter().position(is_after);
        let index = index.unwrap_or(self.sources.len());
        self.sources.insert(index, folder_source(path));
        index
    }

    /// The order of the source that is open.
    fn order_mut(&mut self) -> &mut Option<(Column, bool)> {
        let source = self.sources.get(self.source);
        if source.is_some_and(Source::is_own) {
            &mut self.own_order
        } else {
            &mut self.order
        }
    }

    /// What is open and in which order, to find it again.
    pub fn view(&self) -> (String, Option<(Column, bool)>) {
        (self.wanted.to_string_lossy().into_owned(), self.order)
    }

    /// Opens a source as soon as it has been read.
    pub fn set_view(&mut self, source: &str, order: Option<(Column, bool)>) {
        (self.wanted, self.order) = (source.into(), order);
        self.find_wanted();
    }

    pub fn is_reading(&self) -> bool {
        let reading = |source: &Source| source.folder().is_some_and(|f| f.news.is_some());
        self.serato.is_some() || self.sources.iter().any(reading)
    }

    /// Takes what has been read since the last call. `now` is in seconds since 1970.
    pub fn update(&mut self, now: i64) {
        if let Some(serato) = &self.serato {
            match serato.try_recv() {
                Ok(result) => {
                    self.serato = None;
                    self.take_serato(result);
                }
                Err(TryRecvError::Disconnected) => {
                    self.serato = None;
                    self.message = Some("Cannot read the Serato library.".into());
                }
                Err(TryRecvError::Empty) => {}
            }
        }
        let mut changed = false;
        for (index, source) in self.sources.iter_mut().enumerate() {
            changed |= source.update() && index == self.source;
        }
        if self.wants_details && !self.is_reading() {
            self.wants_details = false;
            self.details.read(self.files());
        }
        let (read, is_found) = self.details.update(now);
        if !read.is_empty() {
            self.changes.push(Change::Files(read));
        }
        // Only at the end, or the list would go on changing under the hand.
        if changed || is_found {
            self.list();
        }
    }

    /// Every file that is there, once.
    fn files(&self) -> Vec<Wanted> {
        let mut seen = HashSet::new();
        let entries = self.sources.iter().flat_map(|source| &source.tracks);
        let wanted = entries.filter(|entry| entry.exists && seen.insert(&entry.key));
        let wanted = wanted.map(|entry| Wanted {
            key: entry.key.clone(),
            path: entry.path.clone(),
        });
        wanted.collect()
    }

    /// A track was decoded from beginning to end.
    pub fn measured(&mut self, path: &Path, seconds: f64, now: i64) {
        if let Some(info) = self.details.measured(key(path), seconds, now) {
            self.changes.push(Change::Files(vec![info]));
        }
    }

    fn take_serato(&mut self, result: Result<serato::Found>) {
        match result {
            Ok(serato::Found { sources, written }) => {
                self.details.set_serato(written);
                let is_list = |source: &Source| matches!(source.kind, Kind::List(_));
                let index = self.sources.partition_point(is_list);
                self.sources.splice(index..index, sources);
            }
            Err(error) => {
                tracing::warn!("{error:#}");
                self.message = Some(format!("{error:#}."));
            }
        }
        self.find_wanted();
    }

    pub fn add_folder(&mut self, path: PathBuf) {
        let is_same = |source: &Source| source.folder().is_some_and(|f| f.path == path);
        if let Some(index) = self.sources.iter().position(is_same) {
            self.choose_source(index);
            return;
        }
        let index = self.insert_folder(path);
        self.save_folders();
        self.choose_source(index);
    }

    /// Forgets the chosen folder. Its files stay where they are.
    fn remove_folder(&mut self) {
        self.sources.remove(self.source);
        self.save_folders();
        self.choose_source(self.source.saturating_sub(1));
    }

    fn save_folders(&mut self) {
        let folders = self.sources.iter().filter_map(Source::folder);
        let lines = folders.map(|folder| format!("{}\n", folder.path.display()));
        let text: String = lines.collect();
        let saved = fs::create_dir_all(&self.places.data)
            .and_then(|()| fs::write(self.places.data.join(FOLDERS_FILE), text));
        if let Err(error) = saved {
            self.message = Some(format!("Cannot save the folders: {error}."));
        }
    }

    fn choose_source(&mut self, index: usize) {
        self.source = index;
        let source = self.sources.get(index);
        self.wanted = source.map_or(PathBuf::new(), Source::key);
        self.own_order = None;
        self.notice = None;
        self.selected = None;
        self.reveal = true;
        self.list();
    }

    pub fn follow_preferences(&mut self, preferences: &Preferences) {
        self.night_ends = preferences.night_ends;
        if self.close_tempo != preferences.close_tempo {
            self.close_tempo = preferences.close_tempo;
            self.list();
        }
    }

    /// Makes the list of the tracks to show.
    fn list(&mut self) {
        let order = *self.order_mut();
        let matching = self.reference().ok().filter(|_| self.matches);
        let close_tempo = f64::from(self.close_tempo) / 100.0;
        self.unknown = 0;
        let Some(source) = self.sources.get(self.source) else {
            self.shown.clear();
            return;
        };
        let search = simplified(&self.search);
        let words: Vec<_> = search.split_whitespace().collect();
        let is_found = |entry: &Entry| {
            let has =
                |word: &&str| entry.search.contains(word) || self.details.comment_has(entry, word);
            words.iter().all(has)
        };
        let indexes = 0..source.tracks.len();
        self.shown = indexes.filter(|i| is_found(&source.tracks[*i])).collect();
        if let Some((key, bpm_heard)) = matching {
            self.shown.retain(|index| {
                let entry = &source.tracks[*index];
                let known = track_key(&self.analysed, entry).zip(bpm(&self.analysed, entry));
                let Some((own_key, own_bpm)) = known else {
                    self.unknown += 1;
                    return false;
                };
                let (_, speed) = beats::closest(own_bpm, bpm_heard);
                own_key.agrees_with(key) && (speed - 1.0).abs() <= close_tempo
            });
        }
        if let Some((column, reversed)) = order {
            let value = |index: usize| {
                let entry = &source.tracks[index];
                value(column, entry, &self.analysed, &self.details)
            };
            sort(&mut self.shown, reversed, value);
        }
    }

    /// What Matches compares with, or why it cannot.
    fn reference(&self) -> Result<(Key, f64), String> {
        let Some(playing) = self.matching else {
            return Err("Matches needs a deck that is playing".into());
        };
        let deck = playing.deck;
        let bpm = playing.bpm;
        let bpm = bpm.ok_or_else(|| format!("Matches needs the BPM of deck {deck:?}"))?;
        let key = playing.key;
        let key = key.ok_or_else(|| format!("Matches needs the key of deck {deck:?}"))?;
        Ok((key, bpm))
    }

    /// Matches follows another deck at once, but a new tempo only when it stays still: the list
    /// would change at every step of the fader. `time` is in seconds.
    pub fn follow(&mut self, playing: Option<Playing>, time: f64) {
        let deck = |playing: Option<Playing>| playing.map(|playing| playing.deck);
        if self.playing.0 != playing {
            self.playing = (playing, time);
        }
        let is_another = deck(self.matching) != deck(playing);
        if self.matching != playing && (is_another || time - self.playing.1 >= STILL) {
            self.matching = playing;
            if self.matches {
                self.list();
                self.reveal |= self.selected_row().is_some();
            }
        }
    }

    /// A track was analysed or corrected.
    pub fn set_bpm(&mut self, path: &Path, bpm: Option<f64>, rough_bpm: Option<f64>) {
        let known = self.analysed.entry(key(path)).or_default();
        (known.bpm, known.rough_bpm) = (bpm, rough_bpm);
    }

    /// The same.
    pub fn set_key(&mut self, path: &Path, found: Option<Key>) {
        self.analysed.entry(key(path)).or_default().key = Some(found);
    }

    /// Takes the covers that were read. Returns whether some are still to come.
    pub fn update_covers(&mut self, context: &egui::Context) -> bool {
        self.covers.update(context);
        self.covers.is_reading()
    }

    /// None until it is read, and for the files without one.
    pub fn cover(&mut self, path: &Path) -> Option<egui::TextureId> {
        self.covers.get(&key(path), path, Size::Small)
    }

    /// Returns whether it is not the one that was already there.
    pub fn set_wave(&mut self, path: &Path, wave: &Wave) -> bool {
        let known = self.waves.entry(key(path)).or_default();
        let is_new = known != wave;
        if is_new {
            known.clone_from(wave);
        }
        is_new
    }

    /// The tracks of the chosen source that looped has not analysed yet, or whose key or wave
    /// were not made at the time.
    pub fn to_analyse(&self) -> Vec<PathBuf> {
        let tracks = self.sources.get(self.source).map(|source| &source.tracks);
        let tracks = tracks.into_iter().flatten();
        let is_known = |entry: &Entry| {
            let known = self.analysed.get(&entry.key);
            known.is_some_and(|known| known.key.is_some()) && self.waves.contains_key(&entry.key)
        };
        let missing = |entry: &&Arc<Entry>| entry.exists && !is_known(entry);
        tracks.filter(missing).map(|e| e.path.clone()).collect()
    }

    /// First in one direction, then in the other, and then as it was.
    fn sort_by(&mut self, column: Column) {
        let order = self.order_mut();
        *order = match *order {
            Some((sorted, false)) if sorted == column => Some((column, true)),
            Some((sorted, true)) if sorted == column => None,
            _ => Some((column, false)),
        };
        self.reveal = true;
        self.list();
    }

    fn shown_track(&self, row: usize) -> &Arc<Entry> {
        &self.sources[self.source].tracks[self.shown[row]]
    }

    fn selected_row(&self) -> Option<usize> {
        let path = self.selected.as_ref()?;
        (0..self.shown.len()).find(|row| self.shown_track(*row).path == *path)
    }

    /// The selected track, if it is in the list.
    pub fn selected(&self) -> Option<&Arc<Entry>> {
        self.selected_row().map(|row| self.shown_track(row))
    }

    /// Also if the search leaves it out of the list. None as soon as another source is open.
    pub fn selected_path(&self) -> Option<&Path> {
        self.selected.as_deref()
    }

    /// The browse knob was turned, at a time in seconds.
    pub fn browse(&mut self, steps: i32, time: f64) {
        let (last, in_a_row) = self.browsed;
        let in_a_row = if time - last < FAST_BROWSING {
            in_a_row + 1
        } else {
            0
        };
        self.browsed = (time, in_a_row);
        match self.focus {
            Focus::Sources if !self.sources.is_empty() => {
                let index = moved(self.source, steps, 0..=self.sources.len() - 1);
                if index != self.source {
                    self.choose_source(index);
                }
            }
            Focus::Tracks if !self.shown.is_empty() => {
                self.step(steps * (1 + in_a_row / 2).min(FASTEST_BROWSING));
            }
            _ => {}
        }
    }

    /// Goes down by some tracks, or up if negative.
    pub fn step(&mut self, steps: i32) {
        self.focus = Focus::Tracks;
        if self.shown.is_empty() {
            return;
        }
        let row = self
            .selected_row()
            .map_or(0, |row| moved(row, steps, 0..=self.shown.len() - 1));
        self.selected = Some(self.shown_track(row).path.clone());
        self.reveal = true;
    }

    /// The browse knob was pressed: goes from the sources to the tracks and back.
    pub fn change_focus(&mut self) {
        self.focus = match self.focus {
            Focus::Sources => Focus::Tracks,
            Focus::Tracks => Focus::Sources,
        };
        if self.focus == Focus::Tracks && self.selected_row().is_none() && !self.shown.is_empty() {
            self.selected = Some(self.shown_track(0).path.clone());
        }
        self.reveal = true;
    }
}

impl Source {
    /// Tells apart sources with the same name.
    fn key(&self) -> PathBuf {
        match &self.kind {
            Kind::Serato => (&self.name).into(),
            Kind::Folder(folder) => folder.path.clone(),
            Kind::List(id) => format!(":playlist {id}").into(),
            Kind::Tonight => ":history".into(),
            Kind::Night(id) => format!(":night {id}").into(),
        }
    }

    fn folder(&self) -> Option<&Folder> {
        match &self.kind {
            Kind::Folder(folder) => Some(folder),
            _ => None,
        }
    }

    /// Made by looped, and kept in its database.
    fn is_own(&self) -> bool {
        !matches!(self.kind, Kind::Serato | Kind::Folder(_))
    }

    fn is_playlist(&self) -> bool {
        matches!(self.kind, Kind::List(id) if id != QUEUE)
    }

    /// Returns whether the list has to be made again.
    fn update(&mut self) -> bool {
        let Kind::Folder(folder) = &mut self.kind else {
            return false;
        };
        let Some(news) = &folder.news else {
            return false;
        };
        let mut changed = false;
        loop {
            match news.try_recv() {
                Ok(folder::News::Files(files)) => {
                    self.tracks.extend(files);
                    changed = true;
                }
                Ok(folder::News::Tags(index, entry)) => self.tracks[index] = entry,
                Err(TryRecvError::Empty) => return changed,
                Err(TryRecvError::Disconnected) => {
                    folder.news = None;
                    // Now that titles are known, search and order may change.
                    return true;
                }
            }
        }
    }
}

fn folder_source(path: PathBuf) -> Source {
    Source {
        name: format!("Folder {}", file_name(&path)),
        tracks: Vec::new(),
        times: Vec::new(),
        kind: Kind::Folder(Folder {
            news: Some(folder::read(path.clone())),
            path,
        }),
    }
}

/// That of looped, otherwise that of Serato, otherwise a rough one.
fn bpm(analysed: &HashMap<String, Known>, entry: &Entry) -> Option<f64> {
    let rough = || analysed.get(&entry.key)?.rough_bpm;
    exact_bpm(analysed, entry).or_else(rough)
}

fn exact_bpm(analysed: &HashMap<String, Known>, entry: &Entry) -> Option<f64> {
    let known = analysed.get(&entry.key);
    known.and_then(|known| known.bpm).or(entry.bpm)
}

/// As it is written in the list: a rough one has a wave before it.
fn written_bpm(analysed: &HashMap<String, Known>, entry: &Entry) -> String {
    match (exact_bpm(analysed, entry), bpm(analysed, entry)) {
        (Some(bpm), _) => format!("{bpm:.1}"),
        (None, Some(bpm)) => format!("~{bpm:.0}"),
        (None, None) => String::new(),
    }
}

/// The same, but if looped has found that there is no clear key, there is none.
fn track_key(analysed: &HashMap<String, Known>, entry: &Entry) -> Option<Key> {
    let known = analysed.get(&entry.key);
    known
        .and_then(|known| known.key)
        .unwrap_or(entry.written_key)
}

fn moved(index: usize, steps: i32, range: RangeInclusive<usize>) -> usize {
    let index = index.saturating_add_signed(steps as isize);
    index.clamp(*range.start(), *range.end())
}

/// What a column is sorted by.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Value {
    Number(i64),
    Text(String),
}

/// None if a track has nothing in a column.
fn value(
    column: Column,
    entry: &Entry,
    analysed: &HashMap<String, Known>,
    details: &AllDetails,
) -> Option<Value> {
    let text = |text: &str| (!text.is_empty()).then(|| Value::Text(simplified(text)));
    let hundredths = |value: f64| Value::Number((value * 100.0).round() as i64);
    let details = details.of(entry);
    match column {
        Column::Cover | Column::Wave => None,
        Column::Title => text(&entry.title),
        Column::Artist => text(&entry.artist),
        Column::Album => text(&entry.album),
        Column::Genre => text(&entry.genre),
        Column::Comment => text(details.comment),
        Column::Bpm => bpm(analysed, entry).map(hundredths),
        Column::Key => track_key(analysed, entry).map(|key| {
            let (number, is_major) = key.order();
            Value::Number(i64::from(number) * 2 + i64::from(is_major))
        }),
        Column::Length => details.seconds.map(hundredths),
        Column::Year => details.year.map(|year| Value::Number(year.into())),
        Column::Added => details.added.map(Value::Number),
        Column::Rating => details.rating.map(|stars| Value::Number(stars.into())),
        Column::Plays => Some(details.all_plays())
            .filter(|plays| *plays > 0)
            .map(|plays| Value::Number(plays.into())),
        Column::LastPlayed => details.last_played.map(Value::Number),
    }
}

/// Tracks without a value stay at the end, in both directions.
fn sort(shown: &mut [usize], reversed: bool, value: impl Fn(usize) -> Option<Value>) {
    shown.sort_by_cached_key(|index| {
        let value = value(*index);
        (value.is_none(), value)
    });
    if reversed {
        let end = shown.partition_point(|index| value(*index).is_some());
        shown[..end].reverse();
    }
}

/// The start of a path: a drive on Windows.
fn root(path: &Path) -> Result<&Path> {
    let root = path.ancestors().last().filter(|root| root.has_root());
    root.context("a path has no drive")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(title: &str, artist: &str, bpm: Option<f64>) -> Arc<Entry> {
        let tags = Tags {
            title: Some(title.into()),
            artist: (!artist.is_empty()).then(|| artist.into()),
            ..Default::default()
        };
        Arc::new(Entry {
            bpm,
            ..Entry::new(format!("{title}.mp3").into(), tags, true)
        })
    }

    #[test]
    fn capitals_and_accents_are_removed() {
        assert_eq!(simplified("Perché NO? Beyoncé"), "perche no? beyonce");
        // Written with a separate accent, as macOS does.
        assert_eq!(simplified("e\u{301}"), "e");
    }

    #[test]
    fn tracks_without_a_value_stay_at_the_end() {
        let tracks = [
            entry("one", "Zoe", Some(120.0)),
            entry("two", "", None),
            entry("three", "élan", Some(99.5)),
            entry("four", "Bob", Some(100.0)),
        ];
        let sorted = |column, reversed| {
            let mut shown = vec![0, 1, 2, 3];
            let (analysed, details) = (HashMap::new(), AllDetails::default());
            let value = |index: usize| value(column, &tracks[index], &analysed, &details);
            sort(&mut shown, reversed, value);
            shown
        };
        assert_eq!(sorted(Column::Artist, false), [3, 2, 0, 1]);
        assert_eq!(sorted(Column::Artist, true), [0, 2, 3, 1]);
        assert_eq!(sorted(Column::Bpm, false), [2, 3, 0, 1]);
        assert_eq!(sorted(Column::Bpm, true), [0, 3, 2, 1]);
    }

    #[test]
    fn moving_stops_at_the_ends() {
        assert_eq!(moved(3, -5, 0..=9), 0);
        assert_eq!(moved(3, 50, 0..=9), 9);
        assert_eq!(moved(3, 2, 0..=9), 5);
    }
}
