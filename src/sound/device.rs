//! Windows and macOS: the sound card, through cpal. Recording from an output device copies what it plays: WASAPI loopback
//! on Windows, a tap of Core Audio on macOS 14.6 or newer.

use super::Sound;
use super::convert::{Converter, Reader, Waiting};
use crate::config::Source;
use crate::i18n::{tr, trf};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{Device, DeviceId, ErrorKind, FromSample, SampleFormat, SizedSample, Stream, StreamConfig};
use std::io::{Error, Read};
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::time::{Duration, Instant};

struct Recording {
    /// Records until it is dropped.
    _stream: Stream,
    reader: Reader,
    source: Source,
    device: Option<DeviceId>,
    checked: Instant,
}

fn device(source: Source) -> Option<Device> {
    let host = cpal::default_host();
    match source {
        Source::Computer => host.default_output_device(),
        Source::Microphone => host.default_input_device(),
    }
}

pub fn open(source: Source, stop: &Arc<AtomicBool>) -> Result<Box<dyn Sound>, String> {
    let failed = |e: cpal::Error| trf("Cannot record sound: {}", &[&e.to_string()]);
    let device = device(source).ok_or_else(|| tr("This computer has no sound device."))?;
    let config = if source == Source::Computer { device.default_output_config() } else { device.default_input_config() }.map_err(failed)?;
    let waiting = Arc::new(Waiting::default());
    let (format, config) = (config.sample_format(), config.config());
    let stream = match format {
        SampleFormat::F32 => record::<f32>(&device, config, &waiting),
        SampleFormat::I16 => record::<i16>(&device, config, &waiting),
        SampleFormat::I32 => record::<i32>(&device, config, &waiting),
        other => return Err(trf("Cannot record sound: {}", &[&other.to_string()])),
    };
    let stream = stream.map_err(failed)?;
    stream.play().map_err(failed)?;
    Ok(Box::new(Recording { _stream: stream, reader: Reader::new(waiting, stop.clone()), source, device: device.id().ok(), checked: Instant::now() }))
}

fn record<T: SizedSample>(device: &Device, config: StreamConfig, waiting: &Arc<Waiting>) -> Result<Stream, cpal::Error>
where
    f32: FromSample<T>,
{
    let mut converter = Converter::new(config.sample_rate as usize, config.channels as usize);
    let (sound, problem) = (waiting.clone(), waiting.clone());
    let mut ready = Vec::new();
    device.build_input_stream(
        config,
        move |data: &[T], _: &_| {
            ready.clear();
            converter.push(data.iter().map(|s| f32::from_sample_(*s)), |s| ready.push(s));
            sound.put(&ready);
        },
        // The first three are only for information.
        move |e| {
            if !matches!(e.kind(), ErrorKind::DeviceChanged | ErrorKind::Xrun | ErrorKind::RealtimeDenied) {
                problem.end(e.to_string());
            }
        },
        None,
    )
}

impl Read for Recording {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        // Headphones were plugged in, for example: the engine starts again with the new device.
        if self.checked.elapsed() > Duration::from_secs(2) {
            self.checked = Instant::now();
            let now = device(self.source).and_then(|d| d.id().ok());
            if now.is_some() && now != self.device {
                return Err(Error::other("another device"));
            }
        }
        self.reader.read(buf)
    }
}

impl Sound for Recording {
    fn late(&self) -> f32 {
        self.reader.waiting.seconds()
    }
}
