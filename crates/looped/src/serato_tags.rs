//! Hot cues and loops that Serato writes inside MP3 files. They are only read. The format is
//! described in `docs/technical/serato-files.md`.

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

use anyhow::{Context, Result, ensure};

use crate::points::{Kind, Point, Points, SLOTS};

/// Enough for any cover picture before the data of Serato.
const LONGEST_TAG: usize = 32 << 20;
const MARKERS: &[u8] = b"Serato Markers2\0";

/// Empty if there are none, or if they make no sense. `trimmed` is the silence at the start of
/// the file that our decoder leaves out and Serato does not, in frames.
pub fn read(path: &Path, sample_rate: u32, trimmed: u32) -> Points {
    let points = read_file(path, sample_rate, trimmed);
    points.unwrap_or_else(|error| {
        tracing::debug!("no cues of Serato in {}: {error:#}", path.display());
        Points::default()
    })
}

fn read_file(path: &Path, sample_rate: u32, trimmed: u32) -> Result<Points> {
    let mut file = File::open(path)?;
    let mut header = [0; 10];
    file.read_exact(&mut header)?;
    ensure!(header.starts_with(b"ID3"), "no tag");
    // Seven bits for each byte.
    let size = header[6..]
        .iter()
        .fold(0, |size, byte| size << 7 | usize::from(byte & 0x7F));
    ensure!(size <= LONGEST_TAG, "tag too long");
    let mut tag = Vec::new();
    (&mut file).take(size as u64).read_to_end(&mut tag)?;
    let start = find(&tag, MARKERS).context("nothing from Serato")? + MARKERS.len();
    // Two bytes with the version, then text up to a zero.
    let text = tag.get(start + 2..).unwrap_or_default();
    let text = text.split(|byte| *byte == 0).next().unwrap_or_default();

    // The first frame of sound may hold only a header: we skip it, Serato counts it.
    let footer = if header[5] & 0x10 != 0 { 10 } else { 0 };
    file.seek(SeekFrom::Start((header.len() + size + footer) as u64))?;
    let mut frame = Vec::new();
    file.take(200).read_to_end(&mut frame)?;
    let is_header = find(&frame, b"Xing").or(find(&frame, b"Info")).is_some();
    let frame_length = if sample_rate >= 32_000 { 1_152 } else { 576 };
    let skipped = trimmed + if is_header { frame_length } else { 0 };
    let shift = f64::from(skipped) / f64::from(sample_rate);
    Ok(parse(&decode_base64(text), shift))
}

fn find(bytes: &[u8], wanted: &[u8]) -> Option<usize> {
    bytes.windows(wanted.len()).position(|part| part == wanted)
}

/// Goes over line ends, and does without the final padding: Serato leaves it out.
fn decode_base64(text: &[u8]) -> Vec<u8> {
    let (mut bytes, mut buffer, mut bits) = (Vec::new(), 0_u32, 0);
    for letter in text {
        let value = match letter {
            b'A'..=b'Z' => letter - b'A',
            b'a'..=b'z' => letter - b'a' + 26,
            b'0'..=b'9' => letter - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => continue,
        };
        buffer = buffer << 6 | u32::from(value);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            bytes.push((buffer >> bits) as u8);
        }
    }
    bytes
}

/// A list of entries: a name up to a zero, a length in four bytes, and as many bytes. Stops at
/// the first one that makes no sense.
fn parse(bytes: &[u8], shift: f64) -> Points {
    let mut points = Points::default();
    let mut rest = bytes.get(2..).unwrap_or_default();
    while let Some(end) = rest
        .iter()
        .position(|byte| *byte == 0)
        .filter(|end| *end > 0)
    {
        let (name, after) = rest.split_at(end);
        let Some((length, after)) = after[1..].split_first_chunk() else {
            break;
        };
        let Some((data, after)) = after.split_at_checked(u32::from_be_bytes(*length) as usize)
        else {
            break;
        };
        rest = after;
        let kind = match name {
            b"CUE" => Kind::HotCue,
            b"LOOP" => Kind::Loop,
            _ => continue,
        };
        if let Some((slot, point)) = point(kind, data, shift) {
            *points.slot(kind, slot) = Some(point);
        }
    }
    points
}

