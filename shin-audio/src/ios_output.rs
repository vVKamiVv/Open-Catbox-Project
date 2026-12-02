//! iOS: the sound output, which [`pause_output`] stops and starts again. A running output keeps an app with background
//! audio (`ios/Info.plist`) awake in the background, even when silent, so the game stops it there unless its sound is
//! to play on (`shin/src/app.rs`); the lock screen's play and pause work it too (`shin/src/ios/now_playing.rs`).
//! Otherwise as kira's cpal backend, whose stream cannot be paused.

use std::sync::{
    Mutex,
    atomic::{AtomicBool, Ordering},
    mpsc,
};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use kira::manager::backend::Renderer;
use tracing::warn;

/// To the output's thread (a cpal stream stays on the thread that made it): `Some(paused)`, or `None` to end
type Control = mpsc::Sender<Option<bool>>;

/// The running game's output
static CONTROL: Mutex<Option<Control>> = Mutex::new(None);
static PAUSED: AtomicBool = AtomicBool::new(false);

/// Stops (or starts again) the game's sound: everything it plays waits meanwhile
pub fn pause_output(paused: bool) {
    PAUSED.store(paused, Ordering::Relaxed);
    if let Some(control) = &*CONTROL.lock().unwrap() {
        let _ = control.send(Some(paused));
    }
}

pub fn output_paused() -> bool {
    PAUSED.load(Ordering::Relaxed)
}

pub struct Output {
    /// Until started
    device: Option<cpal::Device>,
    config: cpal::StreamConfig,
    control: Option<Control>,
}

impl Output {
    /// The system's output and its sample rate; `None` without one
    pub fn setup() -> Option<(Self, u32)> {
        let device = cpal::default_host().default_output_device()?;
        let config = match device.default_output_config() {
            Ok(config) => config.config(),
            Err(e) => {
                warn!("The sound output: {e}");
                return None;
            }
        };
        let sample_rate = config.sample_rate.0;
        let output = Self {
            device: Some(device),
            config,
            control: None,
        };
        Some((output, sample_rate))
    }

    pub fn start(&mut self, mut renderer: Renderer) {
        let device = self.device.take().expect("the sound output started twice");
        let config = self.config.clone();
        let (control, commands) = mpsc::channel();
        *CONTROL.lock().unwrap() = Some(control.clone());
        self.control = Some(control);
        PAUSED.store(false, Ordering::Relaxed);
        std::thread::Builder::new()
            .name("sound-output".to_string())
            .spawn(move || {
                let channels = config.channels as usize;
                let stream = device.build_output_stream(
                    &config,
                    move |data: &mut [f32], _| {
                        renderer.on_start_processing();
                        for frame in data.chunks_exact_mut(channels) {
                            let out = renderer.process();
                            if channels == 1 {
                                frame[0] = (out.left + out.right) / 2.0;
                            } else {
                                frame[0] = out.left;
                                frame[1] = out.right;
                                frame[2..].fill(0.0);
                            }
                        }
                    },
                    |e| warn!("The sound output: {e}"),
                    None,
                );
                let stream = match stream {
                    Ok(stream) => stream,
                    Err(e) => return warn!("No sound output ({e}); the game is silent"),
                };
                if let Err(e) = stream.play() {
                    warn!("Starting the sound output: {e}");
                }
                // until the game's audio goes
                while let Ok(Some(paused)) = commands.recv() {
                    // stopped first: a call stops the unit while cpal still counts it as playing, and its play()
                    // would then do nothing
                    let done = stream.pause().map_err(|e| e.to_string());
                    let done = if paused {
                        done
                    } else {
                        done.and_then(|()| stream.play().map_err(|e| e.to_string()))
                    };
                    if let Err(e) = done {
                        warn!("Pausing or resuming the sound output: {e}");
                    }
                }
            })
            .expect("could not start the sound output's thread");
    }
}

impl Drop for Output {
    fn drop(&mut self) {
        if let Some(control) = &self.control {
            let _ = control.send(None);
        }
    }
}
