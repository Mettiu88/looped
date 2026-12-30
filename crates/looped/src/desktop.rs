//! What the application asks the operating system, besides audio.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, channel};

use eframe::egui::Pos2;

use crate::loader::EXTENSIONS;

pub trait Desktop {
    /// Asks the user for a folder, without waiting: the answer arrives later, and is
    /// None if they changed their mind.
    fn pick_folder(&self) -> Receiver<Option<PathBuf>>;

    /// The same for an audio file.
    fn pick_file(&self) -> Receiver<Option<PathBuf>>;

    /// Opens a folder for the user to see.
    fn show_folder(&self, folder: &Path);

    /// Position of the pointer on the screen, in pixels, if the system tells.
    fn pointer(&self) -> Option<Pos2>;

    fn now(&self) -> Moment;
}

/// A point in time.
#[derive(Clone, Debug, PartialEq)]
pub struct Moment {
    /// Since 1970, to know how long has gone by.
    pub seconds: i64,
    /// Date and time as the user sees them, "2026-12-28 21:30".
    pub text: String,
}

/// Year, month, day, hour, minute and second, where the user is.
#[cfg(windows)]
pub fn local_time() -> [u16; 6] {
    use windows_sys::Win32::{Foundation::SYSTEMTIME, System::SystemInformation::GetLocalTime};

    // SAFETY: all its fields are numbers, for which zero is a value.
    let mut now: SYSTEMTIME = unsafe { std::mem::zeroed() };
    // SAFETY: the pointer is valid for the whole call.
    unsafe { GetLocalTime(&mut now) };
    [
        now.wYear,
        now.wMonth,
        now.wDay,
        now.wHour,
        now.wMinute,
        now.wSecond,
    ]
}

/// The date where the user is, "2026-12-28", of a moment in seconds since 1970.
pub fn local_date(seconds: i64) -> String {
    #[cfg(windows)]
    {
        use windows_sys::Win32::Foundation::{FILETIME, SYSTEMTIME};
        use windows_sys::Win32::System::Time::{
            FileTimeToSystemTime, SystemTimeToTzSpecificLocalTime,
        };

        // Windows counts tenths of a microsecond since 1601.
        let ticks = seconds.saturating_add(11_644_473_600).max(0) as u64;
        let ticks = ticks.saturating_mul(10_000_000);
        let time = FILETIME {
            dwLowDateTime: ticks as u32,
            dwHighDateTime: (ticks >> 32) as u32,
        };
        // SAFETY: all their fields are numbers, for which zero is a value.
        let (mut world, mut local): (SYSTEMTIME, SYSTEMTIME) = unsafe { std::mem::zeroed() };
        // SAFETY: the pointers are valid for the whole call. Without a zone, it is that of the user.
        let is_known = unsafe {
            FileTimeToSystemTime(&time, &mut world) != 0
                && SystemTimeToTzSpecificLocalTime(std::ptr::null(), &world, &mut local) != 0
        };
        if !is_known {
            return String::new();
        }
        format!("{}-{:02}-{:02}", local.wYear, local.wMonth, local.wDay)
    }
    #[cfg(not(windows))]
    format!("day {}", seconds / 86_400)
}

/// Leaves the processor to the window and to the audio, if they want it.
pub fn lower_priority() {
    #[cfg(windows)]
    {
        use windows_sys::Win32::System::Threading::{
            GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_BELOW_NORMAL,
        };
        // SAFETY: it only concerns the thread that calls it, and may fail without harm.
        unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_BELOW_NORMAL) };
    }
}

/// A dialog blocks its thread, and the window must keep moving. macOS only allows dialogs on
/// the main thread: to be revised when we support it.
fn ask(dialog: impl FnOnce() -> Option<PathBuf> + Send + 'static) -> Receiver<Option<PathBuf>> {
    let (sender, answer) = channel();
    std::thread::spawn(move || {
        let _ = sender.send(dialog());
    });
    answer
}

pub struct SystemDesktop;

impl Desktop for SystemDesktop {
    fn pick_folder(&self) -> Receiver<Option<PathBuf>> {
        ask(|| rfd::FileDialog::new().pick_folder())
    }

    fn pick_file(&self) -> Receiver<Option<PathBuf>> {
        ask(|| {
            rfd::FileDialog::new()
                .add_filter("Audio", &EXTENSIONS)
                .pick_file()
        })
    }

    fn show_folder(&self, folder: &Path) {
        let program = if cfg!(windows) {
            "explorer"
        } else {
            "xdg-open"
        };
        if let Err(error) = std::process::Command::new(program).arg(folder).spawn() {
            tracing::warn!("cannot show {}: {error}", folder.display());
        }
    }

    fn now(&self) -> Moment {
        let since = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
        let seconds = since.unwrap_or_default().as_secs() as i64;
        #[cfg(windows)]
        let text = {
            let [year, month, day, hour, minute, _] = local_time();
            format!("{year}-{month:02}-{day:02} {hour:02}:{minute:02}")
        };
        #[cfg(not(windows))]
        let text = {
            let minutes = seconds / 60;
            let (day, hour) = (minutes / 1_440, minutes / 60 % 24);
            format!("day {day} {hour:02}:{:02}", minutes % 60)
        };
        Moment { seconds, text }
    }

    #[cfg(windows)]
    fn pointer(&self) -> Option<Pos2> {
        use windows_sys::Win32::Foundation::POINT;
        use windows_sys::Win32::UI::WindowsAndMessaging::GetCursorPos;

        let mut point = POINT { x: 0, y: 0 };
        // SAFETY: the pointer is valid for the whole call.
        let found = unsafe { GetCursorPos(&mut point) } != 0;
        found.then_some(Pos2::new(point.x as f32, point.y as f32))
    }

    #[cfg(not(windows))]
    fn pointer(&self) -> Option<Pos2> {
        None
    }
}
