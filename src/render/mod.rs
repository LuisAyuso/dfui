//! Drawing: value types ([`primitives`]), the CPU-side frame ([`scene`]) and wgpu ([`gpu`]).

mod gpu;
mod primitives;
mod scene;

pub use gpu::Host;
#[cfg(not(target_arch = "wasm32"))]
pub use gpu::gpu;
pub use gpu::hdr;
pub(crate) use gpu::*;
pub use primitives::*;
pub use scene::*;

#[cfg(test)]
mod tests {
    use super::gpu::scissor;
    use super::*;
    use crate::text::Text;

    fn whole(b: &Bitmap) -> Rect {
        Rect::new(0.0, 0.0, b.width() as f32, b.height() as f32)
    }

    #[test]
    fn fit_places_and_crops() {
        let area = Rect::new(10.0, 10.0, 100.0, 100.0);
        let wide = Rect::new(0.0, 0.0, 200.0, 100.0);
        let mid = (0.5, 0.5);
        assert_eq!(Fit::Fill.place(area, wide, mid), (area, wide));
        assert_eq!(
            Fit::Contain.place(area, wide, mid),
            (Rect::new(10.0, 35.0, 100.0, 50.0), wide)
        );
        assert_eq!(
            Fit::Cover.place(area, wide, mid),
            (area, Rect::new(50.0, 0.0, 100.0, 100.0))
        );
        assert_eq!(
            Fit::Cover.place(area, wide, (1.0, 0.0)),
            (area, Rect::new(100.0, 0.0, 100.0, 100.0))
        );
        // A crop of a sheet keeps its offset; a too-short picture leaves space.
        let tile = Rect::new(32.0, 64.0, 50.0, 25.0);
        assert_eq!(
            Fit::Width.place(area, tile, (0.0, 0.0)),
            (Rect::new(10.0, 10.0, 100.0, 50.0), tile)
        );
        assert_eq!(
            Fit::Height.place(area, tile, (0.0, 0.0)),
            (area, Rect::new(32.0, 64.0, 25.0, 25.0))
        );
    }

    #[test]
    fn color_helpers_blend_and_keep_alpha() {
        let c = Color::hex(0x336699).alpha(0.5);
        assert_eq!(c.mix(Color::BLACK, 0.0), c);
        assert_eq!(c.mix(Color::BLACK, 1.0), Color::BLACK);
        assert_eq!(c.lighten(1.0), Color::WHITE.alpha(0.5));
        assert_eq!(c.darken(1.0), Color::BLACK.alpha(0.5));
        assert!((c.darken(0.5).g - c.g / 2.0).abs() < 1e-6);
    }

    fn solid(c: Color) -> Scene {
        let mut s = Scene::default();
        let all = Rect::new(0.0, 0.0, 40.0, 40.0);
        s.shape(all, 0.0, c, 0.0, Color::TRANSPARENT, all);
        s
    }

    #[test]
    #[ignore = "needs a GPU"]
    fn scissored_pass_only_touches_damage() {
        let (red, blue) = (solid(Color::hex(0xff0000)), solid(Color::hex(0x0000ff)));
        let passes = [(&red, None), (&blue, Some([10, 10, 20, 20]))];
        let img = render_offscreen(&passes, &mut Text::default(), (40, 40), 1.0);
        assert_eq!(img.pixel(5, 5), [255, 0, 0, 255]);
        assert_eq!(img.pixel(15, 15), [0, 0, 255, 255]);
        assert_eq!(img.pixel(35, 35), [255, 0, 0, 255]);
    }

