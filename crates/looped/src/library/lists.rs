//! The lists that belong to looped: the queue, the playlists and what was played. See
//! `docs/technical/library.md`.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use super::{Entry, FileInfo, Kind, Library, Source};
use crate::database::key;
use crate::desktop::Moment;
use crate::key::Key;
use crate::loader::Tags;
use std::collections::HashMap;

/// The number of the queue, among the playlists.
pub const QUEUE: i64 = 0;

/// What is saved of a track in a list, to show it also when it is not in any other source.
#[derive(Clone, Debug, PartialEq)]
pub struct Record {
    pub path: PathBuf,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub genre: String,
    /// According to Serato.
    pub bpm: Option<f64>,
    pub key: Option<Key>,
}

impl From<&Entry> for Record {
    fn from(entry: &Entry) -> Self {
        Self {
            path: entry.path.clone(),
            title: entry.title.clone(),
            artist: entry.artist.clone(),
            album: entry.album.clone(),
            genre: entry.genre.clone(),
            bpm: entry.bpm,
            key: entry.written_key,
        }
    }
}

impl From<Record> for Arc<Entry> {
    fn from(record: Record) -> Self {
        let exists = record.path.is_file();
        let tags = Tags {
            title: Some(record.title),
            artist: Some(record.artist),
            album: Some(record.album),
            genre: Some(record.genre),
        };
        Self::new(Entry {
            bpm: record.bpm,
            written_key: record.key,
            ..Entry::new(record.path, tags, exists)
        })
    }
}

/// The queue or a playlist.
#[derive(Clone, Debug, PartialEq)]
pub struct List {
    pub id: i64,
    pub name: String,
    pub tracks: Vec<Record>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Played {
    pub track: Record,
    pub at: Moment,
}

/// What was played from the first track to a long silence.
#[derive(Clone, Debug, PartialEq)]
pub struct Night {
    pub id: i64,
    /// By the user, without waiting for the silence.
    pub ended: bool,
    /// Never empty.
    pub tracks: Vec<Played>,
}

/// Everything that was saved.
#[derive(Default)]
pub struct Saved {
    pub lists: Vec<List>,
    /// From the oldest.
    pub nights: Vec<Night>,
    /// By the keys of their paths.
    pub files: HashMap<String, FileInfo>,
    /// From 1 to 5, in the same way.
    pub ratings: HashMap<String, u8>,
}

/// Something to be saved.
#[derive(Debug)]
pub enum Change {
    List(List),
    DeleteList(i64),
    Played(i64, Played),
    /// The same track, by the key of its path.
    NotPlayed(i64, String),
    EndNight(i64),
    /// Of a track, by the key of its path. None if it was taken away.
    Rating(String, Option<u8>),
    /// What was read in some files, by the keys of their paths.
    Files(Vec<(String, FileInfo)>),
}

impl Source {
    fn own(name: String, kind: Kind, tracks: Vec<Arc<Entry>>) -> Self {
        Self {
            name,
            tracks,
            times: Vec::new(),
            kind,
        }
    }

    fn night(id: i64, tracks: Vec<Arc<Entry>>, times: Vec<String>) -> Self {
        let name = format!("Night {}", times.first().map_or("", String::as_str));
        Self {
            times,
            ..Self::own(name, Kind::Night(id), tracks)
        }
    }

    fn place(&self, key: &str) -> Option<usize> {
        self.tracks.iter().position(|entry| entry.key == *key)
    }
}

impl Library {
    /// The sources of looped, at the start.
    pub(super) fn restore(&mut self, saved: Saved) {
        let entries = |tracks: Vec<Record>| tracks.into_iter().map(Into::into).collect();
        let queue = Source::own("Up next".into(), Kind::List(QUEUE), Vec::new());
        self.sources = vec![queue];
        for list in saved.lists {
            if list.id == QUEUE {
                self.sources[0].tracks = entries(list.tracks);
            } else {
                let kind = Kind::List(list.id);
                self.sources
                    .push(Source::own(list.name, kind, entries(list.tracks)));
            }
        }
        self.sources
            .push(Source::own("History".into(), Kind::Tonight, Vec::new()));
        let mut nights = saved.nights;
        for played in nights.iter().flat_map(|night| &night.tracks) {
            let key = key(&played.track.path);
            self.details.was_played(key, played.at.seconds);
        }
        self.last_night = nights.last().map_or(0, |night| night.id);
        let tonight = nights.pop_if(|night| !night.ended);
        for night in nights.into_iter().rev() {
            let times = night.tracks.iter().map(|played| played.at.text.clone());
            let times = times.collect();
            let tracks = night.tracks.into_iter().map(|played| played.track);
            let source = Source::night(night.id, entries(tracks.collect()), times);
            self.sources.push(source);
        }
        if let Some(night) = tonight {
            self.tonight = night
                .tracks
                .last()
                .map(|played| (night.id, played.at.seconds));
            let index = self.index(&Kind::Tonight);
            for played in night.tracks {
                self.sources[index].times.push(played.at.text);
                self.sources[index].tracks.push(played.track.into());
            }
        }
        self.count_marks();
    }

