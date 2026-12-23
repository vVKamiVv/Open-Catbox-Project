use std::io::{Read, Seek};

use anyhow::{Context, Result};
use glam::{Mat4, Vec4};
use kira::track::TrackId;
use parking_lot::{Mutex, RwLock, RwLockReadGuard, RwLockUpgradableReadGuard};
use shin_audio::{AudioData, AudioManager, AudioSettings};
use shin_core::{
    primitives::{
        exclusive::Exclusive,
        update::{FrameId, UpdateTracker},
    },
    time::{Ticks, Tween},
    vm::command::types::{Pan, Volume},
};
use shin_render::{
    DrawPrimitive, RenderProgramWithArguments, RenderRequestBuilder,
    quad_vertices::build_quad_vertices,
    render_pass::RenderPass,
    shaders::types::{buffer::VertexSource, vertices::PosTexVertex},
};
use tracing::{debug, error, info, trace, warn};

/// At most this many pictures decoded in one game frame (see `update`)
const MAX_DECODES_PER_UPDATE: u32 = 4;

use crate::{
    VideoFrameTexture,
    audio::AacFrameSource,
    h264_decoder::{FrameTiming, H264Decoder, H264DecoderTrait, Nv12Frame},
    mp4::Mp4,
    timer::Timer,
};

struct VideoPlayerInner {
    update_tracker: UpdateTracker,
    // we could use [`Exclusive`] instead of [`Mutex`] here, but `set_volume` will then have to take a lock that is much larger than necessary
    timer: Mutex<Timer>,
    /// `None` when no decoder could start (see [`VideoPlayerHandle::new`])
    video_decoder: Option<Exclusive<H264Decoder>>,
    video_texture: VideoFrameTexture,
    pending_frame: Option<(FrameTiming, Nv12Frame)>,
    /// A frame has reached the texture: after the last one it stays up, as the original shows the movie's last
    /// frame (its linked still) once a movie that does not repeat has ended
    shown: bool,
}

pub struct VideoPlayerHandle {
    inner: RwLock<VideoPlayerInner>,
}

impl VideoPlayerHandle {
    pub fn new<S: Read + Seek + Send + 'static>(
        device: &wgpu::Device,
        audio_manager: &AudioManager,
        mp4: Mp4<S>,
    ) -> Result<VideoPlayerHandle> {
        let time_base = mp4
            .video_track
            .get_mp4_track_info(|track| track.timescale());

        let start = std::time::Instant::now();
        // a system that can't decode it (no decoder, or an ffmpeg that quits at once) skips the movie rather than
        // stopping the game
        let decoder = H264Decoder::new(mp4.video_track).and_then(|mut decoder| {
            let first_frame = decoder.read_frame().context("Reading first frame")?;
            let size = decoder.frame_size().context("Getting H264 frame size")?;
            Ok((decoder, first_frame, size))
        });
        let (video_decoder, pending_frame, frame_size) = match decoder {
            Ok(decoder) => decoder,
            Err(err) => {
                error!("Cannot decode the movie, so it is skipped: {err:#}");
                return Ok(VideoPlayerHandle {
                    inner: RwLock::new(VideoPlayerInner {
                        update_tracker: UpdateTracker::new(),
                        timer: Mutex::new(Timer::new_independent(1)),
                        video_decoder: None,
                        video_texture: VideoFrameTexture::new(device, (2, 2).into()),
                        pending_frame: None,
                        shown: false,
                    }),
                });
            }
        };
        let duration = start.elapsed();

        info!("H264Decoder::new took {:?}", duration);

        let video_texture = VideoFrameTexture::new(device, frame_size);

        let audio_handle = if let Some(track) = mp4.audio_track {
            let frame_source = AacFrameSource::new(track).context("Initializing AacFrameSource")?;
            Some(audio_manager.play(AudioData {
                source: frame_source,
                settings: AudioSettings {
                    track: TrackId::Main,
                    fade_in: Tween::MS_15,
                    loop_start: None,
                    volume: Volume::default(),
                    pan: Pan::default(),
                },
            }))
        } else {
            None
        };

        let timer = match audio_handle {
            Some(handle) => Timer::new_audio_tied(time_base, handle),
            None => Timer::new_independent(time_base),
        };

        let inner = VideoPlayerInner {
            update_tracker: UpdateTracker::new(),
            timer: Mutex::new(timer),
            video_decoder: Some(Exclusive::new(video_decoder)),
            video_texture,
            pending_frame,
            shown: false,
        };

        Ok(VideoPlayerHandle {
            inner: RwLock::new(inner),
        })
    }

    pub fn set_volume(&self, volume: Volume) {
        let read_guard = self.inner.read();
        let mut timer = read_guard.timer.lock();

        // timer keeps the audio handle, so we need to call it on the timer
        // maybe we should restructure this stuff a bit...
        timer.set_audio_volume(volume);
    }

    pub fn update(&self, game_frame_id: FrameId, delta_time: Ticks, queue: &wgpu::Queue) {
        let read_guard = self.inner.upgradable_read();
        if !read_guard.update_tracker.needs_update(game_frame_id) {
            return;
        }

        let mut write_guard = RwLockUpgradableReadGuard::upgrade(read_guard);

        let this = &mut *write_guard;

        if this.update_tracker.update(game_frame_id) {
            let current_time = {
                let timer = this.timer.get_mut();
                timer.update(delta_time);
                timer.time()
            };

            let mut skipped_frames = 0;
            let mut decoded = 0;
            // find the latest frame that is ready for display
            // this might be the currently pending frame, or any of the frames after it (shouldn't happen often I think)
            while let Some((timing, ref frame)) = this.pending_frame {
                // if it's not time to display the frame yet - stop the loop
                if timing.start_time > current_time {
                    break;
                }
                // a decoder slower than the movie (a phone's software one): show the latest picture and catch up on
                // the next frames, rather than decode until caught up while the whole game waits
                if decoded == MAX_DECODES_PER_UPDATE {
                    debug!("Decoding is behind the movie; skipped {} frames", skipped_frames);
                    this.video_texture.write_data_nv12(queue, frame);
                    this.shown = true;
                    break;
                }
                decoded += 1;

                // look at the frame after the pending one
                let next_frame = this
                    .video_decoder
                    .as_mut()
                    .map_or(Ok(None), |decoder| decoder.get_mut().read_frame())
                    .unwrap_or_else(|err| {
                        error!("Error reading frame: {}. Stopping playback", err);
                        None
                    });

                // if the next frame is not ready for display yet...
                if next_frame
                    .as_ref()
                    .is_none_or(|(timing, _)| timing.start_time > current_time)
                {
                    if skipped_frames > 0 {
                        warn!("Skipped {} frames", skipped_frames);
                    }

                    // then update the texture with the pending frame
                    trace!(
                        "Displaying frame #{}, time: {}",
                        timing.frame_number, timing.start_time
                    );
                    this.video_texture.write_data_nv12(queue, frame);
                    this.shown = true;
                    // the loop will not enter again, so the pending frame will now be displayed
                } else {
                    skipped_frames += 1;
                    // if the next frame is also ready for display, then we should skip the pending frame
                }

                if next_frame.is_none() {
                    info!("No more frames, stopping playback");
                }

                this.pending_frame = next_frame;
            }
        }
    }

    /// Ends the movie now: no more frames, and its sound stops (dropping the audio-tied timer stops it)
    pub fn stop(&self) {
        let mut write_guard = self.inner.write();
        write_guard.pending_frame = None;
        *write_guard.timer.get_mut() = Timer::new_independent(1);
    }

    pub fn is_finished(&self) -> bool {
        let read_guard = self.inner.read();
        read_guard.pending_frame.is_none()
    }

    pub fn get_frame(&self) -> Option<VideoPlayerFrameHandle> {
        let read_guard = self.inner.read();

        if read_guard.pending_frame.is_none() && !read_guard.shown {
            return None;
        }

        Some(VideoPlayerFrameHandle { guard: read_guard })
    }
}

