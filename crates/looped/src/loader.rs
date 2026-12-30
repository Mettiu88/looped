//! Reads an audio file into memory, in the background.

use std::fs::File;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::mpsc::{Receiver, TryRecvError, channel};

use crate::library::{FileInfo, year};
use crate::loudness;
use crate::points::Points;
use crate::serato_tags;
use crate::sounds::Sound;
use crate::waveform::Waveform;
use anyhow::{Context, Result, anyhow, bail, ensure};
use looped_engine::Track;
use symphonia::core::codecs::audio::AudioDecoderOptions;
use symphonia::core::errors::Error;
use symphonia::core::formats::probe::Hint;
use symphonia::core::formats::{FormatOptions, FormatReader, TrackType};
use symphonia::core::io::{MediaSource, MediaSourceStream};
use symphonia::core::meta::{
    MetadataOptions, RawValue, StandardTag, StandardVisualKey, Tag, Visual,
};

pub const EXTENSIONS: [&str; 6] = ["mp3", "wav", "aiff", "aif", "flac", "m4a"];

/// The whole track stays in memory. In seconds.
pub const LONGEST_TRACK: u64 = 30 * 60;

pub struct LoadedTrack {
    pub path: PathBuf,
    pub audio: Arc<Track>,
    pub waveform: Waveform,
    /// What brings it to the loudness of every other track, in decibels.
    pub correction: f32,
    /// The file name, if the file does not say.
    pub title: String,
    pub artist: Option<String>,
    /// Saved by Serato inside the file.
    pub serato: Points,
}

/// What a file says about itself.
#[derive(Default)]
pub struct Tags {
    pub title: Option<String>,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub genre: Option<String>,
}

/// A file being loaded. Dropping it cancels the work.
pub struct Loading {
    /// File name.
    pub name: String,
    result: Receiver<Result<LoadedTrack>>,
    cancelled: Arc<AtomicBool>,
}

impl Loading {
    /// Refuses files that last more than `longest` seconds.
    pub fn start(path: PathBuf, longest: u64) -> Self {
        let name = file_name(&path);
        Self::run(name, move |cancelled| load(&path, longest, cancelled))
    }

    /// One of the sounds that come with looped.
    pub fn ready_made(sound: Sound) -> Self {
        Self::run(sound.name.into(), move |_| {
            Ok(LoadedTrack {
                path: sound.path(),
                audio: Arc::new(sound.track()?),
                waveform: Waveform::new(&[], 1),
                correction: 0.0,
                title: sound.name.into(),
                artist: None,
                serato: Points::default(),
            })
        })
    }

    fn run(
        name: String,
        work: impl FnOnce(&AtomicBool) -> Result<LoadedTrack> + Send + 'static,
    ) -> Self {
        let (sender, result) = channel();
        let cancelled = Arc::new(AtomicBool::new(false));
        std::thread::spawn({
            let cancelled = cancelled.clone();
            move || {
                let _ = sender.send(work(&cancelled));
            }
        });
        Self {
            name,
            result,
            cancelled,
        }
    }

    /// None until it is finished. The result is given once.
    pub fn result(&self) -> Option<Result<LoadedTrack>> {
        match self.result.try_recv() {
            Ok(result) => Some(result),
            Err(TryRecvError::Empty) => None,
            // The thread is gone without an answer: the decoder panicked.
            Err(TryRecvError::Disconnected) => Some(Err(anyhow!("the file cannot be decoded"))),
        }
    }
}

impl Drop for Loading {
    fn drop(&mut self) {
        self.cancelled.store(true, Relaxed);
    }
}

pub fn file_name(path: &Path) -> String {
    let name = path.file_name().unwrap_or(path.as_os_str());
    name.to_string_lossy().into_owned()
}

fn extension(path: &Path) -> String {
    let extension = path.extension().unwrap_or_default();
    extension.to_string_lossy().to_lowercase()
}

/// Whether it is worth trying to load a file, from its name.
pub fn is_supported(path: &Path) -> bool {
    EXTENSIONS.contains(&extension(path).as_str())
}

/// Reads the tags only.
pub fn read_tags(path: &Path) -> Result<Tags> {
    Ok(tags(open(path)?.as_mut()))
}

