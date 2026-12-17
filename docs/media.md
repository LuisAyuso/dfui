# dfui-media

Video for dfui apps: decoded in hardware where possible, drawn as a dfui
`Bitmap`, with dfui controls over it. VA-API through libavcodec on Linux
(software decoding where VA-API can't), MediaCodec on Android. It plays one
narrow format well rather than every file: the app or its server is expected
to hand it that format.

## What it plays

| Part | Format |
| --- | --- |
| Container | Fragmented MP4 (`moov` then `moof`/`mdat` pairs) from any `Read + Send`, e.g. ffmpeg's `-movflags frag_keyframe+empty_moov+default_base_moof` |
| Video | H.264 8-bit; HEVC 8/10-bit on Linux. Android: H.264 only |
| Audio | AAC, at the stream's rate and channels, folded to stereo when the output has fewer |
| Subtitles | None; the app draws them over the video |
| Seeking | A new `Player` on a new stream, from `start` seconds |

`dfui_media::codecs()` returns what this machine plays (`h264,aac`, plus
`hevc` where 10-bit HEVC decodes fast enough), for a server that picks the
codec per client. HDR films (HEVC Main 10, PQ or HLG) are shown in HDR or
tone-mapped; see [hdr.md](hdr.md).

```rust,ignore
let player = dfui_media::Player::new(reader, 0.0);
// In the view:
dfui_media::video(&player)
```

## Pipeline

```
Read ──► fMP4 demux ──┬─► video samples ──► decoder ──► NV12/P010 frame ──► convert pass ──► texture ──► Bitmap
                      └─► AAC frames ──► symphonia ──► cpal ──► audio clock
                                                                    │
                             the widget's paint picks the frame due ◄┘
```

Threads: demux (also decodes AAC), video decode (also runs the convert pass),
and the audio output, which owns the cpal stream because it isn't `Send`
everywhere. Up to three converted frames wait ahead. The video widget's
`paint` shows the newest frame whose pts the clock has passed and asks for
another frame while playing; each frame is a new `Bitmap`, so dfui's damage
diff sees it.

### Demux

Its own fMP4 reader (`mp4.rs`): `moov` once (`avcC`/`hvcC`, the AAC config
from `esds`, timescales, edit lists, `trex` defaults), then each `moof` with
the `mdat` after it. Samples come out in decode order across tracks.

### Audio and clock

symphonia decodes AAC to f32 and cpal plays it. The clock is the frames
handed to the output ÷ rate, plus the first sample's pts, and runs on with
wall time between output callbacks so frames change when due rather than on
the audio buffer's beat. Sound starts when the first video frame is ready and
stops, with the clock, while paused or starved. Streams without sound, or
whose sound ran out, use a wall clock.

### Decoders

One per platform, picked by `cfg`:

| | Linux | Android |
| --- | --- | --- |
| Library | libavcodec (`ffmpeg-sys-the-third`) with a VA-API device; software when there's none | `ndk` MediaCodec |
| Input | `avcC`/`hvcC` as extradata, length-prefixed NALs | Annex B, SPS/PPS as `csd-0`/`csd-1` |
| Output | VA surface as DRM PRIME dmabufs, NV12 or P010 | `AImageReader` YUV_420_888, copied out as NV12 |
| Fallback | Copy with `av_hwframe_transfer_data` when mapping or importing fails | — |

### Convert pass

One full-screen WGSL pass per frame into a small pool of textures the video's
size: YUV to RGB (BT.709 or BT.601, limited or full range, from the stream),
and for HDR the transfer and gamut steps in [hdr.md](hdr.md). The decode
thread waits for the pass before handing the frame's memory back, so no
fences cross threads.

- Linux: dmabuf planes become `R8Unorm`/`Rg8Unorm` (or `R16Unorm`/`Rg16Unorm`
  for P010) textures through wgpu-hal's `texture_from_dmabuf_fd`.
- Memory frames (Android, software decoding, the fallback) are written with
  `write_texture`.

## What it uses from dfui

- `Bitmap::from_texture`: draws an app-owned texture like any bitmap.
- `dfui::gpu()`: the window's device and queue from any thread; it changes
  when the GPU is set up again (an Android resume) and the decode thread
  follows it.
- `dfui::hdr()`: whether the window is HDR10.
- The device asks for `VULKAN_EXTERNAL_MEMORY_DMA_BUF` when the adapter has
  it.

## Building

Linux builds need FFmpeg's headers and libclang (for bindgen). Android needs
the NDK; see [android.md](android.md).

## Limits

- One fragmented MP4 per player; no other containers, no adaptive streaming.
- Audio is AAC only, and the clock ignores the output's latency.
- No track choice: the first video and audio tracks play.
- Android: no HEVC or AV1, and frames are copied (zero-copy would need an
  AHardwareBuffer YCbCr sampler, which wgpu lacks).
- VA-API exports tiled modifiers on some GPUs; when Vulkan rejects them the
  decoder falls back to copies.
- dmabufs are imported every frame; caching per VA surface would cut that if
  it shows.
