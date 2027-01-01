//! The mixer without a sound output: run in real time all the same, the samples thrown away, so the game neither waits
//! forever on a voice or a sound effect nor runs out of room for new sounds (kira frees the finished ones as it mixes).

use std::time::{Duration, Instant};

use kira::manager::backend::Renderer;

/// The mixer's until there is an output
pub const SAMPLE_RATE: u32 = 48_000;
/// Between two calls of [`run`]
pub const STEP: Duration = Duration::from_millis(10);
/// The most mixed at once
const MOST: Duration = Duration::from_secs(1);

/// As an output would: the frames due from `mixed` to `now`, in one chunk. Moves `mixed` on
pub fn run(renderer: &mut Renderer, sample_rate: u32, mixed: &mut Instant, now: Instant) {
    // after a long stop (Android freezes apps in the background) only the end of it, not a burst
    if now.duration_since(*mixed) > MOST {
        *mixed = now - MOST;
    }
    let sample_rate = sample_rate as f64;
    let frames = (now.duration_since(*mixed).as_secs_f64() * sample_rate) as u32;
    if frames == 0 {
        return;
    }
    renderer.on_start_processing();
    for _ in 0..frames {
        let _ = renderer.process();
    }
    *mixed += Duration::from_secs_f64(frames as f64 / sample_rate);
}