pub struct VideoPlayerFrameHandle<'a> {
    guard: RwLockReadGuard<'a, VideoPlayerInner>,
}

impl VideoPlayerFrameHandle<'_> {
    pub fn get_frame(&self) -> &VideoFrameTexture {
        &self.guard.video_texture
    }

    /// The frame as a quad of its size; with `alpha` the frame's top half is the picture and its bottom half the
    /// alpha mask, the picture stretched over the whole quad
    pub fn render(
        &self,
        pass: &mut RenderPass,
        builder: RenderRequestBuilder,
        transform: Mat4,
        color: Vec4,
        alpha: bool,
    ) {
        let tex = &self.guard.video_texture;

        let size = tex.get_size();
        let vertices = build_quad_vertices(|t| PosTexVertex {
            position: t * size,
            texture_position: t,
        });
        let vertices = VertexSource::VertexData {
            vertices: &vertices,
        };
        let (texture_luma, texture_chroma) = (tex.get_y_source(), tex.get_uv_source());
        let color_bias = Vec4::new(0.0625, 0.5, 0.5, 1.1643835);
        let color_transform = [
            Vec4::new(1.1643835, 0.0, 1.7927411, 0.0),
            Vec4::new(1.1643835, -0.21322097, -0.5328817, 0.0),
            Vec4::new(1.1643835, 2.1124017, 0.0, 0.0),
        ];
        // `0x71000bf040`: picture and alpha are (h - 7) / 2 rows each (integer division), 8 rows apart
        let h = size.y;
        let part = ((h as u32).saturating_sub(7) / 2) as f32;
        let split = Vec4::new(part / h, (part + 8.0) / h, 0.0, 0.0);
        let program = if alpha {
            RenderProgramWithArguments::MovieAlpha {
                vertices,
                texture_luma,
                texture_chroma,
                transform,
                color_bias,
                color_transform,
                color,
                split,
            }
        } else {
            RenderProgramWithArguments::Movie {
                vertices,
                texture_luma,
                texture_chroma,
                transform,
                color_bias,
                color_transform,
                color,
                split,
            }
        };
        pass.run(builder.build(program, DrawPrimitive::TrianglesStrip))
    }
}