    /// Files may have come back, or gone.
    pub(super) fn look_for_own_files(&mut self) {
        for source in &mut self.sources {
            for entry in &mut source.tracks {
                *entry = Record::from(&**entry).into();
            }
        }
    }

    /// Queue and history are always there.
    fn index(&self, kind: &Kind) -> usize {
        let mut sources = self.sources.iter();
        let is_it = |source: &Source| match (&source.kind, kind) {
            (Kind::List(id), Kind::List(other)) => id == other,
            (Kind::Tonight, Kind::Tonight) => true,
            _ => false,
        };
        sources.position(is_it).unwrap_or(0)
    }

    /// Which tracks are marked, and with what.
    fn count_marks(&mut self) {
        let queue = &self.sources[self.index(&Kind::List(QUEUE))].tracks;
        let places = queue.iter().enumerate();
        self.queued = places
            .map(|(i, entry)| (entry.key.clone(), i + 1))
            .collect();
        let tonight = &self.sources[self.index(&Kind::Tonight)];
        let keys = tonight.tracks.iter().map(|entry| entry.key.clone());
        self.played = keys.zip(tonight.times.iter().cloned()).collect();
    }

    /// What has to be saved since the last call.
    pub fn take_changes(&mut self) -> Vec<Change> {
        std::mem::take(&mut self.changes)
    }

    /// The queue or a playlist is not as it was.
    fn list_changed(&mut self, index: usize) {
        let source = &self.sources[index];
        if let Kind::List(id) = source.kind {
            self.changes.push(Change::List(List {
                id,
                name: source.name.clone(),
                tracks: source
                    .tracks
                    .iter()
                    .map(|entry| (&**entry).into())
                    .collect(),
            }));
        }
        self.count_marks();
        self.list();
    }

    /// Puts tracks at the end of the queue or of a playlist, each of them once.
    pub(super) fn add_to(&mut self, id: i64, tracks: impl IntoIterator<Item = Arc<Entry>>) {
        let index = self.index(&Kind::List(id));
        for entry in tracks {
            if self.sources[index].place(&entry.key).is_none() {
                self.sources[index].tracks.push(entry);
            }
        }
        self.list_changed(index);
    }

    /// If the track was selected, the one after it takes its place.
    pub(super) fn remove_from(&mut self, id: i64, key: &str) {
        let index = self.index(&Kind::List(id));
        let Some(place) = self.sources[index].place(key) else {
            return;
        };
        if self.source == index
            && let Some(row) = self.selected_row()
            && self.shown_track(row).key == *key
        {
            let next = (row + 1 < self.shown.len()).then_some(row + 1);
            let next = next.or(row.checked_sub(1));
            self.selected = next.map(|row| self.shown_track(row).path.clone());
        }
        self.sources[index].tracks.remove(place);
        self.list_changed(index);
    }

    /// Puts a track in the queue, or takes it out.
    pub(super) fn queue_or_not(&mut self, entry: &Arc<Entry>) {
        if self.queued.contains_key(&entry.key) {
            self.remove_from(QUEUE, &entry.key);
        } else {
            self.add_to(QUEUE, [entry.clone()]);
        }
    }

    /// The same, for the selected one.
    pub fn queue_selected(&mut self) {
        if let Some(entry) = self.selected().cloned() {
            self.queue_or_not(&entry);
            self.reveal = true;
        }
    }

    pub(super) fn empty_queue(&mut self) {
        let index = self.index(&Kind::List(QUEUE));
        self.sources[index].tracks.clear();
        self.list_changed(index);
    }

