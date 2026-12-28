//! Records the master in a file. The audio thread only fills a queue: a thread of its own
//! writes, and may be as slow as the disk is.

use std::io::{self, ErrorKind, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use rtrb::Consumer;

use crate::audio::{Output, Recorded};

/// Two samples of 24 bits.
const FRAME_BYTES: usize = 6;
const HEADER_BYTES: u32 = 44;
/// Frames written together.
const CHUNK: usize = 4_096;
/// If the program or the PC stops suddenly, only what came after the last save is lost.
const SAVE_EVERY: Duration = Duration::from_secs(1);
/// How long to wait when there is nothing to write.
const PAUSE: Duration = Duration::from_millis(20);

/// Where recordings go. End-to-end tests replace it with a slow or full one.
pub trait Disk: Send + Sync {
    fn folder(&self) -> &Path;

    /// Date and time, as part of a file name.
    fn now(&self) -> String;

    /// Creates a file, which must not exist yet.
    fn create(&self, path: &Path) -> io::Result<Box<dyn File>>;

    /// Size of the largest file, in bytes. A WAV cannot describe a larger one.
    fn largest(&self) -> u32 {
        u32::MAX
    }
}

pub trait File: Write + Seek + Send {
    /// Makes sure that what was written survives a sudden stop.
    fn save(&mut self) -> io::Result<()>;
}

impl File for std::fs::File {
    fn save(&mut self) -> io::Result<()> {
        self.sync_data()
    }
}

/// What the writing thread tells the window.
#[derive(Default)]
struct Progress {
    /// Written so far, the missing ones included.
    frames: AtomicU64,
    /// Those that the disk was too slow for.
    missing: AtomicU64,
    /// The file being written, once there is one.
    path: Mutex<Option<PathBuf>>,
    error: Mutex<Option<String>>,
}

struct Recording {
    /// Gives back the queue when it has finished.
    thread: JoinHandle<Consumer<Recorded>>,
    progress: Arc<Progress>,
    sample_rate: u32,
    is_stopping: bool,
    /// The output it was recording is closed.
    is_orphan: bool,
}

pub struct Recorder {
    disk: Arc<dyn Disk>,
    /// Chosen by the user, in place of that of the disk. It is never created: if it is
    /// missing, a disk may have to be plugged in.
    pub chosen: Option<PathBuf>,
    recording: Option<Recording>,
    /// How the last one ended.
    message: Option<String>,
}

impl Recorder {
    pub fn new(disk: Arc<dyn Disk>) -> Self {
        Self {
            disk,
            chosen: None,
            recording: None,
            message: None,
        }
    }

    pub fn folder(&self) -> &Path {
        self.chosen.as_deref().unwrap_or(self.usual_folder())
    }

    pub fn usual_folder(&self) -> &Path {
        self.disk.folder()
    }

    /// The folder, once it is sure that it is there.
    pub fn ready_folder(&self) -> io::Result<&Path> {
        ready(self.chosen.as_deref(), &*self.disk)
    }

    pub fn is_recording(&self) -> bool {
        self.recording.as_ref().is_some_and(|now| !now.is_stopping)
    }

    /// The last pieces are being written.
    pub fn is_saving(&self) -> bool {
        self.recording.as_ref().is_some_and(|now| now.is_stopping)
    }

    /// Seconds recorded so far.
    pub fn seconds(&self) -> f64 {
        self.recording
            .as_ref()
            .map_or(0.0, |now| now.seconds(&now.progress.frames))
    }

    pub fn message(&self) -> Option<String> {
        match &self.recording {
            Some(now) => now.missing(),
            None => self.message.clone(),
        }
    }

    pub fn start(&mut self, output: &mut Output) {
        if self.recording.is_some() {
            return;
        }
        let Some(queue) = output.start_recording() else {
            return;
        };
        self.message = None;
        let progress = Arc::new(Progress::default());
        let sample_rate = output.format.sample_rate;
        let (disk, chosen, shared) = (self.disk.clone(), self.chosen.clone(), progress.clone());
        self.recording = Some(Recording {
            thread: std::thread::spawn(move || {
                record(queue, &*disk, chosen.as_deref(), &shared, sample_rate)
            }),
            progress,
            sample_rate,
            is_stopping: false,
            is_orphan: false,
        });
    }

    pub fn stop(&mut self, output: &Output) {
        if let Some(now) = &mut self.recording {
            now.is_stopping = true;
            output.stop_recording();
        }
    }

    /// The output is closed: what is left in the queue is all there is.
    pub fn output_closed(&mut self) {
        if let Some(now) = &mut self.recording {
            (now.is_stopping, now.is_orphan) = (true, true);
        }
    }

    /// Follows the writing thread.
    pub fn update(&mut self, output: Option<&mut Output>) {
        let has_failed = |now: &Recording| lock(&now.progress.error).is_some();
        if self.is_recording()
            && self.recording.as_ref().is_some_and(has_failed)
            && let Some(output) = &output
        {
            self.stop(output);
        }
        let finished = self.recording.take_if(|now| now.thread.is_finished());
        let Some(now) = finished else {
            return;
        };
        self.message = Some(now.ending());
        if let (Ok(queue), Some(output), false) = (now.thread.join(), output, now.is_orphan) {
            output.recording_ended(queue);
        }
    }
}

impl Drop for Recorder {
    /// The program is closing, and its output is closed already.
    fn drop(&mut self) {
        if let Some(now) = self.recording.take() {
            let _ = now.thread.join();
        }
    }
}

impl Recording {
    fn seconds(&self, frames: &AtomicU64) -> f64 {
        frames.load(Relaxed) as f64 / f64::from(self.sample_rate)
    }

    fn missing(&self) -> Option<String> {
        let missing = self.seconds(&self.progress.missing);
        (missing > 0.0).then(|| format!("{missing:.1} s missing: the disk was too slow"))
    }

    fn ending(&self) -> String {
        let path = lock(&self.progress.path);
        let name = path.as_deref().and_then(Path::file_name);
        let name = name.map(|name| name.to_string_lossy());
        match (&*lock(&self.progress.error), name, self.missing()) {
            (Some(error), Some(name), _) => {
                format!("Recording stopped: {error}. What came before is in {name}")
            }
            (Some(error), None, _) => format!("Cannot record: {error}"),
            (None, Some(name), Some(missing)) => format!("Saved {name}, {missing}"),
            (None, Some(name), None) => format!("Saved {name}"),
            (None, None, _) => "Nothing was recorded".into(),
        }
    }
}

fn lock<T>(value: &Mutex<T>) -> MutexGuard<'_, T> {
    value.lock().unwrap_or_else(PoisonError::into_inner)
}

