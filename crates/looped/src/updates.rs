//! New versions: looked for in the background, installed only when the user asks. See
//! `docs/technical/updates.md`.

use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::sync::{Arc, Mutex, PoisonError};

use anyhow::{Context, Result};
use velopack::sources::GithubSource;
use velopack::{UpdateCheck, UpdateInfo, UpdateManager, VelopackApp};

/// The name of the package. The installer owns the folder with this name among the data of the
/// user, and deletes it when looped is removed: it can never be the one of our database.
pub const PACKAGE: &str = "LoopedDJ";

/// Where new versions come from. End-to-end tests replace it. Every call may take its time.
pub trait Updates: Send + Sync {
    /// Whether this copy was installed. The others cannot be replaced.
    fn is_installed(&self) -> bool;

    /// The version to install, if there is a newer one.
    fn check(&self) -> Result<Option<String>>;

    /// Downloads the version found by the last check.
    fn download(&self) -> Result<()>;

    /// Installs what was downloaded and opens it, as soon as this program is closed.
    fn install(&self) -> Result<()>;
}

/// The releases on GitHub.
pub struct GithubUpdates {
    /// None if this copy was not installed.
    manager: Option<UpdateManager>,
    found: Mutex<Option<Box<UpdateInfo>>>,
}

/// The installer sometimes starts the program only to tell it something, and it must end at once:
/// to be called before anything else.
pub fn answer_the_installer() {
    // What was downloaded waits for the user too.
    VelopackApp::build().set_auto_apply_on_startup(false).run();
}

impl GithubUpdates {
    pub fn of_this_program() -> Self {
        // Whoever has a trial version wants to know about the next one.
        let is_trial = env!("CARGO_PKG_VERSION").contains('-');
        let source = GithubSource::new(env!("CARGO_PKG_REPOSITORY"), None, is_trial);
        let manager = UpdateManager::new(source, None, None);
        Self {
            manager: manager.ok(),
            found: Mutex::default(),
        }
    }

    fn manager(&self) -> Result<&UpdateManager> {
        self.manager.as_ref().context("looped is not installed")
    }

    fn found(&self) -> Result<Box<UpdateInfo>> {
        let found = self.found.lock().unwrap_or_else(PoisonError::into_inner);
        found.clone().context("no new version was found")
    }
}

impl Updates for GithubUpdates {
    fn is_installed(&self) -> bool {
        self.manager.is_some()
    }

    fn check(&self) -> Result<Option<String>> {
        let found = match self.manager()?.check_for_updates()? {
            UpdateCheck::UpdateAvailable(found) => Some(found),
            UpdateCheck::NoUpdateAvailable | UpdateCheck::RemoteIsEmpty => None,
        };
        let version = found
            .as_ref()
            .map(|new| new.TargetFullRelease.Version.clone());
        *self.found.lock().unwrap_or_else(PoisonError::into_inner) = found;
        Ok(version)
    }

    fn download(&self) -> Result<()> {
        Ok(self.manager()?.download_updates(&*self.found()?, None)?)
    }

    fn install(&self) -> Result<()> {
        let new = self.found()?.TargetFullRelease;
        let no_arguments: [&str; 0] = [];
        let manager = self.manager()?;
        Ok(manager.wait_exit_then_apply_updates(new, false, true, no_arguments)?)
    }
}

/// What is known of the next version, by its number.
#[derive(Clone, Debug, PartialEq)]
pub enum State {
    /// This copy was not installed.
    Fixed,
    Unknown,
    Checking,
    Latest,
    Available(String),
    Downloading(String),
    /// Downloaded, but the music plays: the user will say when.
    Ready(String),
    /// About to close.
    Installing,
    Failed(String),
}

enum Answer {
    Checked(Result<Option<String>>),
    Downloaded(Result<()>),
}

/// Follows the search for a new version, from the click to the restart.
pub struct Updater {
    updates: Arc<dyn Updates>,
    pub state: State,
    answer: Option<Receiver<Answer>>,
    /// Nobody asked for the check that is going on: if it fails, there is no need to say it.
    is_quiet: bool,
}

