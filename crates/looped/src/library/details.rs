//! What is known of the tracks besides their titles: what the files say, read in the background and
//! remembered, what Serato says, and what the user did with them in looped. See `docs/features/library-at-a-glance.md`.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::time::UNIX_EPOCH;

use super::{Entry, simplified};
use crate::desktop::lower_priority;
use crate::loader::read_details;

/// How many files are taken at each redraw, at most: they have to be saved too.
const AT_ONCE: usize = 200;
/// A difference in length that nobody would see, in seconds.
const SAME_LENGTH: f64 = 0.01;

/// What is known of a file, by the key of its path.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FileInfo {
    /// When looped first saw it, in seconds since 1970.
    pub seen: i64,
    /// Size and time of the last change when it was read. None if it was not read yet.
    pub stamp: Option<(i64, i64)>,
    pub seconds: Option<f64>,
    pub year: Option<u16>,
    pub comment: String,
}

/// The same according to Serato.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Written {
    pub seconds: Option<f64>,
    pub year: Option<u16>,
    pub comment: String,
    /// In seconds since 1970.
    pub added: Option<i64>,
    pub plays: u32,
}

/// What is shown of a track.
#[derive(Default)]
pub struct Details<'a> {
    pub seconds: Option<f64>,
    pub year: Option<u16>,
    pub comment: &'a str,
    pub added: Option<i64>,
    /// From 1 to 5.
    pub rating: Option<u8>,
    /// In how many nights it was played, and how many times in Serato.
    pub plays: [u32; 2],
    /// In looped, in seconds since 1970.
    pub last_played: Option<i64>,
}

impl Details<'_> {
    pub fn all_plays(&self) -> u32 {
        self.plays[0].saturating_add(self.plays[1])
    }
}

/// A file to be read, if it is not as it was.
pub struct Wanted {
    pub key: String,
    pub path: PathBuf,
}

enum News {
    /// How many files have to be read.
    Total(usize),
    Read(String, FileInfo),
}

struct Reading {
    news: Receiver<News>,
    done: usize,
    total: usize,
}

#[derive(Default)]
pub struct AllDetails {
    files: HashMap<String, FileInfo>,
    serato: HashMap<String, Written>,
    /// The comments that are shown, simplified to be searched.
    comments: HashMap<String, String>,
    /// Those of looped, from 1 to 5.
    ratings: HashMap<String, u8>,
    /// When each track was played, once for each night, from the oldest.
    nights: HashMap<String, Vec<i64>>,
    reading: Option<Reading>,
}

impl AllDetails {
    pub fn new(files: HashMap<String, FileInfo>, ratings: HashMap<String, u8>) -> Self {
        let mut details = Self {
            files,
            ratings,
            ..Default::default()
        };
        details.prepare_comments();
        details
    }

    pub fn set_serato(&mut self, written: HashMap<String, Written>) {
        self.serato = written;
        self.prepare_comments();
    }

    /// The same rating again takes it away. Returns the new one.
    pub fn rate(&mut self, key: &str, stars: u8) -> Option<u8> {
        if self.ratings.get(key) == Some(&stars) {
            self.ratings.remove(key);
            return None;
        }
        self.ratings.insert(key.into(), stars);
        Some(stars)
    }

    /// Once for each night, after those before.
    pub fn was_played(&mut self, key: String, seconds: i64) {
        self.nights.entry(key).or_default().push(seconds);
    }

    /// In the last night in which it was.
    pub fn was_not_played(&mut self, key: &str) {
        if let Some(nights) = self.nights.get_mut(key) {
            nights.pop();
        }
    }

    fn prepare_comments(&mut self) {
        let keys = self.files.keys().chain(self.serato.keys());
        let comments = keys.filter_map(|key| {
            let comment = self.by_key(key).comment;
            (!comment.is_empty()).then(|| (key.clone(), simplified(comment)))
        });
        self.comments = comments.collect();
    }

