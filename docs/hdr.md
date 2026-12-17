# HDR

How a dfui window goes out as HDR10. Video decoding and tone mapping are
dfui-media's; see its [README](https://github.com/LuisAyuso/dfui/tree/main/libs/media#hdr).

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

## Where it runs

- HDR output needs a compositor that offers `Bt2100Pq` on the surface;
  elsewhere the window is SDR, and HDR content is tone-mapped by whoever
  draws it. Checked on GNOME 51,
  which also maps HDR10 down to an SDR monitor.
- A GPU test checks the PQ codes for 203 and 1000 nits.

## Missing

- HDR metadata: mastering display and MaxCLL aren't sent
  (`vkSetHdrMetadataEXT`, through wgpu-hal), so the screen tone-maps blind.
- Android: no HDR10 swapchains yet.
- UI white is fixed at 203 nits; bright subtitles over dark scenes may want it
  lower.
