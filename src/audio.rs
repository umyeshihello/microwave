use std::{
    io::Cursor,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
};

use rodio::{Decoder, DeviceSinkBuilder, MixerDeviceSink};

const MUTED: &[u8] = include_bytes!("../res/mute.wav");
const UNMUTED: &[u8] = include_bytes!("../res/unmute.wav");

/// Plays the mute/unmute sounds on the default output.
pub struct Audio {
    sink: Option<MixerDeviceSink>,
    failed: Arc<AtomicBool>,
}

impl Audio {
    pub fn new() -> Self {
        let failed = Arc::new(AtomicBool::new(false));

        Self {
            sink: open(failed.clone()),
            failed,
        }
    }

    pub fn play(&mut self, muted: bool) {
        // The output can disappear, e.g. when the headset is unplugged
        if self.sink.is_none() || self.failed.load(Ordering::Relaxed) {
            *self = Self::new();
        }

        let sound = if muted { MUTED } else { UNMUTED };

        if let (Some(sink), Ok(source)) = (&self.sink, Decoder::new(Cursor::new(sound))) {
            sink.mixer().add(source);
        }
    }
}

fn open(failed: Arc<AtomicBool>) -> Option<MixerDeviceSink> {
    let mut sink = DeviceSinkBuilder::from_default_device()
        .ok()?
        .with_error_callback(move |_| failed.store(true, Ordering::Relaxed))
        .open_stream()
        .ok()?;

    sink.log_on_drop(false);

    Some(sink)
}