impl Updater {
    pub fn new(updates: Arc<dyn Updates>) -> Self {
        let state = match updates.is_installed() {
            true => State::Unknown,
            false => State::Fixed,
        };
        Self {
            updates,
            state,
            answer: None,
            is_quiet: false,
        }
    }

    pub fn can_check(&self) -> bool {
        self.answer.is_none() && !matches!(self.state, State::Fixed | State::Installing)
    }

    pub fn check(&mut self, is_quiet: bool) {
        if self.can_check() {
            self.is_quiet = is_quiet;
            self.state = State::Checking;
            self.ask(|updates| Answer::Checked(updates.check()));
        }
    }

    /// The user wants the new version: it is downloaded, if it was not yet, and installed.
    /// Returns whether the program must close now.
    pub fn install(&mut self) -> bool {
        match &self.state {
            State::Available(version) => {
                self.state = State::Downloading(version.clone());
                self.ask(|updates| Answer::Downloaded(updates.download()));
                false
            }
            State::Ready(_) => match self.updates.install() {
                Ok(()) => {
                    self.state = State::Installing;
                    true
                }
                Err(error) => {
                    self.failed("Cannot install the update", &error);
                    false
                }
            },
            _ => false,
        }
    }

    /// Takes the answers. Returns whether the program must close now: what the user asked for is
    /// done at once, unless meanwhile the program has become busy.
    pub fn update(&mut self, is_busy: bool) -> bool {
        let answer = match self.answer.as_ref().map(Receiver::try_recv) {
            None | Some(Err(TryRecvError::Empty)) => return false,
            Some(Err(TryRecvError::Disconnected)) => {
                self.answer = None;
                self.state = State::Unknown;
                return false;
            }
            Some(Ok(answer)) => answer,
        };
        self.answer = None;
        match answer {
            Answer::Checked(Ok(Some(version))) => self.state = State::Available(version),
            Answer::Checked(Ok(None)) => self.state = State::Latest,
            Answer::Checked(Err(error)) if self.is_quiet => {
                tracing::warn!("cannot look for updates: {error:#}");
                self.state = State::Unknown;
            }
            Answer::Checked(Err(error)) => self.failed("Cannot look for updates", &error),
            Answer::Downloaded(Ok(())) => {
                if let State::Downloading(version) = &self.state {
                    self.state = State::Ready(version.clone());
                }
                return !is_busy && self.install();
            }
            Answer::Downloaded(Err(error)) => self.failed("Cannot download the update", &error),
        }
        false
    }

    fn failed(&mut self, what: &str, error: &anyhow::Error) {
        tracing::warn!("{what}: {error:#}");
        self.state = State::Failed(format!("{what}: {error}"));
    }

    fn ask(&mut self, question: impl FnOnce(&dyn Updates) -> Answer + Send + 'static) {
        let (sender, answer) = channel();
        let updates = self.updates.clone();
        std::thread::spawn(move || {
            crate::desktop::lower_priority();
            let _ = sender.send(question(&*updates));
        });
        self.answer = Some(answer);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::Places;

    /// Removing looped deletes the folder of the package, with everything in it.
    #[test]
    fn removing_the_program_keeps_what_belongs_to_the_user() {
        let data = Places::of_this_computer().data;
        let folder = data.file_name().unwrap().to_str().unwrap();
        assert!(!folder.eq_ignore_ascii_case(PACKAGE));
        let release = include_str!("../../../.github/workflows/release.yml");
        assert!(release.contains(&format!("--packId {PACKAGE} ")));
    }

    #[test]
    fn a_copy_that_was_not_installed_does_not_look_for_updates() {
        // Like this one, that runs the tests.
        let mut updater = Updater::new(Arc::new(GithubUpdates::of_this_program()));
        assert_eq!(updater.state, State::Fixed);
        updater.check(false);
        assert_eq!(updater.state, State::Fixed);
        assert!(!updater.can_check() && !updater.install());
    }
}
