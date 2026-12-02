//! An NXA file's Opus frames as an Ogg Opus stream, losslessly (no re-encoding): what `sdu audio remux` writes and
//! what the launcher's music player hands the web view. And back: an Ogg Opus file read as an [`AudioFile`], for mods
//! (`research/docs/modkit.md`, step 2).

use std::{borrow::Cow, io::Cursor};

use anyhow::{Context, Result, bail};
use binrw::BinWrite;
use ogg::{PacketReader, PacketWriteEndInfo, writing::PacketWriter};

use super::{AudioFile, AudioInfo};

#[derive(BinWrite)]
#[brw(magic(b"OpusHead"))]
struct OpusIdHeader {
    version: u8,
    channel_count: u8,
    pre_skip: u16,
    input_sample_rate: u32,
    output_gain: u16,
    mapping_family: u8,
}

const SERIAL: u32 = 42;

fn id_header(info: &AudioInfo) -> Vec<u8> {
    assert!(matches!(info.channel_count, 1 | 2));
    let header = OpusIdHeader {
        version: 1,
        channel_count: info.channel_count as u8,
        pre_skip: info.pre_skip,
        input_sample_rate: info.sample_rate,
        output_gain: 0,
        mapping_family: 0,
    };
    let mut bytes = [0; 19];
    header
        .write_le(&mut Cursor::new(bytes.as_mut_slice()))
        .unwrap();
    bytes.to_vec()
}

/// The whole file as Ogg Opus
pub fn to_ogg_opus(audio: AudioFile) -> Vec<u8> {
    let info = audio.info().clone();
    let mut out = Vec::new();
    {
        let mut writer = PacketWriter::new(&mut out);
        let io = "writing to a Vec cannot fail";
        writer
            .write_packet(id_header(&info), SERIAL, PacketWriteEndInfo::EndPage, 0)
            .expect(io);
        // vendor string length + vendor string + user comment count (always 0)
        let comment: &[u8] = b"OpusTags\x11\x00\x00\x00sdu remuxer\x00\x00\x00\x00";
        writer
            .write_packet(Cow::Borrowed(comment), SERIAL, PacketWriteEndInfo::EndPage, 0)
            .expect(io);

        let mut frames = audio.read_frames();
        let mut index = 0u64;
        while let Some(frame) = frames.get_next_frame().map(Vec::from) {
            index += 1;
            let end = if frames.has_next_frame() {
                PacketWriteEndInfo::NormalPacket
            } else {
                PacketWriteEndInfo::EndPage
            };
            writer
                .write_packet(
                    frame,
                    SERIAL,
                    end,
                    index * info.frame_samples as u64,
                )
                .expect(io);
        }
    }
    out
}

/// Opus always decodes at 48 kHz
const OPUS_RATE: u32 = 48000;

/// An Ogg Opus file (mono or stereo) with its packets as they are. Every packet must last as long as the first, as
/// encoders make them (20 ms by default), since seeking counts packets. A `LOOPSTART` tag (in samples, as many
/// games' music uses) sets where looping music starts again; without it, from the beginning.
pub fn read_ogg_opus(bytes: &[u8]) -> Result<AudioFile> {
    let mut reader = PacketReader::new(Cursor::new(bytes));
    let mut next =
        || -> Result<Option<ogg::Packet>> { reader.read_packet().context("Reading Ogg") };

    let head = next()?.context("No Opus header")?.data;
    if head.len() < 19 || &head[..8] != b"OpusHead" {
        bail!("Not an Ogg Opus file (Vorbis and other codecs are not supported)");
    }
    let channel_count = head[9] as u16;
    let pre_skip = u16::from_le_bytes([head[10], head[11]]);
    if head[18] != 0 || !matches!(channel_count, 1 | 2) {
        bail!("Only mono or stereo Opus is supported");
    }
    let tags = next()?.context("No Opus tags")?.data;
    let loop_start = comments(&tags)
        .find_map(|(key, value)| {
            key.eq_ignore_ascii_case("LOOPSTART")
                .then(|| value.trim().parse::<u32>())
        })
        .transpose()
        .context("LOOPSTART is not a number of samples")?
        .unwrap_or(0);

    let (mut data, mut packets, mut frame_samples, mut granule) = (Vec::new(), Vec::new(), 0, 0);
    while let Some(packet) = next()? {
        let samples = opus::packet::get_nb_samples(&packet.data, OPUS_RATE)
            .with_context(|| format!("Opus packet {}", packets.len()))?;
        if frame_samples == 0 {
            frame_samples = samples;
        } else if samples != frame_samples {
            bail!("The Opus packets last {frame_samples} and {samples} samples; encode with one frame size");
        }
        packets.push(data.len()..data.len() + packet.data.len());
        data.extend_from_slice(&packet.data);
        granule = packet.absgp_page();
    }
    // packets of no samples are no audio either (and seeking divides by their length)
    if packets.is_empty() || frame_samples == 0 {
        bail!("No audio in the Ogg file");
    }
    // the last page's granule position is where the sound ends, counted with the encoder's lead-in
    let num_samples = u32::try_from(granule.saturating_sub(pre_skip as u64)).context("Too long")?;
    if loop_start >= num_samples {
        bail!("LOOPSTART {loop_start} is past the end ({num_samples} samples)");
    }
    Ok(AudioFile {
        info: AudioInfo {
            sample_rate: OPUS_RATE,
            channel_count,
            frame_size: packets
                .iter()
                .map(|p| p.len())
                .max()
                .unwrap_or(0)
                .min(u16::MAX as usize) as u16,
            frame_samples: frame_samples as u16,
            pre_skip,
            num_samples,
            loop_start,
            loop_end: num_samples,
        },
        data,
        packets,
    })
}