    /// Makes a playlist and opens it.
    pub(super) fn new_playlist(&mut self, name: &str, tracks: Vec<Arc<Entry>>) {
        let ids = self.sources.iter().filter_map(|source| match source.kind {
            Kind::List(id) => Some(id),
            _ => None,
        });
        let id = ids.max().unwrap_or(QUEUE) + 1;
        let is_list = |source: &Source| matches!(source.kind, Kind::List(_));
        let index = self.sources.partition_point(is_list);
        let source = Source::own(named(name), Kind::List(id), Vec::new());
        self.sources.insert(index, source);
        self.add_to(id, tracks);
        self.choose_source(index);
    }

    /// The chosen playlist.
    pub(super) fn rename(&mut self, name: &str) {
        self.sources[self.source].name = named(name);
        self.list_changed(self.source);
    }

    /// The chosen playlist. The files stay where they are.
    pub(super) fn delete_playlist(&mut self) {
        if let Kind::List(id) = self.sources[self.source].kind {
            self.changes.push(Change::DeleteList(id));
            self.sources.remove(self.source);
            self.choose_source(self.source - 1);
        }
    }

    /// Moves a track of the chosen list before the one that is now at a place, or to the end.
    pub(super) fn move_to(&mut self, path: &Path, place: usize) {
        let source = &mut self.sources[self.source];
        let Some(from) = source.place(&key(path)) else {
            return;
        };
        let entry = source.tracks.remove(from);
        let place = if from < place { place - 1 } else { place };
        source.tracks.insert(place, entry);
        self.list_changed(self.source);
    }

    /// What is known of a file, if it is in any source.
    pub fn find(&self, path: &Path) -> Option<Record> {
        let key = key(path);
        let mut all = self.sources.iter().flat_map(|source| &source.tracks);
        let entry = all.find(|entry| entry.key == key)?;
        Some((&**entry).into())
    }

    /// The audience has heard a track. It is in the history once for each night.
    pub fn was_played(&mut self, track: Record, at: Moment) {
        let key = key(&track.path);
        self.remove_from(QUEUE, &key);
        self.check_night(at.seconds);
        let id = self.tonight.map_or(self.last_night + 1, |(id, _)| id);
        self.tonight = Some((id, at.seconds));
        self.last_night = id;
        if self.played.contains_key(&key) {
            return;
        }
        let index = self.index(&Kind::Tonight);
        self.sources[index].times.push(at.text.clone());
        self.sources[index].tracks.push(track.clone().into());
        self.details.was_played(key, at.seconds);
        self.changes.push(Change::Played(id, Played { track, at }));
        // It may have been dropped from a folder that nobody added.
        self.wants_details = true;
        self.count_marks();
        self.list();
    }

    pub(super) fn was_not_played(&mut self, key: &str) {
        let index = self.index(&Kind::Tonight);
        let (Some(place), Some((id, _))) = (self.sources[index].place(key), self.tonight) else {
            return;
        };
        self.sources[index].tracks.remove(place);
        self.sources[index].times.remove(place);
        self.details.was_not_played(key);
        self.changes.push(Change::NotPlayed(id, key.into()));
        self.count_marks();
        self.list();
    }

    /// The same rating again takes it away. The list keeps its order, or the track would run away
    /// from the hand.
    pub(super) fn rate(&mut self, key: &str, stars: u8) {
        let rating = self.details.rate(key, stars);
        self.changes.push(Change::Rating(key.into(), rating));
    }

    /// Ends the night if nothing was played for a long time. `now` is in seconds.
    pub fn check_night(&mut self, now: i64) {
        let silence = i64::from(self.night_ends) * 60 * 60;
        if self.tonight.is_some_and(|(_, last)| now - last > silence) {
            self.end_night();
        }
    }

    /// What was played goes among the past nights, and nothing is marked any more.
    pub fn end_night(&mut self) {
        let Some((id, _)) = self.tonight.take() else {
            return;
        };
        let index = self.index(&Kind::Tonight);
        let source = &mut self.sources[index];
        let tracks = std::mem::take(&mut source.tracks);
        let times = std::mem::take(&mut source.times);
        if !tracks.is_empty() {
            let night = Source::night(id, tracks, times);
            self.sources.insert(index + 1, night);
        }
        self.changes.push(Change::EndNight(id));
        self.count_marks();
        // The one that was open may have moved.
        self.find_wanted();
    }
}

fn named(name: &str) -> String {
    match name.trim() {
        "" => "Playlist".into(),
        name => name.into(),
    }
}