    pub fn of(&self, entry: &Entry) -> Details<'_> {
        self.by_key(&entry.key)
    }

    fn by_key(&self, key: &str) -> Details<'_> {
        let (file, serato) = (self.files.get(key), self.serato.get(key));
        let comments = [
            serato.map(|written| &*written.comment),
            file.map(|file| &*file.comment),
        ];
        let mut comments = comments.into_iter().flatten();
        let nights = self.nights.get(key).map_or(&[][..], Vec::as_slice);
        Details {
            // Serato rounds it, or does not know it.
            seconds: file
                .and_then(|file| file.seconds)
                .or(serato.and_then(|written| written.seconds)),
            year: serato
                .and_then(|written| written.year)
                .or(file.and_then(|file| file.year)),
            comment: comments
                .find(|comment| !comment.is_empty())
                .unwrap_or_default(),
            added: serato
                .and_then(|written| written.added)
                .or(file.map(|file| file.seen)),
            rating: self.ratings.get(key).copied(),
            plays: [
                nights.len() as u32,
                serato.map_or(0, |written| written.plays),
            ],
            last_played: nights.last().copied(),
        }
    }

    pub fn comment_has(&self, entry: &Entry, word: &str) -> bool {
        let comment = self.comments.get(&entry.key);
        comment.is_some_and(|comment| comment.contains(word))
    }

    /// Reads the files that have changed since the last time, in the background. What was being
    /// read is given up.
    pub fn read(&mut self, files: Vec<Wanted>) {
        let stamp = |file: Wanted| {
            let known = self.files.get(&file.key).and_then(|info| info.stamp);
            (file, known)
        };
        let files: Vec<_> = files.into_iter().map(stamp).collect();
        let (sender, news) = channel();
        std::thread::spawn(move || {
            lower_priority();
            let changed = files.into_iter().filter_map(|(file, known)| {
                let stamp = stamp_of(&file.path)?;
                (known != Some(stamp)).then_some((file, stamp))
            });
            let changed: Vec<_> = changed.collect();
            if sender.send(News::Total(changed.len())).is_err() {
                return;
            }
            for (file, stamp) in changed {
                let info = FileInfo {
                    stamp: Some(stamp),
                    // Also if it cannot be read: until it changes there is no use in trying.
                    ..read_details(&file.path).unwrap_or_default()
                };
                if sender.send(News::Read(file.key, info)).is_err() {
                    return;
                }
            }
        });
        self.reading = Some(Reading {
            news,
            done: 0,
            total: 0,
        });
    }

    /// How many files were read, and out of how many.
    pub fn progress(&self) -> Option<(usize, usize)> {
        let reading = self.reading.as_ref()?;
        Some((reading.done, reading.total))
    }

    /// Takes what was read since the last call: it has to be saved. Then, whether it was the end
    /// and something was found. `now` is in seconds since 1970.
    pub fn update(&mut self, now: i64) -> (Vec<(String, FileInfo)>, bool) {
        let mut read = Vec::new();
        let mut is_over = false;
        let Some(reading) = &mut self.reading else {
            return (read, false);
        };
        while read.len() < AT_ONCE {
            match reading.news.try_recv() {
                Ok(News::Total(total)) => reading.total = total,
                Ok(News::Read(key, info)) => {
                    reading.done += 1;
                    read.push((key, info));
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    is_over = true;
                    break;
                }
            }
        }
        let found = is_over && reading.done > 0;
        if is_over {
            self.reading = None;
        }
        for (key, info) in &mut read {
            info.seen = now;
            if let Some(known) = self.files.get(key) {
                info.seen = known.seen;
                if known.stamp.is_none() {
                    // It was measured while it played, which is more precise.
                    info.seconds = known.seconds.or(info.seconds);
                }
            }
            self.files.insert(key.clone(), info.clone());
            match self.by_key(key).comment {
                "" => self.comments.remove(key),
                comment => self.comments.insert(key.clone(), simplified(comment)),
            };
        }
        (read, found)
    }

    /// The whole file was decoded, so its length is certain. Returns what has to be saved.
    pub fn measured(&mut self, key: String, seconds: f64, now: i64) -> Option<(String, FileInfo)> {
        let is_new = |info: &FileInfo| {
            let known = info.seconds;
            known.is_none_or(|known| (known - seconds).abs() > SAME_LENGTH)
        };
        let info = self.files.entry(key.clone()).or_insert(FileInfo {
            seen: now,
            ..Default::default()
        });
        if seconds <= 0.0 || !is_new(info) {
            return None;
        }
        info.seconds = Some(seconds);
        Some((key, info.clone()))
    }
}

