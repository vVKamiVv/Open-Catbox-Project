//! Android: the system's MediaCodec (hardware where the phone has it), through the NDK. Annex B samples go in with
//! their presentation time; pictures come out in display order, as NV12 or planar YUV 4:2:0 depending on the phone.

use std::{
    collections::HashMap,
    io::{Read, Seek},
    time::Duration,
};

use anyhow::{Context, Result, bail};
use dpi::PhysicalSize;
use mp4::Mp4Sample;
use ndk::media::{
    media_codec::{
        DequeuedInputBufferResult, DequeuedOutputBufferInfoResult, MediaCodec, MediaCodecDirection,
    },
    media_format::MediaFormat,
};
use tracing::{info, warn};

use crate::{
    h264_decoder::{FrameTiming, H264DecoderTrait, Nv12Frame},
    mp4::Mp4TrackReader,
    mp4_bitstream_converter::Mp4BitstreamConverter,
};

const MIME: &str = "video/avc";
const BUFFER_FLAG_END_OF_STREAM: u32 = 4;
/// `COLOR_FormatYUV420Planar`; any other output format is taken as semi-planar (NV12, `COLOR_FormatYUV420SemiPlanar`,
/// is asked for), as phones' own formats are
const COLOR_FORMAT_PLANAR: i32 = 19;
const COLOR_FORMAT_SEMI_PLANAR: i32 = 21;
/// How long to wait for a picture once every sample is in, before taking the decoder as stuck
const STALL: Duration = Duration::from_secs(5);
const POLL: Duration = Duration::from_millis(10);

/// Where a picture's planes sit in an output buffer
#[derive(Debug, Clone, Copy)]
struct Layout {
    planar: bool,
    stride: usize,
    slice_height: usize,
    left: usize,
    top: usize,
}

impl Layout {
    fn of(format: &MediaFormat, size: PhysicalSize<u32>) -> Self {
        let positive = |key: &str, default: u32| {
            format
                .i32(key)
                .filter(|&v| v > 0)
                .map_or(default as usize, |v| v as usize)
        };
        let layout = Self {
            planar: format.i32("color-format") == Some(COLOR_FORMAT_PLANAR),
            stride: positive("stride", size.width),
            slice_height: positive("slice-height", size.height),
            left: format.i32("crop-left").unwrap_or(0).max(0) as usize,
            top: format.i32("crop-top").unwrap_or(0).max(0) as usize,
        };
        info!(
            "MediaCodec output: color format {:?}, {layout:?}",
            format.i32("color-format")
        );
        layout
    }

    /// Copies the visible picture out as NV12
    fn to_nv12(self, data: &[u8], size: PhysicalSize<u32>) -> Result<Nv12Frame> {
        let (w, h) = (size.width as usize, size.height as usize);
        let (cw, ch) = (w.div_ceil(2), h.div_ceil(2));
        let (ctop, cleft) = (self.top / 2, self.left / 2);
        let y_start = self.top * self.stride + self.left;
        let u_start = self.stride * self.slice_height;
        let cstride = if self.planar {
            self.stride / 2
        } else {
            self.stride
        };
        let v_start = u_start + cstride * self.slice_height.div_ceil(2);
        // one past the last byte read
        let end = (y_start + (h - 1) * self.stride + w).max(if self.planar {
            v_start + (ctop + ch - 1) * cstride + cleft + cw
        } else {
            u_start + (ctop + ch - 1) * cstride + 2 * (cleft + cw)
        });
        if data.len() < end {
            bail!(
                "MediaCodec picture too small: {} bytes, {self:?} needs {end}",
                data.len()
            );
        }

        let mut y_plane = Vec::with_capacity(w * h);
        for row in 0..h {
            let start = y_start + row * self.stride;
            y_plane.extend_from_slice(&data[start..start + w]);
        }
        let mut uv_plane = Vec::with_capacity(2 * cw * ch);
        for row in ctop..ctop + ch {
            if self.planar {
                let u = &data[u_start + row * cstride + cleft..][..cw];
                let v = &data[v_start + row * cstride + cleft..][..cw];
                uv_plane.extend(u.iter().zip(v).flat_map(|(&u, &v)| [u, v]));
            } else {
                uv_plane.extend_from_slice(&data[u_start + row * cstride + 2 * cleft..][..2 * cw]);
            }
        }
        Ok(Nv12Frame {
            y_plane,
            uv_plane,
            size,
        })
    }
}

