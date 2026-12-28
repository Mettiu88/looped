//! Finds the music in a folder.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, channel};

use super::Entry;
use crate::loader::{is_supported, read_tags};

pub enum News {
    /// Files found, still without their titles.
    Files(Vec<Arc<Entry>>),
    /// The same track with its title, given its place among all those found.
    Tags(usize, Arc<Entry>),
}

/// Reads a folder in the background. It ends when nobody listens any more, and the channel
/// closes when it has finished.
pub fn read(folder: PathBuf) -> Receiver<News> {
    let (sender, news) = channel();
    std::thread::spawn(move || {
        let mut found = Vec::new();
        let mut folders = vec![folder];
        while let Some(folder) = folders.pop() {
            let (files, subfolders) = contents(&folder);
            // The last one is looked at first.
            folders.extend(subfolders.into_iter().rev());
            let entry = |path: &PathBuf| Entry::new(path.clone(), Default::default(), true);
            let entries = files.iter().map(|path| Arc::new(entry(path))).collect();
            // Also when there are none: it tells whether anybody is listening.
            if sender.send(News::Files(entries)).is_err() {
                return;
            }
            found.extend(files);
        }
        for (index, path) in found.into_iter().enumerate() {
            // Without tags the file name is already there.
            let Ok(tags) = read_tags(&path) else {
                continue;
            };
            let entry = Entry::new(path, tags, true);
            if sender.send(News::Tags(index, Arc::new(entry))).is_err() {
                return;
            }
        }
    });
    news
}

/// Files with music and subfolders, in order. A folder that cannot be read counts as empty.
fn contents(folder: &Path) -> (Vec<PathBuf>, Vec<PathBuf>) {
    let (mut files, mut folders) = (Vec::new(), Vec::new());
    for item in fs::read_dir(folder).into_iter().flatten().flatten() {
        match item.file_type() {
            // Links are not followed: they could go round in circles.
            Ok(kind) if kind.is_dir() => folders.push(item.path()),
            Ok(kind) if kind.is_file() && is_supported(&item.path()) => files.push(item.path()),
            _ => {}
        }
    }
    files.sort();
    folders.sort();
    (files, folders)
}