fn point(kind: Kind, data: &[u8], shift: f64) -> Option<(usize, Point)> {
    let slot = usize::from(*data.get(1)?);
    let seconds = |at: usize| {
        let milliseconds = u32::from_be_bytes(data.get(at..at + 4)?.try_into().ok()?);
        Some((f64::from(milliseconds) / 1_000.0 - shift).max(0.0))
    };
    let (end, colour, name) = match kind {
        Kind::HotCue => (None, 7, 12),
        Kind::Loop => (Some(seconds(6)?), 15, 20),
    };
    let start = seconds(2)?;
    let name = data.get(name..)?.split(|byte| *byte == 0).next()?;
    let makes_sense = slot < SLOTS && end.is_none_or(|end| end > start);
    makes_sense.then_some((
        slot,
        Point {
            start,
            end,
            name: String::from_utf8_lossy(name).into_owned(),
            colour: data.get(colour..colour + 3)?.try_into().ok()?,
        },
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_goes_without_padding_and_over_line_ends() {
        assert_eq!(decode_base64(b"bG9v\ncGVk"), b"looped");
        assert_eq!(decode_base64(b"bG9vcGU"), b"loope");
        assert_eq!(decode_base64(b""), b"");
    }

    /// Recorded from a file prepared with Serato.
    const LOOP: [u8; 21] = [
        0, 0, 0, 0, 0x31, 0x13, 0, 0, 0x38, 0x54, 0xFF, 0xFF, 0xFF, 0xFF, 0, 0x27, 0xAA, 0xE1, 0,
        0, 0,
    ];

    fn entry(name: &[u8], data: &[u8]) -> Vec<u8> {
        let length = (data.len() as u32).to_be_bytes();
        [name, &[0], &length, data].concat()
    }

    #[test]
    fn entries_become_points() {
        let cue = [
            &[0, 3, 0, 0, 0x03, 0xE8, 0, 0xCC, 0x88, 0, 0, 0][..],
            "Voce è\0".as_bytes(),
        ]
        .concat();
        let bytes = [
            vec![1, 1],
            entry(b"COLOR", &[0; 4]),
            entry(b"CUE", &cue),
            entry(b"LOOP", &LOOP),
            vec![0],
        ]
        .concat();
        let points = parse(&bytes, 0.05);
        let cue = points.get(Kind::HotCue, 3).unwrap();
        assert!((cue.start - 0.95).abs() < 1e-9);
        assert_eq!((cue.name.as_str(), cue.colour), ("Voce è", [0xCC, 0x88, 0]));
        let saved = points.get(Kind::Loop, 0).unwrap();
        assert!((saved.start - 12.513).abs() < 1e-3 && saved.colour == [0x27, 0xAA, 0xE1]);
        assert!((saved.end.unwrap() - 14.37).abs() < 1e-3);
        assert_eq!(points.all(Kind::HotCue).count(), 1);
    }

    #[test]
    fn damaged_data_is_never_trusted() {
        let good = [vec![1, 1], entry(b"LOOP", &LOOP), entry(b"CUE", &[0; 13])].concat();
        for length in 0..good.len() {
            parse(&good[..length], 0.0);
        }
        for index in 0..good.len() {
            for value in [0, 1, 9, 0x7F, 0xFF] {
                let mut damaged = good.clone();
                damaged[index] = value;
                parse(&damaged, 0.0);
            }
        }
        // A ninth cue, and a loop that ends before it begins.
        let mut backwards = LOOP;
        backwards[6..10].fill(0);
        for wrong in [
            entry(b"CUE", &[0, 8, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]),
            entry(b"LOOP", &backwards),
        ] {
            assert_eq!(parse(&[vec![1, 1], wrong].concat(), 0.0), Points::default());
        }
    }
}