pub struct MediaCodecH264Decoder {
    codec: MediaCodec,
    next_sample: Box<dyn FnMut() -> Result<Option<Mp4Sample>> + Send>,
    converter: Mp4BitstreamConverter,
    packet: Vec<u8>,
    size: PhysicalSize<u32>,
    layout: Layout,
    /// (start time, duration) in the track's units, by the presentation time handed to MediaCodec
    timings: HashMap<u64, (u64, u32)>,
    time_base: u64,
    input_done: bool,
    output_done: bool,
    frame_number: u32,
    /// The last picture's start time, to check the display order (MediaCodec's promise, which phones keep or not)
    last_start: Option<u64>,
    /// Time spent in `read_frame`, logged at the end: whether the phone decodes fast enough
    busy: Duration,
}

// SAFETY: an AMediaCodec may be used from any thread; the decoder is only used by one at a time (`&mut self`)
unsafe impl Send for MediaCodecH264Decoder {}

impl MediaCodecH264Decoder {
    /// Hands MediaCodec the next sample, or the end of the stream, if it has room for one; true if it took a sample
    fn feed(&mut self) -> Result<bool> {
        if self.input_done {
            return Ok(false);
        }
        let DequeuedInputBufferResult::Buffer(mut buffer) = self
            .codec
            .dequeue_input_buffer(Duration::ZERO)
            .context("MediaCodec: dequeue_input_buffer")?
        else {
            return Ok(false);
        };
        let Some(sample) = (self.next_sample)()? else {
            self.input_done = true;
            self.codec
                .queue_input_buffer(buffer, 0, 0, 0, BUFFER_FLAG_END_OF_STREAM)
                .context("MediaCodec: queue the end of the stream")?;
            return Ok(false);
        };
        self.packet.clear();
        self.converter
            .convert_packet(&sample.bytes, &mut self.packet);
        let dest = buffer.buffer_mut();
        if dest.len() < self.packet.len() {
            bail!(
                "MediaCodec input buffer too small: {} bytes for {}",
                dest.len(),
                self.packet.len()
            );
        }
        for (d, &s) in dest.iter_mut().zip(&self.packet) {
            d.write(s);
        }
        let start = (sample.start_time as i64 + sample.rendering_offset as i64).max(0) as u64;
        let micros = start * 1_000_000 / self.time_base;
        self.timings.insert(micros, (start, sample.duration));
        self.codec
            .queue_input_buffer(buffer, 0, self.packet.len(), micros, 0)
            .with_context(|| {
                format!(
                    "MediaCodec: queue_input_buffer ({} bytes at {micros} µs)",
                    self.packet.len()
                )
            })?;
        Ok(true)
    }
}

impl H264DecoderTrait for MediaCodecH264Decoder {
    fn new<S: Read + Seek + Send + 'static>(mut track: Mp4TrackReader<S>) -> Result<Self> {
        let (width, height, time_base) =
            track.get_mp4_track_info(|t| (t.width() as u32, t.height() as u32, t.timescale()));
        let size = PhysicalSize::new(width, height);
        let converter = track.get_mp4_track_info(Mp4BitstreamConverter::for_mp4_track);

