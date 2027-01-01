use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Instant,
};

use kira::{
    manager::{
        AudioManagerSettings,
        backend::{
            Backend, Renderer,
            cpal::{self, CpalBackend},
        },
    },
    sound::SoundData,
};
use parking_lot::Mutex;

use crate::silent;

pub struct AudioManager {
    manager: Mutex<kira::manager::AudioManager<OutputBackend>>,
}

impl AudioManager {
    #[allow(clippy::new_without_default)]
    pub fn new() -> Self {
        let manager = kira::manager::AudioManager::new(AudioManagerSettings::default())
            .expect("Failed to create kira audio manager");

        Self {
            manager: Mutex::new(manager),
        }
    }

    pub fn play<S: SoundData>(&self, data: S) -> S::Handle
    where
        S::Error: std::fmt::Debug,
    {
        let mut manager = self.manager.lock();

        manager.play(data).expect("Failed to start playing audio")
    }

    /// Silences all sound, or brings it back (the app is in the background on Android). shortcut: kira 0.9 cannot
    /// pause its output, so the sounds go on silently meanwhile; pause the stream if a newer kira allows it
    pub fn set_muted(&self, muted: bool) {
        let volume = if muted { 0.0 } else { 1.0 };
        self.manager
            .lock()
            .main_track()
            .set_volume(volume, kira::tween::Tween::default());
    }

    pub fn kira_manager(&self) -> &Mutex<kira::manager::AudioManager<OutputBackend>> {
        &self.manager
    }
}

/// The system's sound output through cpal; or, when it has none (no device, or ALSA that reaches neither PulseAudio
/// nor PipeWire), a silent one that still runs the sounds in real time, so the game neither stops at the start nor
/// waits forever on a voice or a sound effect
pub enum OutputBackend {
    Cpal(CpalBackend),
    /// iOS: one that can be paused (`ios_output.rs`)
    #[cfg(target_os = "ios")]
    Ios(crate::ios_output::Output),
    /// Android: one that opens again when the output changes, and is silent without one (`android_output.rs`)
    #[cfg(target_os = "android")]
    Android(crate::android_output::Output),
    Silent {
        sample_rate: u32,
        stop: Arc<AtomicBool>,
    },
}

impl Backend for OutputBackend {
    type Settings = ();
    type Error = cpal::Error;

    fn setup((): ()) -> Result<(Self, u32), Self::Error> {
        #[cfg(target_os = "ios")]
        if let Some((output, sample_rate)) = crate::ios_output::Output::setup() {
            return Ok((Self::Ios(output), sample_rate));
        }
        // never kira's cpal backend, which aborts the game when the output goes
        #[cfg(target_os = "android")]
        {
            let (output, sample_rate) =
                crate::android_output::Output::setup(::cpal::default_host());
            Ok((Self::Android(output), sample_rate))
        }
        #[cfg(not(target_os = "android"))]
        match CpalBackend::setup(Default::default()) {
            Ok((backend, sample_rate)) => Ok((Self::Cpal(backend), sample_rate)),
            Err(e) => {
                tracing::warn!("No sound output ({e}); the game plays silently");
                let stop = Arc::new(AtomicBool::new(false));
                let silent = Self::Silent {
                    sample_rate: silent::SAMPLE_RATE,
                    stop,
                };
                Ok((silent, silent::SAMPLE_RATE))
            }
        }
    }

    fn start(&mut self, mut renderer: Renderer) -> Result<(), Self::Error> {
        match self {
            Self::Cpal(backend) => backend.start(renderer),
            #[cfg(target_os = "ios")]
            Self::Ios(output) => {
                output.start(renderer);
                Ok(())
            }
            #[cfg(target_os = "android")]
            Self::Android(output) => {
                output.start(renderer);
                Ok(())
            }
            Self::Silent { sample_rate, stop } => {
                let (sample_rate, stop) = (*sample_rate, stop.clone());
                std::thread::Builder::new()
                    .name("silent-audio".to_string())
                    .spawn(move || {
                        let mut mixed = Instant::now();
                        while !stop.load(Ordering::Relaxed) {
                            silent::run(&mut renderer, sample_rate, &mut mixed, Instant::now());
                            std::thread::sleep(silent::STEP);
                        }
                    })
                    .expect("could not start the silent audio thread");
                Ok(())
            }
        }
    }
}

impl Drop for OutputBackend {
    fn drop(&mut self) {
        if let Self::Silent { stop, .. } = self {
            stop.store(true, Ordering::Relaxed);
        }
    }
}