fn ready<'a>(chosen: Option<&'a Path>, disk: &'a dyn Disk) -> io::Result<&'a Path> {
    match chosen {
        Some(folder) if folder.is_dir() => Ok(folder),
        Some(folder) => {
            let text = format!("the folder {} is not there", folder.display());
            Err(io::Error::new(ErrorKind::NotFound, text))
        }
        None => std::fs::create_dir_all(disk.folder()).map(|()| disk.folder()),
    }
}

/// Runs on a thread of its own, until the recording ends or the audio is gone.
fn record(
    mut queue: Consumer<Recorded>,
    disk: &dyn Disk,
    chosen: Option<&Path>,
    progress: &Progress,
    sample_rate: u32,
) -> Consumer<Recorded> {
    if let Err(error) = write(&mut queue, disk, chosen, progress, sample_rate) {
        tracing::error!("recording stopped: {error}");
        *lock(&progress.error) = Some(error.to_string());
        // What is still to come is of no use, but the queue must be left empty.
        loop {
            let is_abandoned = queue.is_abandoned();
            match queue.pop() {
                Ok(Recorded::End) => break,
                Ok(_) => {}
                Err(_) if is_abandoned => break,
                Err(_) => std::thread::sleep(PAUSE),
            }
        }
    }
    queue
}

fn write(
    queue: &mut Consumer<Recorded>,
    disk: &dyn Disk,
    chosen: Option<&Path>,
    progress: &Progress,
    sample_rate: u32,
) -> io::Result<()> {
    let folder = ready(chosen, disk)?;
    let mut wave = Wave::create(disk, folder, progress, sample_rate)?;
    let mut saved = Instant::now();
    let mut chunk = Vec::with_capacity(CHUNK * FRAME_BYTES);
    let silence = [0; CHUNK * FRAME_BYTES];
    loop {
        let is_abandoned = queue.is_abandoned();
        let mut missing = 0;
        let mut is_over = false;
        chunk.clear();
        while chunk.len() < CHUNK * FRAME_BYTES && missing == 0 && !is_over {
            match queue.pop() {
                Ok(Recorded::Frame(frame)) => {
                    chunk.extend(frame.into_iter().flat_map(to_24_bits));
                }
                Ok(Recorded::Missing(frames)) => missing = frames,
                Ok(Recorded::End) => is_over = true,
                Err(_) => break,
            }
        }
        let is_idle = chunk.is_empty() && missing == 0;
        wave.write(&chunk)?;
        progress.missing.fetch_add(missing, Relaxed);
        while missing > 0 {
            let frames = missing.min(CHUNK as u64);
            wave.write(&silence[..frames as usize * FRAME_BYTES])?;
            missing -= frames;
        }
        if is_over || is_idle && is_abandoned {
            return wave.save();
        }
        if saved.elapsed() >= SAVE_EVERY {
            saved = Instant::now();
            wave.save()?;
        }
        if is_idle {
            std::thread::sleep(PAUSE);
        }
    }
}