/// The `KEY=value` comments of an `OpusTags` packet: "OpusTags", the vendor string, then the comments, each with its
/// length before it
fn comments(tags: &[u8]) -> impl Iterator<Item = (String, String)> + '_ {
    let u32_at = move |at: usize| {
        tags.get(at..at + 4)
            .map(|b| u32::from_le_bytes(b.try_into().unwrap()) as usize)
    };
    let vendor = if tags.starts_with(b"OpusTags") {
        u32_at(8)
    } else {
        None
    };
    let count = vendor.and_then(|v| u32_at(12 + v)).unwrap_or(0);
    let mut at = 16 + vendor.unwrap_or(0);
    std::iter::from_fn(move || {
        let len = u32_at(at)?;
        let text = tags.get(at + 4..at + 4 + len)?;
        at += 4 + len;
        // a comment without '=' is skipped, not the end
        let text = String::from_utf8_lossy(text);
        Some(
            text.split_once('=')
                .map(|(key, value)| (key.to_string(), value.to_string())),
        )
    })
    .take(count)
    .flatten()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 50 packets of a 440 Hz tone, as an NXA would hold them
    fn tone() -> AudioFile {
        let mut encoder =
            opus::Encoder::new(OPUS_RATE, opus::Channels::Stereo, opus::Application::Audio)
                .unwrap();
        encoder.set_vbr(false).unwrap();
        let (mut data, mut packets) = (Vec::new(), Vec::new());
        for i in 0..50 {
            let pcm: Vec<f32> = (0..960 * 2)
                .map(|n| {
                    ((i * 960 + n / 2) as f32 * 440.0 * std::f32::consts::TAU / 48000.0).sin() * 0.3
                })
                .collect();
            let packet = encoder.encode_vec_float(&pcm, 4000).unwrap();
            packets.push(data.len()..data.len() + packet.len());
            data.extend(packet);
        }
        AudioFile {
            info: AudioInfo {
                sample_rate: OPUS_RATE,
                channel_count: 2,
                frame_size: packets[0].len() as u16,
                frame_samples: 960,
                pre_skip: 312,
                num_samples: 50 * 960 - 312,
                loop_start: 0,
                loop_end: 50 * 960 - 312,
            },
            data,
            packets,
        }
    }

    #[test]
    fn ogg_opus_reads_back_packet_for_packet() {
        let original = tone();
        let packets: Vec<Vec<u8>> = original
            .packets
            .iter()
            .map(|p| original.data[p.clone()].to_vec())
            .collect();
        let back = read_ogg_opus(&to_ogg_opus(original)).unwrap();
        let read: Vec<Vec<u8>> = back
            .packets
            .iter()
            .map(|p| back.data[p.clone()].to_vec())
            .collect();
        assert_eq!(read, packets);
        let info = back.info();
        assert_eq!(
            (info.channel_count, info.frame_samples, info.pre_skip),
            (2, 960, 312)
        );
        assert_eq!(info.num_samples, 50 * 960 - 312);
        assert_eq!((info.loop_start, info.loop_end), (0, info.num_samples));
        // and it decodes
        let mut decoder = back.decode().unwrap();
        let mut buffer = super::super::AudioBuffer::with_capacity(960);
        assert!(super::super::AudioFrameSource::read_frame(
            &mut decoder,
            &mut buffer
        ));

        // a corrupt packet decodes as silence, not a panic
        let mut broken = tone();
        broken.data[broken.packets[0].start] = 0xff;
        broken.data[broken.packets[0].start + 1] = 0xff;
        let mut decoder = broken.decode().unwrap();
        let mut buffer = super::super::AudioBuffer::with_capacity(960);
        assert!(super::super::AudioFrameSource::read_frame(
            &mut decoder,
            &mut buffer
        ));
        assert_eq!(buffer.len(), 960);
    }

    #[test]
    fn reads_the_comments() {
        let mut tags = b"OpusTags".to_vec();
        let vendor = b"test";
        tags.extend((vendor.len() as u32).to_le_bytes());
        tags.extend(vendor);
        tags.extend(3u32.to_le_bytes());
        for c in [&b"TITLE=Sea"[..], b"NOVALUE", b"LOOPSTART=48000"] {
            tags.extend((c.len() as u32).to_le_bytes());
            tags.extend(c);
        }
        let found: Vec<_> = comments(&tags).collect();
        assert_eq!(
            found,
            [
                ("TITLE".into(), "Sea".into()),
                ("LOOPSTART".into(), "48000".into())
            ]
        );
        assert_eq!(comments(b"OpusHead").count(), 0);
    }
}