        let Some(codec) = MediaCodec::from_decoder_type(MIME) else {
            bail!("This phone has no H.264 decoder in MediaCodec");
        };
        let mut format = MediaFormat::new();
        format.set_str("mime", MIME);
        format.set_i32("width", width as i32);
        format.set_i32("height", height as i32);
        format.set_i32("color-format", COLOR_FORMAT_SEMI_PLANAR);
        codec.configure(&format, None, MediaCodecDirection::Decoder)?;
        codec.start()?;
        info!("MediaCodec decoder: {}", codec.name().unwrap_or_default());

        let layout = Layout::of(&codec.output_format(), size);
        Ok(Self {
            codec,
            next_sample: Box::new(move || track.next_sample()),
            converter,
            packet: Vec::new(),
            size,
            layout,
            timings: HashMap::new(),
            time_base: time_base as u64,
            input_done: false,
            output_done: false,
            frame_number: 0,
            last_start: None,
            busy: Duration::ZERO,
        })
    }

    fn read_frame(&mut self) -> Result<Option<(FrameTiming, Nv12Frame)>> {
        let started = std::time::Instant::now();
        let frame = self.next_picture();
        self.busy += started.elapsed();
        frame
    }

    fn frame_size(&mut self) -> Result<PhysicalSize<u32>> {
        Ok(self.size)
    }
}

impl MediaCodecH264Decoder {
    fn next_picture(&mut self) -> Result<Option<(FrameTiming, Nv12Frame)>> {
        let mut waited = Duration::ZERO;
        while !self.output_done {
            // every free input buffer: a decoder with several samples in hand keeps working while the game draws
            while self.feed()? {}
            let buffer = match self
                .codec
                .dequeue_output_buffer(POLL)
                .context("MediaCodec: dequeue_output_buffer")?
            {
                DequeuedOutputBufferInfoResult::Buffer(buffer) => buffer,
                DequeuedOutputBufferInfoResult::OutputFormatChanged => {
                    self.layout = Layout::of(&self.codec.output_format(), self.size);
                    continue;
                }
                _ => {
                    if self.input_done {
                        waited += POLL;
                        if waited >= STALL {
                            bail!("MediaCodec gave no picture for {STALL:?} after the movie's end");
                        }
                    }
                    continue;
                }
            };
            let info = buffer.info();
            let (flags, offset, len) = (info.flags(), info.offset(), info.size());
            let micros = info.presentation_time_us().max(0) as u64;
            self.output_done = flags & BUFFER_FLAG_END_OF_STREAM != 0;
            let frame = (len > 0).then(|| {
                let (offset, len) = (offset.max(0) as usize, len as usize);
                // a range past the buffer is the driver's mistake: an error, not a panic
                let data = buffer.buffer().get(offset..offset + len).with_context(|| {
                    format!("MediaCodec: picture at {offset}+{len} past its buffer")
                })?;
                self.layout.to_nv12(data, self.size)
            });
            self.codec
                .release_output_buffer(buffer, false)
                .context("MediaCodec: release_output_buffer")?;
            let Some(frame) = frame.transpose()? else {
                continue; // the empty end-of-stream buffer
            };
            let (start_time, duration) = self
                .timings
                .remove(&micros)
                .unwrap_or((micros * self.time_base / 1_000_000, 0));
            if self.last_start.is_some_and(|last| start_time <= last) {
                warn!(
                    "MediaCodec: picture {} out of display order",
                    self.frame_number
                );
            }
            self.last_start = Some(start_time);
            let timing = FrameTiming {
                frame_number: self.frame_number,
                start_time,
                duration,
            };
            self.frame_number += 1;
            return Ok(Some((timing, frame)));
        }
        // the samples still in `timings` gave no picture
        info!(
            "MediaCodec: end of the movie, {} pictures, {} samples without one, {:.1} s decoding ({:.0} pictures a second)",
            self.frame_number,
            self.timings.len(),
            self.busy.as_secs_f64(),
            self.frame_number as f64 / self.busy.as_secs_f64().max(0.001)
        );
        Ok(None)
    }
}
