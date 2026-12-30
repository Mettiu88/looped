//! The covers inside the files, read in the background only for the tracks in sight.
//! See `docs/technical/library.md`.

use std::collections::HashMap;
use std::io::Cursor;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Condvar, Mutex, PoisonError};

use eframe::egui::{self, ColorImage, TextureHandle, TextureId, TextureOptions};
use image::{ImageFormat, ImageReader, Limits, imageops};

use crate::desktop::lower_priority;
use crate::loader::read_cover;

const READERS: usize = 2;
/// Of a side of the picture in the file, in pixels. Beyond it nobody would see a difference.
const LARGEST: u32 = 8_000;
/// How many are given to the graphics card at each redraw, at most.
const AT_ONCE: usize = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Size {
    /// For the rows of the list and the decks.
    Small,
    /// For the panel of the track.
    Large,
}

impl Size {
    /// Of a side, in pixels.
    fn pixels(self) -> u32 {
        match self {
            Self::Small => 64,
            Self::Large => 480,
        }
    }

    /// How many are kept in memory: about 6 MB for each size.
    fn most(self) -> usize {
        match self {
            Self::Small => 400,
            Self::Large => 6,
        }
    }
}

/// A cover to be read. The key is that of the path.
#[derive(Clone, PartialEq)]
struct Wanted {
    key: String,
    path: PathBuf,
    size: Size,
}

#[derive(Default)]
struct Queue {
    /// Those in sight now. What went out of sight is not read any more.
    wanted: Vec<Wanted>,
    /// Those that somebody has taken, until the window has the result.
    taken: Vec<Wanted>,
    is_closed: bool,
}

/// Shared with the threads that read.
#[derive(Default)]
struct Shared {
    queue: Mutex<Queue>,
    changed: Condvar,
}

struct Known {
    /// None if the file has no cover that can be read.
    texture: Option<TextureHandle>,
    /// When it was last drawn, in redraws.
    used: u64,
}

pub struct Covers {
    shared: Arc<Shared>,
    results: Receiver<(Wanted, Option<ColorImage>)>,
    /// By size, and then by the key of the path.
    known: [HashMap<String, Known>; 2],
    /// Asked for since the last redraw.
    missing: Vec<Wanted>,
    redraws: u64,
    is_reading: bool,
}

impl Default for Covers {
    fn default() -> Self {
        let shared = Arc::new(Shared::default());
        let (sender, results) = channel();
        for _ in 0..READERS {
            let (shared, sender) = (shared.clone(), sender.clone());
            std::thread::spawn(move || read_all(&shared, &sender));
        }
        Self {
            shared,
            results,
            known: Default::default(),
            missing: Vec::new(),
            redraws: 0,
            is_reading: false,
        }
    }
}

impl Drop for Covers {
    fn drop(&mut self) {
        let mut queue = self.shared.queue.lock();
        queue
            .as_mut()
            .unwrap_or_else(|error| error.get_mut())
            .is_closed = true;
        drop(queue);
        self.shared.changed.notify_all();
    }
}

impl Covers {
    /// None if there is none, or if it has not been read yet: from now on it will be.
    pub fn get(&mut self, key: &str, path: &Path, size: Size) -> Option<TextureId> {
        if let Some(known) = self.known[size as usize].get_mut(key) {
            known.used = self.redraws;
            return known.texture.as_ref().map(TextureHandle::id);
        }
        self.missing.push(Wanted {
            key: key.into(),
            path: path.into(),
            size,
        });
        None
    }

    /// Whether some of those in sight are still to come.
    pub fn is_reading(&self) -> bool {
        self.is_reading
    }

    /// The files may have changed.
    pub fn forget(&mut self) {
        self.known = Default::default();
    }

    /// Before every redraw: takes what was read, and asks for what was missing in the last one.
    pub fn update(&mut self, context: &egui::Context) {
        self.redraws += 1;
        let results: Vec<_> = self.results.try_iter().take(AT_ONCE).collect();
        let mut wanted = std::mem::take(&mut self.missing);
        let queue = self.shared.queue.lock();
        let mut queue = queue.unwrap_or_else(PoisonError::into_inner);
        for (read, _) in &results {
            queue.taken.retain(|taken| taken != read);
        }
        wanted.retain(|wanted| {
            let is_read = results.iter().any(|(read, _)| read == wanted);
            !is_read && !queue.taken.contains(wanted)
        });
        wanted.dedup();
        self.is_reading = !wanted.is_empty() || !queue.taken.is_empty();
        let is_new = !wanted.is_empty();
        queue.wanted = wanted;
        drop(queue);
        if is_new {
            self.shared.changed.notify_all();
        }
        for (Wanted { key, size, .. }, picture) in results {
            let texture = picture.map(|picture| {
                context.load_texture(format!("cover {key}"), picture, TextureOptions::LINEAR)
            });
            let used = self.redraws;
            self.known[size as usize].insert(key, Known { texture, used });
            self.make_room(size);
        }
    }

