//! A track of the library heard in the headphones, without a deck. See
//! `docs/features/prelisten.md`.

use std::path::{Path, PathBuf};

use looped_engine::Command;

use crate::audio::Output;
use crate::loader::{LONGEST_TRACK, Loading};

#[derive(Default)]
pub struct Prelisten {
    current: Option<Current>,
}

struct Current {
    path: PathBuf,
    /// Until the file has been read.
    loading: Option<Loading>,
    /// In seconds, once it has been read.
    length: f64,
    /// From 0 to 1.
    place: f64,
}

/// What the library shows of it.
#[derive(Clone, Copy)]
pub struct Heard<'a> {
    pub path: &'a Path,
    pub is_reading: bool,
    /// Where it is, or where it will begin, from 0 to 1.
    pub place: f64,
}

/// What stops the engine, and gives back the memory of the track.
const STOP: Command = Command::Prelisten(None, 1.0);

impl Prelisten {
    pub fn is_on(&self) -> bool {
        self.current.is_some()
    }

    pub fn path(&self) -> Option<&Path> {
        self.current.as_ref().map(|current| &*current.path)
    }

    pub fn heard(&self) -> Option<Heard<'_>> {
        self.current.as_ref().map(|current| Heard {
            path: &current.path,
            is_reading: current.loading.is_some(),
            place: current.place,
        })
    }

    /// Reads a file, to hear it from a place. The track before, if any, is over.
    pub fn start(&mut self, path: PathBuf, place: f64) -> Option<Command> {
        let stop = self.stop();
        self.current = Some(Current {
            loading: Some(Loading::start(path.clone(), LONGEST_TRACK)),
            path,
            length: 0.0,
            place,
        });
        stop
    }

    pub fn jump(&mut self, place: f64) -> Option<Command> {
        let current = self.current.as_mut()?;
        current.place = place;
        let is_ready = current.loading.is_none();
        is_ready.then_some(Command::SeekPrelisten(place * current.length))
    }

    /// Also while the file is being read.
    pub fn stop(&mut self) -> Option<Command> {
        self.current.take().map(|_| STOP)
    }

    /// The device was closed, and the engine with it.
    pub fn silence(&mut self) {
        self.current = None;
    }

    /// Takes the file when it is ready, and follows the engine. The error says why it cannot be
    /// heard.
    pub fn update(
        &mut self,
        output: Option<&Output>,
        auto_gain: bool,
    ) -> Result<Vec<Command>, String> {
        let Some(current) = &mut self.current else {
            return Ok(Vec::new());
        };
        let Some(loading) = &current.loading else {
            return Ok(match output.and_then(Output::prelisten) {
                Some(Some(seconds)) => {
                    current.place = (seconds / current.length).min(1.0);
                    Vec::new()
                }
                // At the end.
                Some(None) => self.stop().into_iter().collect(),
                None => Vec::new(),
            });
        };
        match loading.result() {
            None => Ok(Vec::new()),
            Some(Ok(track)) => {
                current.loading = None;
                current.length = track.audio.seconds();
                let correction = if auto_gain { track.correction } else { 0.0 };
                let gain = 10.0_f32.powf(correction / 20.0);
                let mut commands = vec![Command::Prelisten(Some(track.audio), gain)];
                if current.place > 0.0 {
                    let seconds = current.place * current.length;
                    commands.push(Command::SeekPrelisten(seconds));
                }
                Ok(commands)
            }
            Some(Err(error)) => {
                let message = format!("Cannot hear {}: {error:#}", loading.name);
                tracing::warn!("{message}");
                self.current = None;
                Err(message)
            }
        }
    }
}
