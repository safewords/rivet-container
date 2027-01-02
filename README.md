# rivet-container

The container layer of the **[rivet](https://crates.io/crates/rivet-transcoder)**
GPU video transcoder: clean-room demuxers (MP4/MOV, MKV/WebM, MPEG-TS, AVI, bare
MP3, FLAC and Ogg — streaming, low peak RSS) and muxers (faststart MP4 with
video, audio and subtitles; WebM; fragmented-MP4 CMAF; HLS playlists; `.mp3`,
`.flac`, `.m4a` and Ogg Opus / Vorbis files). It also reads identifying metadata
(location, device, capture time, descriptive) from those containers and from
still images, and writes a chosen subset of it (`metadata`). **No FFmpeg** —
hand-written parsers and box writers. The coded streams themselves are
`rivet-bitstream`'s, the segments and playlists `rivet-cmaf`'s. It depends on `rivet-frame` rather than `rivet-codec` (and on `rivet-vorbis` for Ogg pages and Vorbis packet
durations).

Published as `rivet-container`; **imported as `container`** (`use container::…`).
This is an internal crate of the rivet project — see the
**[rivet-transcoder](https://crates.io/crates/rivet-transcoder)** crate and the
[repository](https://github.com/safewords/rivet) for the full architecture and
documentation.

## Committing

Formatting, clippy (with its pedantic lints) and the tests are checked before
a commit, so that what is pushed has passed them. Turn the hook on once in
each clone:

```sh
git config core.hooksPath .githooks
```

It runs the commands in [`.githooks/checks`](.githooks/checks) when a commit
stages something they could judge, and refuses the commit at the first that
fails.

## License

Open Encoding Attribution License v1.0 — a source-available (not OSI open-source)
license, royalty-free, with a commercial-attribution requirement. See
[LICENSE.md](LICENSE.md) and [NOTICE](NOTICE).