    #[test]
    #[ignore = "needs a GPU"]
    fn texture_bitmap_shows_what_the_app_drew() {
        let mut off = Offscreen::new((40, 40));
        let (device, queue) = off.device();
        let (device, queue) = (device.clone(), queue.clone());
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size: wgpu::Extent3d {
                width: 2,
                height: 1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let write = |rgba: [u8; 8]| {
            queue.write_texture(
                texture.as_image_copy(),
                &rgba,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(8),
                    rows_per_image: None,
                },
                texture.size(),
            )
        };
        write([255, 0, 0, 255, 0, 0, 255, 255]);
        let all = Rect::new(0.0, 0.0, 40.0, 40.0);
        let mut s = Scene::default();
        let bm = Bitmap::from_texture(&texture);
        s.image(all, &bm, whole(&bm), 0.0, Color::WHITE, Filter::Linear, all);
        let mut text = Text::default();
        off.draw(&s, &mut text, 1.0, None);
        let img = off.read();
        assert_eq!(img.pixel(2, 20), [255, 0, 0, 255]);
        assert_eq!(img.pixel(37, 20), [0, 0, 255, 255]);

        // New contents in the same texture show on the next draw.
        write([0, 255, 0, 255, 0, 255, 0, 255]);
        let mut s = Scene::default();
        let bm = Bitmap::from_texture(&texture);
        s.image(all, &bm, whole(&bm), 0.0, Color::WHITE, Filter::Linear, all);
        off.draw(&s, &mut text, 1.0, None);
        assert_eq!(off.read().pixel(2, 20), [0, 255, 0, 255]);
    }

    #[test]
    #[ignore = "needs a GPU"]
    fn hdr10_output_is_pq_with_sdr_white_at_203_nits() {
        let mut off = Offscreen::new((40, 40));
        let (device, queue) = off.device();
        let (device, queue) = (device.clone(), queue.clone());
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size: wgpu::Extent3d {
                width: 2,
                height: 1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba16Float,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        // Half floats: SDR white (1.0), and 1.9951, which decodes to 1000/203 of it.
        let (white, bright, one) = (0x3c00u16, 0x3ffbu16, 0x3c00u16);
        let texels = [white, white, white, one, bright, bright, bright, one];
        queue.write_texture(
            texture.as_image_copy(),
            bytemuck::cast_slice(&texels),
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(16),
                rows_per_image: None,
            },
            texture.size(),
        );
        let all = Rect::new(0.0, 0.0, 40.0, 40.0);
        let mut s = Scene::default();
        let bm = Bitmap::from_texture(&texture);
        s.image(all, &bm, whole(&bm), 0.0, Color::WHITE, Filter::Linear, all);
        off.draw(&s, &mut Text::default(), 1.0, None);
        off.hdr10();
        let img = off.read();
        let near = |p: [u8; 4], v: u8| p[..3].iter().all(|c| c.abs_diff(v) <= 1);
        // ST 2084: 203 nits is code 0.5802, 1000 nits 0.7526.
        assert!(near(img.pixel(2, 20), 148), "{:?}", img.pixel(2, 20));
        assert!(near(img.pixel(37, 20), 192), "{:?}", img.pixel(37, 20));
    }

    #[test]
    #[ignore = "needs a GPU"]
    fn image_crop_does_not_bleed_and_nearest_stays_sharp() {
        let bitmap = Bitmap::from_rgba8(2, 1, vec![255, 0, 0, 255, 0, 0, 255, 255]);
        let all = Rect::new(0.0, 0.0, 40.0, 40.0);
        let mut s = solid(Color::WHITE);
        let top = Rect::new(0.0, 0.0, 40.0, 20.0);
        let blue = Rect::new(1.0, 0.0, 1.0, 1.0);
        s.image(top, &bitmap, blue, 0.0, Color::WHITE, Filter::Linear, all);
        let bottom = Rect::new(0.0, 20.0, 40.0, 20.0);
        s.image(
            bottom,
            &bitmap,
            whole(&bitmap),
            0.0,
            Color::WHITE,
            Filter::Nearest,
            all,
        );
        let img = render_offscreen(&[(&s, None)], &mut Text::default(), (40, 40), 1.0);
        for x in [0, 19, 20, 39] {
            assert_eq!(img.pixel(x, 10), [0, 0, 255, 255], "crop at {x}");
        }
        assert_eq!(img.pixel(19, 30), [255, 0, 0, 255]);
        assert_eq!(img.pixel(20, 30), [0, 0, 255, 255]);
    }

