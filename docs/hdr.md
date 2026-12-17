# HDR

How dfui shows HDR video, and how dfui-media tone-maps it when the screen
can't. See [media.md](media.md) for the decode pipeline.

## Output

An app opts in with `App::hdr() -> bool`. When the surface lists `Bt2100Pq`
for a format, the whole window, UI and video, goes out as HDR10 on
`Rgb10a2Unorm`; otherwise it's SDR. `dfui::hdr()` says which.

- The canvas is `Rgba16Float` for SDR and HDR alike (8-bit only where the GPU
  can't render and blend half floats). It holds sign-preserving sRGB-encoded
  BT.709 where 1.0 is SDR reference white (203 nits, ITU-R BT.2408). UI
  colours stay in 0..1 and blend gamma-encoded as before; video highlights go
  above 1, BT.2020 colours outside BT.709 go negative.
- `present.wgsl` copies the canvas to the swapchain. For SDR it clamps; for
  HDR it decodes to linear, × 203 nits, BT.709 → BT.2020 and PQ-encodes. It
  costs about 47 µs at 1080×2400 on the desktop.
- `Bitmap::from_texture` takes `Rgba16Float` textures in the same encoding.

## Video

dfui-media decodes HEVC Main 10 (VA-API, or libavcodec in software) into P010
frames, imported as `R16Unorm`/`Rg16Unorm` or copied, and reads the transfer,
primaries, mastering peak and MaxCLL. The convert pass then:

- with HDR output: PQ or HLG to linear nits ÷ 203, BT.2020 → BT.709, into an
  `Rgba16Float` frame;
- with SDR output: BT.2390 EETF on the brightest channel, from the film's
  peak (MaxCLL when known) to SDR white, then BT.709. It matches
  libplacebo's BT.2390 within 5% on the test clip.

`dfui_media::codecs()` lists `hevc` where VA-API decodes 10-bit HEVC; an app
whose CPU is fast enough can ask for it anyway.

## Where it runs

- Under gamescope (`ENABLE_GAMESCOPE_WSI=1`, HDR on in Steam) the swapchain
  is HDR10 and reaches the TV. movies-thing's player runs this way.
- GNOME 51 takes the HDR10 surface and maps it to an SDR monitor.
- Checks: a GPU test for the PQ codes of 203 and 1000 nits, grey ramps at
  known PQ codes, and the HDR10 clip through dmabuf and copy.

## Missing

- HDR metadata: mastering display and MaxCLL aren't sent
  (`vkSetHdrMetadataEXT`, through wgpu-hal), so the screen tone-maps blind.
- Android: H.264 only until there's a P010 ImageReader and HDR10 swapchains.
- Dolby Vision profile 5 (no HDR10 base layer) and HDR10+ dynamic metadata.
- UI white is fixed at 203 nits; bright subtitles over dark scenes may want it
  lower.
