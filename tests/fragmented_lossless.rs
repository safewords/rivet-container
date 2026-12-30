//! FLAC and ALAC in a fragmented MP4 (what an HLS rendition is once its
//! segments are joined), on files written here box by box: read by
//! `demux_audio` and decoded bit for bit.

use audio::encode::flac::FlacLevel;
use audio::{AudioCodec, AudioEncoderConfig, AudioFrame, create_decoder, create_encoder};
use bytes::Bytes;
use container::streaming::demux_audio;

const RATE: u32 = 48_000;
/// Samples in a frame of either codec, as rivet encodes them.
const FRAME: u32 = 4096;

fn boxed(fourcc: [u8; 4], body: &[u8]) -> Vec<u8> {
    let mut out = ((8 + body.len()) as u32).to_be_bytes().to_vec();
    out.extend_from_slice(&fourcc);
    out.extend_from_slice(body);
    out
}

/// A box with version 0 and `flags`, then 32-bit fields.
fn fields(fourcc: [u8; 4], flags: u32, fields: &[u32]) -> Vec<u8> {
    let mut b = flags.to_be_bytes().to_vec();
    b.extend(fields.iter().flat_map(|f| f.to_be_bytes()));
    boxed(fourcc, &b)
}

/// An empty `moov` for one stereo sound track, whose sample entry `fourcc`
/// holds `config`.
fn moov(fourcc: [u8; 4], config: &[u8]) -> Vec<u8> {
    const UNITY: [u32; 9] = [0x1_0000, 0, 0, 0, 0x1_0000, 0, 0, 0, 0x4000_0000];
    let mut entry = vec![0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0];
    entry.extend_from_slice(&[0, 2, 0, 16, 0, 0, 0, 0]);
    entry.extend_from_slice(&(RATE << 16).to_be_bytes());
    entry.extend_from_slice(config);
    let mut stsd = vec![0, 0, 0, 0, 0, 0, 0, 1];
    stsd.extend(boxed(fourcc, &entry));
    let stbl = [
        boxed(*b"stsd", &stsd),
        fields(*b"stts", 0, &[0]),
        fields(*b"stsc", 0, &[0]),
        fields(*b"stsz", 0, &[0, 0]),
        fields(*b"stco", 0, &[0]),
    ]
    .concat();
    let dref = [vec![0, 0, 0, 0, 0, 0, 0, 1], fields(*b"url ", 1, &[])].concat();
    let minf = [
        fields(*b"smhd", 0, &[0]),
        boxed(*b"dinf", &boxed(*b"dref", &dref)),
        boxed(*b"stbl", &stbl),
    ]
    .concat();
    let mut hdlr = [0u32, 0, u32::from_be_bytes(*b"soun"), 0, 0, 0]
        .iter()
        .flat_map(|v| v.to_be_bytes())
        .collect::<Vec<u8>>();
    hdlr.push(0);
    let mdia = [
        fields(*b"mdhd", 0, &[0, 0, RATE, 0, 0x55C4_0000]),
        boxed(*b"hdlr", &hdlr),
        boxed(*b"minf", &minf),
    ]
    .concat();
    let tkhd = [&[0, 0, 1, 0, 0, 0, 0, 0, 0x0100_0000], &UNITY[..], &[0, 0]].concat();
    let trak = [fields(*b"tkhd", 7, &tkhd), boxed(*b"mdia", &mdia)].concat();
    let mvhd = [
        &[0, 0, 1000, 0, 0x1_0000, 0x0100_0000, 0, 0],
        &UNITY[..],
        &[0, 0, 0, 0, 0, 0, 2],
    ]
    .concat();
    let trex = fields(*b"trex", 0, &[1, 1, 0, 0, 0]);
    let body = [
        fields(*b"mvhd", 0, &mvhd),
        boxed(*b"trak", &trak),
        boxed(*b"mvex", &trex),
    ]
    .concat();
    boxed(*b"moov", &body)
}

/// One `moof` and its `mdat`. `durations` says whether `trun` states them.
fn fragment(number: u32, at: u32, frames: &[Vec<u8>], durations: bool) -> Vec<u8> {
    let moof = |offset: u32| {
        let mut run = vec![frames.len() as u32, offset];
        for f in frames {
            if durations {
                run.push(FRAME);
            }
            run.push(f.len() as u32);
        }
        let traf = [
            fields(*b"tfhd", 0x02_0000, &[1]),
            fields(*b"tfdt", 0, &[at]),
            fields(*b"trun", if durations { 0x301 } else { 0x201 }, &run),
        ]
        .concat();
        let body = [fields(*b"mfhd", 0, &[number]), boxed(*b"traf", &traf)].concat();
        boxed(*b"moof", &body)
    };
    let offset = moof(0).len() as u32 + 8;
    [moof(offset), boxed(*b"mdat", &frames.concat())].concat()
}

fn reads_bit_exact(codec: AudioCodec, name: &str, fourcc: [u8; 4], config: [u8; 4]) {
    let pcm: Vec<f32> = (0..FRAME as usize * 10)
        .map(|i| (((i * 7919) % 50_000) as i32 - 25_000) as f32 / 32768.0)
        .collect();
    let mut enc = create_encoder(AudioEncoderConfig::new(codec, RATE, 2, 0)).expect("an encoder");
    let mut frames = enc
        .encode(&AudioFrame {
            samples: pcm.clone(),
            sample_rate: RATE,
            channels: 2,
            pts: 0,
        })
        .unwrap();
    frames.extend(enc.flush().unwrap());
    let frames: Vec<Vec<u8>> = frames.iter().map(|f| f.data.clone()).collect();
    assert_eq!(frames.len(), 5);
    let private = [vec![0; 4], enc.extra_data()].concat();
    let init = [
        boxed(*b"ftyp", b"iso6\0\0\0\0iso6cmfc"),
        moov(fourcc, &boxed(config, &private)),
    ]
    .concat();
    for durations in [true, false] {
        let file = [
            init.clone(),
            fragment(1, 0, &frames[..3], durations),
            fragment(2, 3 * FRAME, &frames[3..], durations),
        ]
        .concat();
        let track = demux_audio(Bytes::from(file))
            .expect("demux")
            .expect("the track")
            .track;
        assert_eq!(
            (track.codec.as_str(), track.sample_rate, track.channels),
            (name, RATE, 2)
        );
        assert_eq!(track.samples, frames, "the packets as written");
        assert_eq!(track.durations, [FRAME; 5], "stated: {durations}");
        let mut dec = create_decoder(name, Some(&track.codec_private), RATE, 2).expect("a decoder");
        let mut got = Vec::new();
        for p in &track.samples {
            got.extend(
                dec.decode(p, 0)
                    .unwrap()
                    .into_iter()
                    .flat_map(|f| f.samples),
            );
        }
        got.extend(dec.flush().unwrap().into_iter().flat_map(|f| f.samples));
        assert_eq!(got, pcm, "lossless");
    }
}

#[test]
fn fragmented_flac_reads_and_decodes_bit_exact() {
    let codec = AudioCodec::Flac {
        bits_per_sample: 16,
        level: FlacLevel::Default,
    };
    reads_bit_exact(codec, "flac", *b"fLaC", *b"dfLa");
}

#[test]
fn fragmented_alac_reads_and_decodes_bit_exact() {
    let codec = AudioCodec::Alac {
        bits_per_sample: 16,
    };
    reads_bit_exact(codec, "alac", *b"alac", *b"alac");
}