/// None if the file is not there.
fn stamp_of(path: &Path) -> Option<(i64, i64)> {
    let about = fs::metadata(path).ok()?;
    let modified = about.modified().ok()?;
    let since = modified.duration_since(UNIX_EPOCH).unwrap_or_default();
    Some((about.len() as i64, since.as_millis() as i64))
}

/// The year at the beginning of a date. Some files have other things there.
pub fn year(text: &str) -> Option<u16> {
    let text = text.trim();
    let digits = text.bytes().take_while(u8::is_ascii_digit).count();
    let year = text.get(..4).filter(|_| digits == 4)?.parse().ok()?;
    (1_000..=2_999).contains(&year).then_some(year)
}

/// As it is written in the list.
pub fn length(seconds: f64) -> String {
    let seconds = seconds.round() as u64;
    let (minutes, seconds) = (seconds / 60, seconds % 60);
    match minutes / 60 {
        0 => format!("{minutes}:{seconds:02}"),
        hours => format!("{hours}:{:02}:{seconds:02}", minutes % 60),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_years_are_years() {
        assert_eq!(year("1999"), Some(1_999));
        assert_eq!(year(" 2021-05-03"), Some(2_021));
        for text in ["", "99", "www.example.com", "20210503", "0000", "è1999"] {
            assert_eq!(year(text), None, "{text}");
        }
    }

    #[test]
    fn lengths_are_written_in_minutes() {
        assert_eq!(length(59.6), "1:00");
        assert_eq!(length(245.0), "4:05");
        assert_eq!(length(3_725.0), "1:02:05");
    }

    #[test]
    fn serato_is_first_but_for_the_length() {
        let file = FileInfo {
            seen: 10,
            seconds: Some(61.5),
            year: Some(2_001),
            comment: "from the file".into(),
            ..Default::default()
        };
        let mut all = AllDetails::new([("a".into(), file)].into(), HashMap::new());
        let details = all.by_key("a");
        assert_eq!((details.year, details.added), (Some(2_001), Some(10)));
        let written = Written {
            seconds: Some(61.0),
            year: Some(1_998),
            comment: String::new(),
            added: Some(5),
            plays: 4,
        };
        all.set_serato([("a".into(), written)].into());
        let details = all.by_key("a");
        assert_eq!((details.year, details.added), (Some(1_998), Some(5)));
        assert_eq!(details.seconds, Some(61.5));
        assert_eq!(details.comment, "from the file");
    }

    #[test]
    fn plays_are_those_of_both() {
        let mut all = AllDetails::default();
        let written = Written {
            plays: 4,
            ..Default::default()
        };
        all.set_serato([("a".into(), written)].into());
        let plays = |all: &AllDetails| (all.by_key("a").plays, all.by_key("a").last_played);
        assert_eq!(plays(&all), ([0, 4], None));
        all.was_played("a".into(), 10);
        all.was_played("a".into(), 20);
        assert_eq!(plays(&all), ([2, 4], Some(20)));
        // The night before is the last one again.
        all.was_not_played("a");
        assert_eq!(plays(&all), ([1, 4], Some(10)));
        all.was_not_played("a");
        all.was_not_played("a");
        assert_eq!(plays(&all), ([0, 4], None));
    }

    #[test]
    fn a_measured_length_is_saved_once() {
        let mut all = AllDetails::default();
        let (_, info) = all.measured("a".into(), 12.5, 7).unwrap();
        assert_eq!((info.seconds, info.seen), (Some(12.5), 7));
        assert!(all.measured("a".into(), 12.5, 8).is_none());
        assert!(all.measured("a".into(), 0.0, 8).is_none());
    }
}