/// What can be known of a file without decoding it, besides its tags.
pub fn read_details(path: &Path) -> Result<FileInfo> {
    let mut format = open(path)?;
    let seconds = format.default_track(TrackType::Audio).and_then(|track| {
        let (base, duration) = (track.time_base?, track.duration?);
        let ticks = duration.get() as f64;
        Some(ticks * f64::from(base.numer.get()) / f64::from(base.denom.get()))
    });
    let mut info = FileInfo {
        seconds: seconds.filter(|seconds| *seconds > 0.0),
        ..Default::default()
    };
    let mut metadata = format.metadata();
    let Some(revision) = metadata.skip_to_latest() else {
        return Ok(info);
    };
    // The year of the recording matters more than that of this release.
    let mut released = None;
    for tag in &revision.media.tags {
        match &tag.std {
            Some(StandardTag::RecordingYear(value)) => info.year = year(&value.to_string()),
            Some(StandardTag::RecordingDate(value)) => info.year = year(value).or(info.year),
            Some(StandardTag::ReleaseYear(value)) => released = year(&value.to_string()),
            Some(StandardTag::ReleaseDate(value)) => released = year(value).or(released),
            Some(StandardTag::Comment(value)) if is_for_people(tag) && info.comment.is_empty() => {
                info.comment = clean(value).unwrap_or_default();
            }
            _ => {}
        }
    }
    info.year = info.year.or(released);
    Ok(info)
}

/// iTunes writes numbers of its own as comments, with a name that says so.
fn is_for_people(comment: &Tag) -> bool {
    let fields = comment.raw.sub_fields.iter().flatten();
    let mut names = fields.filter_map(|field| match &field.value {
        RawValue::String(name) => Some(name),
        _ => None,
    });
    !names.any(|name| name.starts_with("iTun"))
}

/// The picture inside a file, as it is written there. None if there is none.
pub fn read_cover(path: &Path) -> Result<Option<Box<[u8]>>> {
    let mut format = open(path)?;
    let mut metadata = format.metadata();
    let Some(revision) = metadata.skip_to_latest() else {
        return Ok(None);
    };
    let visuals = &revision.media.visuals;
    let is_front = |visual: &&Visual| visual.usage == Some(StandardVisualKey::FrontCover);
    let cover = visuals.iter().find(is_front).or(visuals.first());
    Ok(cover.map(|cover| cover.data.clone()))
}

fn open(path: &Path) -> Result<Box<dyn FormatReader>> {
    ensure!(is_supported(path), "this type of file is not supported");
    let file = File::open(path).context("the file cannot be opened")?;
    probe(Box::new(file), &extension(path))
}

fn probe(file: Box<dyn MediaSource>, extension: &str) -> Result<Box<dyn FormatReader>> {
    let mut hint = Hint::new();
    hint.with_extension(extension);
    symphonia::default::get_probe()
        .probe(
            &hint,
            MediaSourceStream::new(file, Default::default()),
            FormatOptions::default(),
            MetadataOptions::default(),
        )
        .context("no audio was recognised in the file")
}

/// Only the sound.
pub fn decode_file(path: &Path, cancelled: &AtomicBool) -> Result<Track> {
    let (frames, sample_rate) = decode(open(path)?.as_mut(), LONGEST_TRACK, cancelled)?;
    Ok(Track::new(frames, sample_rate))
}

/// Of an MP3 that is part of the program: its frames and their rate.
pub fn decode_recording(
    file: &'static [u8],
    cancelled: &AtomicBool,
) -> Result<(Vec<[f32; 2]>, u32)> {
    let mut format = probe(Box::new(std::io::Cursor::new(file)), "mp3")?;
    decode(format.as_mut(), LONGEST_TRACK, cancelled)
}

fn load(path: &Path, longest: u64, cancelled: &AtomicBool) -> Result<LoadedTrack> {
    let mut format = open(path)?;
    let trimmed = format.default_track(TrackType::Audio);
    let trimmed = trimmed.and_then(|track| track.delay).unwrap_or(0);
    let (frames, sample_rate) = decode(format.as_mut(), longest, cancelled)?;
    let tags = tags(format.as_mut());
    Ok(LoadedTrack {
        path: path.into(),
        serato: serato_tags::read(path, sample_rate, trimmed),
        waveform: Waveform::new(&frames, sample_rate),
        correction: loudness::correction(&frames, sample_rate),
        audio: Arc::new(Track::new(frames, sample_rate)),
        title: tags.title.unwrap_or_else(|| file_name(path)),
        artist: tags.artist,
    })
}