/// A WAV file being written, and those that follow it when it is full.
struct Wave<'a> {
    disk: &'a dyn Disk,
    folder: &'a Path,
    progress: &'a Progress,
    sample_rate: u32,
    /// Common to all its files.
    name: String,
    file: Box<dyn File>,
    /// Of sound, written for sure.
    bytes: u32,
}

impl<'a> Wave<'a> {
    fn create(
        disk: &'a dyn Disk,
        folder: &'a Path,
        progress: &'a Progress,
        sample_rate: u32,
    ) -> io::Result<Self> {
        let name = disk.now();
        let file = next_file(disk, folder, progress, &name)?;
        let mut wave = Self {
            disk,
            folder,
            progress,
            sample_rate,
            name,
            file,
            bytes: 0,
        };
        wave.file.write_all(&header(sample_rate, 0))?;
        Ok(wave)
    }

    /// Writes some whole frames.
    fn write(&mut self, mut sound: &[u8]) -> io::Result<()> {
        while !sound.is_empty() {
            let room = (self.disk.largest() - HEADER_BYTES - self.bytes) as usize;
            let now = sound.len().min(room / FRAME_BYTES * FRAME_BYTES);
            if now == 0 {
                self.save()?;
                self.file = next_file(self.disk, self.folder, self.progress, &self.name)?;
                self.bytes = 0;
                self.file.write_all(&header(self.sample_rate, 0))?;
                continue;
            }
            if let Err(error) = self.file.write_all(&sound[..now]) {
                // What came before can still be kept.
                let _ = self.save();
                return Err(error);
            }
            self.bytes += now as u32;
            let frames = now / FRAME_BYTES;
            self.progress.frames.fetch_add(frames as u64, Relaxed);
            sound = &sound[now..];
        }
        Ok(())
    }

    /// Makes the file complete as it is now.
    fn save(&mut self) -> io::Result<()> {
        self.file.seek(SeekFrom::Start(0))?;
        self.file.write_all(&header(self.sample_rate, self.bytes))?;
        let end = HEADER_BYTES + self.bytes;
        self.file.seek(SeekFrom::Start(end.into()))?;
        self.file.save()
    }
}

/// The first file with this name that does not exist yet.
fn next_file(
    disk: &dyn Disk,
    folder: &Path,
    progress: &Progress,
    name: &str,
) -> io::Result<Box<dyn File>> {
    let mut number = 1;
    loop {
        let file_name = match number {
            1 => format!("{name}.wav"),
            _ => format!("{name} ({number}).wav"),
        };
        let path = folder.join(file_name);
        match disk.create(&path) {
            Err(error) if error.kind() == ErrorKind::AlreadyExists => number += 1,
            Err(error) => return Err(error),
            Ok(file) => {
                *lock(&progress.path) = Some(path);
                return Ok(file);
            }
        }
    }
}

/// The three bytes of a sample, the lowest first.
fn to_24_bits(sample: f32) -> [u8; 3] {
    const FULL: f32 = 8_388_608.0;
    let sample = (sample * FULL).round().clamp(-FULL, FULL - 1.0) as i32;
    let [low, middle, high, _] = sample.to_le_bytes();
    [low, middle, high]
}

/// The beginning of a WAV with some bytes of sound.
fn header(sample_rate: u32, bytes: u32) -> [u8; HEADER_BYTES as usize] {
    let mut header = [0; HEADER_BYTES as usize];
    let mut at = 0;
    let mut put = |bytes: &[u8]| {
        header[at..at + bytes.len()].copy_from_slice(bytes);
        at += bytes.len();
    };
    put(b"RIFF");
    // Everything after this number.
    put(&(HEADER_BYTES - 8 + bytes).to_le_bytes());
    put(b"WAVEfmt ");
    put(&16_u32.to_le_bytes());
    // Whole numbers, two channels.
    put(&1_u16.to_le_bytes());
    put(&2_u16.to_le_bytes());
    put(&sample_rate.to_le_bytes());
    put(&(sample_rate * FRAME_BYTES as u32).to_le_bytes());
    put(&(FRAME_BYTES as u16).to_le_bytes());
    put(&24_u16.to_le_bytes());
    put(b"data");
    put(&bytes.to_le_bytes());
    header
}

