//! Looks for the beats and the key of one or many tracks, in the background.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::sync::{Arc, Mutex};
use std::thread;

use looped_engine::Track;

use super::{Tempo, find_tempo};
use crate::desktop::lower_priority;
use crate::key::{Key, find_key};
use crate::loader::decode_file;
use crate::waveform::{Wave, Waveform};

/// Tracks looked at together: each one takes about 100 MB while it is.
const MOST_TOGETHER: usize = 4;

/// What was found in a track.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Found {
    pub tempo: Tempo,
    /// None if there is no clear key.
    pub key: Option<Key>,
    /// How long the track is. 0 if nobody could tell.
    pub seconds: f64,
}

impl Found {
    fn look(track: &Track, cancelled: &AtomicBool) -> Self {
        Self {
            tempo: find_tempo(track, cancelled),
            key: find_key(track, cancelled),
            seconds: track.seconds(),
        }
    }
}

/// Of a track in memory. Dropping it cancels the work.
pub struct Search {
    result: Receiver<Found>,
    cancelled: Arc<AtomicBool>,
}

impl Search {
    pub fn start(track: Arc<Track>) -> Self {
        let (sender, result) = channel();
        let cancelled = Arc::new(AtomicBool::new(false));
        thread::spawn({
            let cancelled = cancelled.clone();
            move || {
                let _ = sender.send(Found::look(&track, &cancelled));
            }
        });
        Self { result, cancelled }
    }

    /// None until it is finished. The result is given once.
    pub fn result(&self) -> Option<Found> {
        match self.result.try_recv() {
            Ok(found) => Some(found),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => Some(Found::default()),
        }
    }
}

impl Drop for Search {
    fn drop(&mut self) {
        self.cancelled.store(true, Relaxed);
    }
}

/// Of many files. Dropping it cancels what is left.
pub struct Batch {
    pub done: usize,
    pub total: usize,
    /// Files that cannot be read, among those done.
    pub unread: usize,
    /// None instead of the result for files that cannot be read.
    results: Receiver<(PathBuf, Option<(Found, Wave)>)>,
    cancelled: Arc<AtomicBool>,
}

impl Batch {
    pub fn start(files: Vec<PathBuf>) -> Self {
        let (sender, results) = channel();
        let cancelled = Arc::new(AtomicBool::new(false));
        let total = files.len();
        let files = Arc::new(Mutex::new(files.into_iter()));
        // Most of the computer stays free for the music.
        let processors = thread::available_parallelism().map_or(1, usize::from);
        for _ in 0..(processors / 4).clamp(1, MOST_TOGETHER) {
            let (sender, files, cancelled) = (sender.clone(), files.clone(), cancelled.clone());
            thread::spawn(move || {
                lower_priority();
                let next = || files.lock().ok()?.next();
                while let Some(file) = next() {
                    let track = decode_file(&file, &cancelled);
                    let found = track.map(|track| {
                        let wave = Waveform::new(track.frames(), track.sample_rate()).wave();
                        (Found::look(&track, &cancelled), wave)
                    });
                    if cancelled.load(Relaxed) || sender.send((file, found.ok())).is_err() {
                        return;
                    }
                }
            });
        }
        Self {
            done: 0,
            total,
            unread: 0,
            results,
            cancelled,
        }
    }

    /// The next file that was looked at, if any.
    pub fn result(&mut self) -> Option<(PathBuf, Option<(Found, Wave)>)> {
        match self.results.try_recv() {
            Ok(result) => {
                self.done += 1;
                self.unread += usize::from(result.1.is_none());
                Some(result)
            }
            Err(TryRecvError::Empty) => None,
            // Every thread has finished, even if one of them badly.
            Err(TryRecvError::Disconnected) => {
                self.unread += self.total - self.done;
                self.done = self.total;
                None
            }
        }
    }

    pub fn is_finished(&self) -> bool {
        self.done == self.total
    }
}

impl Drop for Batch {
    fn drop(&mut self) {
        self.cancelled.store(true, Relaxed);
    }
}