/// The frames of the whole file, and their rate.
fn decode(
    format: &mut dyn FormatReader,
    longest: u64,
    cancelled: &AtomicBool,
) -> Result<(Vec<[f32; 2]>, u32)> {
    let track = format
        .default_track(TrackType::Audio)
        .context("the file contains no audio")?;
    let track_id = track.id;
    let parameters = track
        .codec_params
        .as_ref()
        .and_then(|parameters| parameters.audio())
        .context("the audio format is unknown")?;
    // Trust the declared length only once it is known to be reasonable.
    let mut expected_frames = 0;
    if let (Some(frames), Some(rate)) = (track.num_frames, parameters.sample_rate) {
        check_length(frames, rate, longest)?;
        expected_frames = frames as usize;
    }
    let mut decoder = symphonia::default::get_codecs()
        .make_audio_decoder(parameters, &AudioDecoderOptions::default())
        .context("the audio format is not supported")?;

    let mut frames: Vec<[f32; 2]> = Vec::with_capacity(expected_frames);
    let mut sample_rate = 0;
    let mut samples: Vec<f32> = Vec::new();
    loop {
        ensure!(!cancelled.load(Relaxed), "cancelled");
        let packet = match format.next_packet() {
            Ok(Some(packet)) => packet,
            Ok(None) => break,
            Err(Error::IoError(error)) if error.kind() == ErrorKind::UnexpectedEof => break,
            // Damaged from here on: keep what was good.
            Err(Error::DecodeError(reason)) if !frames.is_empty() => {
                tracing::warn!("file damaged after {} frames: {reason}", frames.len());
                break;
            }
            Err(error) => return Err(error).context("the file cannot be read"),
        };
        if packet.track_id != track_id {
            continue;
        }
        let decoded = match decoder.decode(&packet) {
            Ok(decoded) => decoded,
            // One damaged packet is a tiny gap, not a reason to refuse the track.
            Err(Error::DecodeError(_)) => continue,
            Err(error) => return Err(error).context("the file cannot be decoded"),
        };
        if decoded.frames() == 0 {
            continue;
        }
        let rate = decoded.spec().rate();
        ensure!(
            sample_rate == 0 || sample_rate == rate,
            "the sample rate changes along the file"
        );
        sample_rate = rate;
        decoded.copy_to_vec_interleaved(&mut samples);
        match decoded.num_planes() {
            1 => frames.extend(samples.iter().map(|sample| [*sample; 2])),
            2 => frames.extend(samples.as_chunks::<2>().0),
            channels => bail!("files with {channels} channels are not supported"),
        }
        check_length(frames.len() as u64, sample_rate, longest)?;
    }
    ensure!(!frames.is_empty(), "the file contains no audio");
    frames.shrink_to_fit();
    Ok((frames, sample_rate))
}

/// `longest` is in seconds.
fn check_length(frames: u64, sample_rate: u32, longest: u64) -> Result<()> {
    if frames <= longest * u64::from(sample_rate) {
        return Ok(());
    }
    if longest < 60 {
        bail!("it is longer than {longest} seconds");
    }
    bail!("it is longer than {} minutes", longest / 60);
}

fn tags(format: &mut dyn FormatReader) -> Tags {
    let mut tags = Tags::default();
    let mut metadata = format.metadata();
    if let Some(revision) = metadata.skip_to_latest() {
        for tag in &revision.media.tags {
            match &tag.std {
                Some(StandardTag::TrackTitle(value)) => tags.title = clean(value),
                Some(StandardTag::Artist(value)) => tags.artist = clean(value),
                Some(StandardTag::Album(value)) => tags.album = clean(value),
                Some(StandardTag::Genre(value)) => tags.genre = clean(value),
                _ => {}
            }
        }
    }
    tags
}

fn clean(value: &str) -> Option<String> {
    let value = value.trim_matches(|c: char| c.is_whitespace() || c == '\0');
    (!value.is_empty()).then(|| value.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn length_is_limited_whatever_the_rate() {
        let check_length = |frames, rate| check_length(frames, rate, LONGEST_TRACK);
        assert!(check_length(30 * 60 * 44_100, 44_100).is_ok());
        assert!(check_length(30 * 60 * 44_100 + 1, 44_100).is_err());
        assert!(check_length(30 * 60 * 44_100 + 1, 48_000).is_ok());
    }

    #[test]
    fn empty_tags_count_as_missing() {
        assert_eq!(clean("  \0"), None);
        assert_eq!(clean(" Title \0").as_deref(), Some("Title"));
    }

    #[test]
    fn a_cancelled_load_stops() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/tone.mp3");
        assert!(load(Path::new(path), 30, &AtomicBool::new(false)).is_ok());
        let error = load(Path::new(path), 30, &AtomicBool::new(true));
        let error = error.err().unwrap();
        assert_eq!(error.to_string(), "cancelled");
    }
}