    /// Lets go those that were drawn the longest ago.
    fn make_room(&mut self, size: Size) {
        let known = &mut self.known[size as usize];
        if known.len() <= size.most() {
            return;
        }
        let mut used: Vec<_> = known.values().map(|known| known.used).collect();
        used.sort_unstable();
        // Half of them, so as not to do it again at every one. Never what is in sight.
        let limit = used[used.len() / 2].min(self.redraws.saturating_sub(2));
        known.retain(|_, known| known.used >= limit);
    }
}

fn read_all(shared: &Shared, sender: &Sender<(Wanted, Option<ColorImage>)>) {
    lower_priority();
    loop {
        let queue = shared.queue.lock();
        let mut queue = queue.unwrap_or_else(PoisonError::into_inner);
        let wanted = loop {
            if queue.is_closed {
                return;
            }
            if !queue.wanted.is_empty() {
                break queue.wanted.remove(0);
            }
            let changed = shared.changed.wait(queue);
            queue = changed.unwrap_or_else(PoisonError::into_inner);
        };
        queue.taken.push(wanted.clone());
        drop(queue);
        // A strange file must not take away the covers of all the others.
        let picture = catch_unwind(AssertUnwindSafe(|| {
            let cover = read_cover(&wanted.path).ok()??;
            decode(&cover, wanted.size.pixels())
        }));
        if sender.send((wanted, picture.unwrap_or(None))).is_err() {
            return;
        }
    }
}

/// The square in the middle, with sides of `pixels` at most. None if it cannot be read.
fn decode(cover: &[u8], pixels: u32) -> Option<ColorImage> {
    let mut reader = ImageReader::new(Cursor::new(cover))
        .with_guessed_format()
        .ok()?;
    if !matches!(reader.format(), Some(ImageFormat::Jpeg | ImageFormat::Png)) {
        return None;
    }
    let mut limits = Limits::default();
    (limits.max_image_width, limits.max_image_height) = (Some(LARGEST), Some(LARGEST));
    reader.limits(limits);
    let picture = reader.decode().ok()?;
    let (width, height) = (picture.width(), picture.height());
    let side = width.min(height);
    if side == 0 {
        return None;
    }
    let square = picture.crop_imm((width - side) / 2, (height - side) / 2, side, side);
    let pixels = pixels.min(side);
    let small = imageops::thumbnail(&square.to_rgba8(), pixels, pixels);
    let size = [pixels as usize; 2];
    Some(ColorImage::from_rgba_unmultiplied(size, small.as_raw()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::Color32;
    use image::{DynamicImage, Rgb, RgbImage};

    fn file(width: u32, height: u32, format: ImageFormat) -> Vec<u8> {
        // Red, with green on the two sides that are cut away.
        let picture = RgbImage::from_fn(width, height, |x, _| {
            let is_side = x < (width - height) / 2 || x >= (width + height) / 2;
            Rgb(if is_side { [0, 255, 0] } else { [255, 0, 0] })
        });
        let mut bytes = Cursor::new(Vec::new());
        let picture = DynamicImage::from(picture);
        picture.write_to(&mut bytes, format).unwrap();
        bytes.into_inner()
    }

    #[test]
    fn covers_become_small_squares() {
        for format in [ImageFormat::Png, ImageFormat::Jpeg] {
            let picture = decode(&file(320, 160, format), 64).unwrap();
            assert_eq!(picture.resolution(), [64, 64]);
            let centre: Color32 = picture[(32, 32)];
            assert!(centre.r() > 240 && centre.g() < 15, "{centre:?}");
            // One that is already small does not grow.
            let picture = decode(&file(20, 10, format), 64).unwrap();
            assert_eq!(picture.resolution(), [10, 10]);
        }
    }

    #[test]
    fn what_is_not_a_cover_is_left_out() {
        let png = file(320, 160, ImageFormat::Png);
        for cover in [
            &b""[..],
            b"not a picture",
            &png[..png.len() / 2],
            b"\xFF\xD8\xFF",
        ] {
            assert!(decode(cover, 64).is_none());
        }
        assert!(decode(&file(LARGEST + 1, 1, ImageFormat::Png), 64).is_none());
    }
}
