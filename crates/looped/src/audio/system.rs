//! The system's sound cards, through cpal.

use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

use anyhow::{Context, Result, ensure};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{BufferSize, ErrorKind, SampleFormat, StreamConfig};

use super::{Backend, Device, Events, Format, Renderer, Stream, StreamError};

pub struct SystemAudio;

struct SystemStream {
    _stream: cpal::Stream,
}

impl Stream for SystemStream {}

fn find(device: &Device) -> Result<cpal::Device> {
    let id = device.id.parse().context("invalid device id")?;
    cpal::default_host()
        .device_by_id(&id)
        .context("the device is no longer available")
}

impl Backend for SystemAudio {
    fn devices(&self) -> Result<Vec<Device>> {
        let host = cpal::default_host();
        let default_id = host.default_output_device().and_then(|d| d.id().ok());
        let devices = host
            .output_devices()
            .context("cannot list audio devices")?
            // Without an id a device cannot be opened again.
            .filter_map(|device| {
                let id = device.id().ok()?;
                Some(Device {
                    is_default: default_id.as_ref() == Some(&id),
                    id: id.to_string(),
                    name: device
                        .description()
                        .map_or_else(|_| "Unknown device".into(), |d| d.name().to_owned()),
                })
            })
            .collect();
        Ok(devices)
    }

    fn look(&self) -> Receiver<Result<Vec<Device>>> {
        let (sender, answer) = channel();
        std::thread::spawn(move || {
            let _ = sender.send(SystemAudio.devices());
        });
        answer
    }

    fn format(&self, device: &Device) -> Result<Format> {
        let config = find(device)?
            .default_output_config()
            .context("cannot read the device format")?;
        ensure!(
            config.sample_format() == SampleFormat::F32,
            "unsupported sample format {}",
            config.sample_format()
        );
        Ok(Format {
            sample_rate: config.sample_rate(),
            channels: usize::from(config.channels()),
        })
    }

    fn start(
        &self,
        device: &Device,
        format: Format,
        mut renderer: Renderer,
        events: Events,
    ) -> Result<Box<dyn Stream>> {
        let config = StreamConfig {
            channels: format.channels.try_into()?,
            sample_rate: format.sample_rate,
            buffer_size: BufferSize::Default,
        };
        let mut buffer = DeviceBuffer::new(format.sample_rate);
        let error_events = events.clone();
        let stream = find(device)?
            .build_output_stream(
                config,
                move |samples: &mut [f32], _: &cpal::OutputCallbackInfo| {
                    let start = Instant::now();
                    let time_left = buffer.time_left(samples.len() / format.channels);
                    renderer.render(samples);
                    if time_left.is_some_and(|left| start.elapsed() >= left) {
                        events.dropout();
                    }
                },
                move |error| {
                    error_events.error(StreamError {
                        message: error.to_string(),
                        fatal: is_fatal(error.kind()),
                    });
                },
                None,
            )
            .context("cannot open the device")?;
        stream.play().context("cannot start the device")?;
        Ok(Box::new(SystemStream { _stream: stream }))
    }
}

fn is_fatal(kind: ErrorKind) -> bool {
    !matches!(
        kind,
        ErrorKind::DeviceChanged | ErrorKind::RealtimeDenied | ErrorKind::Xrun
    )
}

/// Tells how much audio the device still has, to detect interruptions: cpal does not
/// report them for WASAPI output.
///
/// WASAPI asks for as much audio as fits in its buffer. The first request finds it
/// empty, so it reveals the full size; what later requests leave out is still queued.
/// Other backends may ask for a fixed size every time, so this only runs on Windows.
struct DeviceBuffer {
    sample_rate: u32,
    capacity: Option<usize>,
}

impl DeviceBuffer {
    fn new(sample_rate: u32) -> Self {
        Self {
            sample_rate,
            capacity: None,
        }
    }

    /// Time within which the requested frames must be ready. Zero if it is already late.
    fn time_left(&mut self, requested: usize) -> Option<Duration> {
        let Some(capacity) = self.capacity else {
            self.capacity = Some(requested);
            return None;
        };
        let queued = capacity.saturating_sub(requested);
        cfg!(windows).then(|| Duration::from_secs_f64(queued as f64 / f64::from(self.sample_rate)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[cfg(windows)]
    fn time_left_is_what_the_device_has_queued() {
        let mut buffer = DeviceBuffer::new(1_000);
        let time_left = [100, 40, 100, 120].map(|frames| buffer.time_left(frames));
        assert_eq!(
            time_left,
            [None, Some(60), Some(0), Some(0)].map(|ms| ms.map(Duration::from_millis))
        );
    }

    #[test]
    fn only_errors_that_stop_the_audio_are_fatal() {
        assert!(is_fatal(ErrorKind::DeviceNotAvailable));
        assert!(is_fatal(ErrorKind::StreamInvalidated));
        assert!(!is_fatal(ErrorKind::Xrun));
        assert!(!is_fatal(ErrorKind::RealtimeDenied));
    }
}