    #[test]
    fn shrink_averages_whole_blocks() {
        let rgba = [10, 0, 0, 255, 30, 0, 0, 255, 99, 0, 0, 255];
        assert_eq!(super::gpu::shrink((3, 1), &rgba, 4).0, (3, 1));
        let (size, out) = super::gpu::shrink((3, 1), &rgba, 2);
        assert_eq!(size, (2, 1));
        assert_eq!(&*out, &[20, 0, 0, 255, 99, 0, 0, 255]);
    }

    #[test]
    #[ignore = "needs a GPU"]
    fn uploaded_bitmap_leaves_ram_and_draws_again() {
        let bitmap = Bitmap::from_rgba8(1, 1, vec![0, 0, 255, 255]);
        let all = Rect::new(0.0, 0.0, 4.0, 4.0);
        let mut s = solid(Color::WHITE);
        s.image(
            all,
            &bitmap,
            whole(&bitmap),
            0.0,
            Color::WHITE,
            Filter::Linear,
            all,
        );
        for _ in 0..2 {
            let img = render_offscreen(&[(&s, None)], &mut Text::default(), (4, 4), 1.0);
            assert_eq!(img.pixel(2, 2), [0, 0, 255, 255]);
            let store = bitmap.0.store.lock().unwrap();
            assert!(matches!(*store, Store::Gpu(_)), "RAM copy kept");
        }
    }

    #[test]
    #[ignore = "needs a GPU"]
    fn image_draws_in_painter_order_between_shapes() {
        // Left half red, right half half-transparent blue.
        let bitmap = Bitmap::from_rgba8(2, 1, vec![255, 0, 0, 255, 0, 0, 255, 128]);
        let all = Rect::new(0.0, 0.0, 40.0, 40.0);
        let mut s = solid(Color::WHITE);
        s.image(
            Rect::new(0.0, 0.0, 40.0, 20.0),
            &bitmap,
            whole(&bitmap),
            0.0,
            Color::WHITE,
            Filter::Linear,
            all,
        );
        s.shape(
            Rect::new(0.0, 15.0, 40.0, 5.0),
            0.0,
            Color::BLACK,
            0.0,
            Color::TRANSPARENT,
            all,
        );
        let img = render_offscreen(&[(&s, None)], &mut Text::default(), (40, 40), 1.0);
        assert_eq!(img.pixel(2, 5), [255, 0, 0, 255]);
        let [r, g, b, _] = img.pixel(37, 5);
        assert!(
            r.abs_diff(127) <= 2 && g.abs_diff(127) <= 2 && b == 255,
            "blended over white"
        );
        assert_eq!(
            img.pixel(20, 17),
            [0, 0, 0, 255],
            "shape after image covers it"
        );
        assert_eq!(img.pixel(20, 30), [255, 255, 255, 255]);
    }

    #[test]
    fn swapping_bitmaps_damages_the_image() {
        let (a, b) = (
            Bitmap::from_rgba8(1, 1, vec![0; 4]),
            Bitmap::from_rgba8(1, 1, vec![0; 4]),
        );
        let scene = |bm: &Bitmap| {
            let mut s = Scene::default();
            s.image(
                Rect::new(0.0, 0.0, 10.0, 10.0),
                bm,
                whole(bm),
                0.0,
                Color::WHITE,
                Filter::Linear,
                ALL,
            );
            (s, vec![(1, 0..1)])
        };
        let ((sa, na), (sb, nb), (sa2, na2)) = (scene(&a), scene(&b), scene(&a));
        assert!(damage(&sa, &na, &sa2, &na2).is_none());
        assert!(damage(&sa, &na, &sb, &nb).is_some());
    }

    #[test]
    fn scissor_stays_inside_the_target() {
        let size = (800, 600);
        assert_eq!(
            scissor(Rect::new(10.0, 10.0, 20.0, 20.0), 1.0, size),
            [8, 8, 24, 24]
        );
        assert_eq!(
            scissor(Rect::new(790.0, 590.0, 50.0, 50.0), 1.0, size),
            [788, 588, 12, 12]
        );
        // Below the window: nothing to draw, not a 1px strip past the edge.
        let [_, _, w, h] = scissor(Rect::new(23.0, 772.0, 302.0, 202.0), 1.0, size);
        assert_eq!(w * h, 0);
    }