/// The Music folder of the user.
pub struct SystemDisk {
    folder: PathBuf,
}

impl SystemDisk {
    pub fn of_this_computer() -> Self {
        Self::new(music_folder().unwrap_or_default().join("looped"))
    }

    pub fn new(folder: PathBuf) -> Self {
        Self { folder }
    }
}

impl Disk for SystemDisk {
    fn folder(&self) -> &Path {
        &self.folder
    }

    #[cfg(windows)]
    fn now(&self) -> String {
        let [year, month, day, hour, minute, second] = crate::desktop::local_time();
        format!("{year}-{month:02}-{day:02} {hour:02}.{minute:02}.{second:02}")
    }

    #[cfg(not(windows))]
    fn now(&self) -> String {
        let since = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
        format!("Mix {}", since.unwrap_or_default().as_secs())
    }

    fn create(&self, path: &Path) -> io::Result<Box<dyn File>> {
        Ok(Box::new(std::fs::File::create_new(path)?))
    }
}

/// The user may have moved it: only the system knows where it is.
#[cfg(windows)]
fn music_folder() -> Option<PathBuf> {
    use std::os::windows::ffi::OsStringExt;
    use windows_sys::Win32::System::Com::CoTaskMemFree;
    use windows_sys::Win32::UI::Shell::{FOLDERID_Music, SHGetKnownFolderPath};

    let mut text = std::ptr::null_mut();
    // SAFETY: the pointers are valid for the whole call. No token means the current user.
    let result =
        unsafe { SHGetKnownFolderPath(&FOLDERID_Music, 0, std::ptr::null_mut(), &mut text) };
    let folder = (result == 0 && !text.is_null()).then(|| {
        // SAFETY: when it succeeds, the text ends with a zero.
        let length = (0..)
            .take_while(|&index| unsafe { *text.add(index) } != 0)
            .count();
        // SAFETY: that many units have just been read.
        let units = unsafe { std::slice::from_raw_parts(text, length) };
        PathBuf::from(std::ffi::OsString::from_wide(units))
    });
    // SAFETY: the text belongs to us, also when the call fails, and is not used any more.
    unsafe { CoTaskMemFree(text.cast()) };
    folder
}

#[cfg(not(windows))]
fn music_folder() -> Option<PathBuf> {
    std::env::var_os("HOME").map(|home| PathBuf::from(home).join("Music"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn samples_have_24_bits() {
        for (sample, expected) in [
            (0.0, [0, 0, 0]),
            (1.0, [0xFF, 0xFF, 0x7F]),
            (-1.0, [0, 0, 0x80]),
            (2.0, [0xFF, 0xFF, 0x7F]),
            (-0.5, [0, 0, 0xC0]),
            (1.0 / 8_388_608.0, [1, 0, 0]),
            (-1.0 / 8_388_608.0, [0xFF, 0xFF, 0xFF]),
        ] {
            assert_eq!(to_24_bits(sample), expected, "{sample}");
        }
    }

    #[test]
    fn the_largest_file_can_be_described() {
        let bytes = u32::MAX - HEADER_BYTES;
        let header = header(48_000, bytes);
        assert_eq!(header[4..8], (u32::MAX - 8).to_le_bytes());
        assert_eq!(header[28..32], 288_000_u32.to_le_bytes());
        assert_eq!(header[40..], bytes.to_le_bytes());
    }

    #[test]
    fn a_file_that_exists_is_left_alone() {
        let folder = std::env::temp_dir().join(format!("looped-recorder-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let (disk, path) = (SystemDisk::new(folder.clone()), folder.join("mix.wav"));
        std::fs::write(&path, "a recording").unwrap();
        let error = disk.create(&path).err().map(|error| error.kind());
        let left = std::fs::read(&path).unwrap();
        std::fs::remove_dir_all(&folder).unwrap();
        assert_eq!(error, Some(ErrorKind::AlreadyExists));
        assert_eq!(left, b"a recording");
    }

    #[cfg(windows)]
    #[test]
    fn the_system_knows_folder_and_time() {
        let disk = SystemDisk::of_this_computer();
        assert!(disk.folder().is_absolute() && disk.folder().ends_with("looped"));
        let now = disk.now();
        let shape: String = now
            .chars()
            .map(|c| if c.is_ascii_digit() { '0' } else { c })
            .collect();
        assert_eq!(shape, "0000-00-00 00.00.00");
    }
}