    const ALL: Rect = Rect::new(-1e4, -1e4, 2e4, 2e4);

    /// One square node per `(id, x, color)`, 10px wide, at y = 0.
    fn frame(nodes: &[(u64, f32, u32)]) -> (Scene, Spans) {
        let mut s = Scene::default();
        let mut spans = Vec::new();
        for &(id, x, c) in nodes {
            let start = s.len();
            let r = Rect::new(x, 0.0, 10.0, 10.0);
            s.shape(r, 0.0, Color::hex(c), 0.0, Color::TRANSPARENT, ALL);
            spans.push((id, start..s.len()));
        }
        (s, spans)
    }

    fn diff(a: &[(u64, f32, u32)], b: &[(u64, f32, u32)]) -> Option<Rect> {
        let ((sa, na), (sb, nb)) = (frame(a), frame(b));
        damage(&sa, &na, &sb, &nb)
    }

    #[test]
    fn damage_tracks_changed_nodes_by_id() {
        let base = [(1, 0.0, 0xff0000), (2, 20.0, 0x00ff00)];
        assert_eq!(diff(&base, &base), None);
        // Recolor: just that node, padded 1px for AA.
        let recolored = [(1, 0.0, 0xff0000), (2, 20.0, 0x0000ff)];
        assert_eq!(
            diff(&base, &recolored),
            Some(Rect::new(19.0, -1.0, 12.0, 12.0))
        );
        // Move: old and new position.
        let moved = [(1, 0.0, 0xff0000), (2, 40.0, 0x00ff00)];
        assert_eq!(diff(&base, &moved), Some(Rect::new(19.0, -1.0, 32.0, 12.0)));
        // Insert before node 2 shifts instance indices but not node 2.
        let inserted = [(1, 0.0, 0xff0000), (3, 60.0, 0x0), (2, 20.0, 0x00ff00)];
        assert_eq!(
            diff(&base, &inserted),
            Some(Rect::new(59.0, -1.0, 12.0, 12.0))
        );
        // Removal damages where the node was.
        assert_eq!(
            diff(&base, &base[..1]),
            Some(Rect::new(19.0, -1.0, 12.0, 12.0))
        );
    }

    #[test]
    fn opaque_shape_cuts_a_hole_in_the_shadow_under_it() {
        let r = Rect::new(0.0, 0.0, 100.0, 50.0);
        let sh = Shadow {
            color: Color::BLACK,
            offset: (0.0, 3.0),
            blur: 8.0,
        };
        let hole = |fill: Color, clip: Rect| {
            let mut s = Scene::default();
            s.shadow(r, 0.0, sh, ALL);
            s.shape(r, 0.0, fill, 0.0, Color::TRANSPARENT, clip);
            s.instances[0].uv
        };
        assert_eq!(hole(Color::WHITE, ALL), [1.0, 1.0, 99.0, 49.0]);
        assert_eq!(
            hole(Color::WHITE, Rect::new(0.0, 0.0, 100.0, 20.0)),
            [1.0, 1.0, 99.0, 20.0]
        );
        // The shadow shows through a translucent shape.
        assert_eq!(hole(Color::WHITE.alpha(0.5), ALL), [0.0; 4]);
    }

    #[test]
    fn damage_bounds_include_blur_and_respect_clip() {
        let mut a = Scene::default();
        let r = Rect::new(0.0, 0.0, 10.0, 10.0);
        let sh = Shadow {
            color: Color::BLACK,
            offset: (0.0, 0.0),
            blur: 4.0,
        };
        a.shadow(r, 0.0, sh, ALL);
        assert_eq!(a.bounds(0..1), Some(Rect::new(-5.0, -5.0, 20.0, 20.0)));
        let mut b = Scene::default();
        b.shape(
            r,
            0.0,
            Color::BLACK,
            0.0,
            Color::TRANSPARENT,
            Rect::new(0.0, 0.0, 4.0, 4.0),
        );
        assert_eq!(b.bounds(0..1), Some(Rect::new(0.0, 0.0, 4.0, 4.0)));
    }
}
