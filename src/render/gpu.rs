use std::borrow::Cow;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Weak};

use bytemuck::{Pod, Zeroable};
use wgpu::util::DeviceExt;

use crate::text::Text;

use super::*;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Globals {
    viewport: [f32; 2],
    _pad: [f32; 2],
}

/// Device-level state shared by window and offscreen rendering.
pub(crate) struct Gpu {
    device: wgpu::Device,
    queue: wgpu::Queue,
    pipeline: wgpu::RenderPipeline,
    globals: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
    instances: wgpu::Buffer,
    outline_layout: wgpu::BindGroupLayout,
    outline_group: wgpu::BindGroup,
    curves: wgpu::Buffer,
    bands: wgpu::Buffer,
    image_layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    /// Bound for instances that sample no bitmap.
    no_image: wgpu::BindGroup,
    /// Uploaded bitmaps by id; an entry goes once its bitmap is dropped.
    textures: HashMap<u32, (Weak<BitmapData>, wgpu::BindGroup)>,
    /// `curves`/`bands` hold nothing yet; `Outlines::dirty` only tracks
    /// uploads to whichever device came before, e.g. across an Android resume.
    empty: bool,
    timer: Option<GpuTimer>,
    /// What scenes are drawn into before [`Present`] puts them on screen.
    canvas_format: wgpu::TextureFormat,
}

/// Measures GPU time of the render pass with timestamp queries, one sample in flight.
struct GpuTimer {
    set: wgpu::QuerySet,
    resolve: wgpu::Buffer,
    read: wgpu::Buffer,
    busy: bool,
    /// A draw wrote the start time; the next present writes the end.
    began: bool,
    /// Both times are recorded; the submit reads them back.
    ended: bool,
    mapped: Arc<AtomicBool>,
    last_ns: f32,
}

impl GpuTimer {
    fn new(device: &wgpu::Device) -> GpuTimer {
        let buf = |label, usage| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size: 16,
                usage,
                mapped_at_creation: false,
            })
        };
        GpuTimer {
            set: device.create_query_set(&wgpu::QuerySetDescriptor {
                label: Some("frame timer"),
                ty: wgpu::QueryType::Timestamp,
                count: 2,
            }),
            resolve: buf(
                "timer resolve",
                wgpu::BufferUsages::QUERY_RESOLVE | wgpu::BufferUsages::COPY_SRC,
            ),
            read: buf(
                "timer read",
                wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            ),
            busy: false,
            began: false,
            ended: false,
            mapped: Arc::new(AtomicBool::new(false)),
            last_ns: 0.0,
        }
    }
}

fn storage(device: &wgpu::Device, label: &str, size: u64) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some(label),
        size: size.max(256).next_power_of_two(),
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

fn outline_group(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    curves: &wgpu::Buffer,
    bands: &wgpu::Buffer,
) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("outlines"),
        layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: curves.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: bands.as_entire_binding(),
            },
        ],
    })
}

/// The process's device, kept across renderers so uploaded bitmaps outlive an
/// Android suspend. `adapter` is `None` for a host's device ([`Embed`]).
// ponytail: a lost device isn't replaced; bitmaps uploaded to it stop drawing.
#[cfg(not(target_arch = "wasm32"))]
#[derive(Clone)]
struct Shared {
    /// The instance `adapter` came from: a surface made by another can't use it.
    instance: Option<wgpu::Instance>,
    adapter: Option<wgpu::Adapter>,
    device: wgpu::Device,
    queue: wgpu::Queue,
}

#[cfg(not(target_arch = "wasm32"))]
static SHARED: std::sync::Mutex<Option<Shared>> = std::sync::Mutex::new(None);

#[cfg(not(target_arch = "wasm32"))]
fn shared() -> std::sync::MutexGuard<'static, Option<Shared>> {
    SHARED.lock().unwrap_or_else(|e| e.into_inner())
}

/// The kept device, if its adapter can draw to `surface`.
fn kept_for(_surface: &wgpu::Surface) -> Option<(wgpu::Adapter, wgpu::Device, wgpu::Queue)> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        let s = shared().clone()?;
        let adapter = s.adapter.filter(|a| a.is_surface_supported(_surface))?;
        return Some((adapter, s.device, s.queue));
    }
    #[allow(unreachable_code)]
    None
}

/// The device and queue the window draws with, once it has them: textures for
/// [`Bitmap::from_texture`] come from this device. It stays the same across an
/// Android suspend.
#[cfg(not(target_arch = "wasm32"))]
pub fn gpu() -> Option<(wgpu::Device, wgpu::Queue)> {
    shared()
        .as_ref()
        .map(|s| (s.device.clone(), s.queue.clone()))
}

static HDR: AtomicBool = AtomicBool::new(false);

/// Whether the window shows HDR now: the app asked ([`App::hdr`](crate::App::hdr))
/// and the screen takes HDR10. Bitmap values above 1.0 are brighter than SDR
/// white only then; otherwise they clip, so video should be tone-mapped.
pub fn hdr() -> bool {
    HDR.load(Ordering::Relaxed)
}

/// Half floats, so HDR content can go past SDR white and wide-gamut colors
/// below 0, where the GPU can render and blend them; 8-bit otherwise.
fn canvas_format(adapter: &wgpu::Adapter) -> wgpu::TextureFormat {
    let f = adapter.get_texture_format_features(wgpu::TextureFormat::Rgba16Float);
    let usage = wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING;
    match f.allowed_usages.contains(usage)
        && f.flags.contains(wgpu::TextureFormatFeatureFlags::BLENDABLE)
    {
        true => wgpu::TextureFormat::Rgba16Float,
        false => wgpu::TextureFormat::Rgba8Unorm,
    }
}

fn canvas(gpu: &Gpu, (width, height): (u32, u32)) -> wgpu::Texture {
    gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("canvas"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: gpu.canvas_format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    })
}

/// Puts the canvas on screen, encoded for SDR or HDR10 (`present.wgsl`).
struct Present {
    pipeline: wgpu::RenderPipeline,
    tint: wgpu::Buffer,
    group: wgpu::BindGroup,
}

impl Present {
    /// `straight` un-premultiplies the output, as engines' textures expect.
    fn new(
        gpu: &Gpu,
        canvas: &wgpu::Texture,
        target: wgpu::TextureFormat,
        pq: bool,
        straight: bool,
    ) -> Present {
        let device = &gpu.device;
        let shader = device.create_shader_module(wgpu::include_wgsl!("../present.wgsl"));
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("present"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: None,
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("present"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs"),
                compilation_options: wgpu::PipelineCompilationOptions {
                    constants: &[
                        ("pq", f64::from(u8::from(pq))),
                        ("srgb", f64::from(u8::from(target.is_srgb()))),
                        ("straight", f64::from(u8::from(straight))),
                    ],
                    ..Default::default()
                },
                targets: &[Some(target.into())],
            }),
            multiview_mask: None,
            cache: None,
        });
        let tint = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("tint"),
            size: 32,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let view = canvas.create_view(&Default::default());
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("present"),
            layout: &layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: tint.as_entire_binding(),
                },
            ],
        });
        Present {
            pipeline,
            tint,
            group,
        }
    }
}

/// `rgba` (premultiplied) box-filtered by the smallest whole factor that brings
/// both sides within `max`.
// ponytail: whole factors, so a bitmap just over the limit halves; a fractional filter would keep more.
pub(super) fn shrink((w, h): (u32, u32), rgba: &[u8], max: u32) -> ((u32, u32), Cow<'_, [u8]>) {
    let k = w.max(h).div_ceil(max.max(1)) as usize;
    if k <= 1 {
        return ((w, h), Cow::Borrowed(rgba));
    }
    let (w, h) = (w as usize, h as usize);
    let (sw, sh) = (w.div_ceil(k), h.div_ceil(k));
    let mut out = vec![0; sw * sh * 4];
    for y in 0..sh {
        for x in 0..sw {
            let (mut sum, mut n) = ([0u32; 4], 0);
            for sy in y * k..((y + 1) * k).min(h) {
                for sx in x * k..((x + 1) * k).min(w) {
                    let p = &rgba[(sy * w + sx) * 4..][..4];
                    sum.iter_mut().zip(p).for_each(|(s, &c)| *s += c as u32);
                    n += 1;
                }
            }
            let o = &mut out[(y * sw + x) * 4..][..4];
            o.iter_mut()
                .zip(sum)
                .for_each(|(o, s)| *o = ((s + n / 2) / n) as u8);
        }
    }
    ((sw as u32, sh as u32), Cow::Owned(out))
}

/// Uploads `rgba` (premultiplied) as a texture.
fn upload(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    (width, height): (u32, u32),
    rgba: &[u8],
) -> wgpu::TextureView {
    let texture = device.create_texture_with_data(
        queue,
        &wgpu::TextureDescriptor {
            label: Some("bitmap"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            // Not sRGB: samples blend in gamma space like every other color.
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        },
        wgpu::util::TextureDataOrder::LayerMajor,
        rgba,
    );
    texture.create_view(&Default::default())
}

fn view_group(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    sampler: &wgpu::Sampler,
    view: &wgpu::TextureView,
) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("bitmap"),
        layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(view),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::Sampler(sampler),
            },
        ],
    })
}

async fn request_device(adapter: &wgpu::Adapter) -> Result<(wgpu::Device, wgpu::Queue), String> {
    let (device, queue) = adapter
        .request_device(&wgpu::DeviceDescriptor {
            // Outline text needs fragment-stage storage buffers (GLES 3.1+/Vulkan/WebGPU).
            required_limits: wgpu::Limits::downlevel_defaults().using_resolution(adapter.limits()),
            // Dmabuf import lets video decoders hand frames over without a
            // copy, and 16-bit planes carry 10-bit video.
            required_features: adapter.features()
                & (wgpu::Features::TIMESTAMP_QUERY
                    | wgpu::Features::VULKAN_EXTERNAL_MEMORY_DMA_BUF
                    | wgpu::Features::TEXTURE_FORMAT_16BIT_NORM),
            // A UI allocates little; the default reserves large blocks up front.
            memory_hints: wgpu::MemoryHints::MemoryUsage,
            ..Default::default()
        })
        .await
        .map_err(|e| format!("the GPU can't run dfui: {e}"))?;
    // wgpu panics on any error by default; running out of memory isn't a bug.
    device.on_uncaptured_error(Arc::new(|e| match e {
        wgpu::Error::OutOfMemory { .. } => crate::runtime::startup_failed("out of GPU memory"),
        e => panic!("wgpu error: {e}"),
    }));
    Ok((device, queue))
}

impl Gpu {
    /// Sets up on a device someone else made; it needs fragment-stage storage buffers.
    pub(crate) fn with_device(
        device: wgpu::Device,
        queue: wgpu::Queue,
        format: wgpu::TextureFormat,
    ) -> Gpu {
        let globals = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("globals"),
            size: size_of::<Globals>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: None,
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &bgl,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: globals.as_entire_binding(),
            }],
        });

        let storage_entry = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Storage { read_only: true },
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        };
        let outline_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("outlines"),
            entries: &[storage_entry(0), storage_entry(1)],
        });
        let curves = storage(&device, "curves", 0);
        let bands = storage(&device, "bands", 0);
        let outline_group = outline_group(&device, &outline_layout, &curves, &bands);

        let image_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("bitmap"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        // ponytail: no mipmaps, so bitmaps drawn far below their size alias; decode at display size.
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("bitmap"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let blank = upload(&device, &queue, (1, 1), &[0; 4]);
        let no_image = view_group(&device, &image_layout, &sampler, &blank);

        let shader = device.create_shader_module(wgpu::include_wgsl!("../shader.wgsl"));
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: None,
            bind_group_layouts: &[Some(&bgl), Some(&outline_layout), Some(&image_layout)],
            immediate_size: 0,
        });
        let show_cost = std::env::var_os("DFUI_SHOW_COST").is_some();
        let add = wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::One,
            dst_factor: wgpu::BlendFactor::One,
            operation: wgpu::BlendOperation::Add,
        };
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("sdf"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: size_of::<Instance>() as u64,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &wgpu::vertex_attr_array![
                        0 => Float32x4, 1 => Float32x4, 2 => Float32x4,
                        3 => Float32x4, 4 => Float32x4, 5 => Float32x4,
                    ],
                })],
            },
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs"),
                compilation_options: wgpu::PipelineCompilationOptions {
                    constants: &[("show_cost", f64::from(u8::from(show_cost)))],
                    ..Default::default()
                },
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(match show_cost {
                        true => wgpu::BlendState {
                            color: add,
                            alpha: add,
                        },
                        false => wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING,
                    }),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });

        let instances = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("instances"),
            contents: &[0; size_of::<Instance>()],
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        });

        let timer = device
            .features()
            .contains(wgpu::Features::TIMESTAMP_QUERY)
            .then(|| GpuTimer::new(&device));
        Gpu {
            device,
            queue,
            pipeline,
            globals,
            bind_group,
            instances,
            outline_layout,
            outline_group,
            curves,
            bands,
            image_layout,
            sampler,
            no_image,
            textures: HashMap::new(),
            empty: true,
            timer,
            canvas_format: format,
        }
    }

    /// Reads back the last timestamp sample if its mapping has completed.
    fn collect_timer(&mut self) {
        let period = self.queue.get_timestamp_period();
        if let Some(t) = &mut self.timer
            && t.mapped.swap(false, Ordering::Acquire)
        {
            if let Ok(data) = t.read.slice(..).get_mapped_range() {
                let ts: &[u64] = bytemuck::cast_slice(&data);
                t.last_ns = ts[1].saturating_sub(ts[0]) as f32 * period;
            }
            t.read.unmap();
            t.busy = false;
        }
    }

    /// `viewport` is in logical pixels; the target's physical size sets the DPI.
    /// With a `scissor` (physical px) only that area is redrawn over the target's
    /// existing contents, so the scene must paint its own background.
    fn draw(
        &mut self,
        enc: &mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
        viewport: [f32; 2],
        scene: &Scene,
        text: &mut Text,
        scissor: Option<[u32; 4]>,
    ) {
        let o = &mut text.outlines;
        let (cb, bb): (&[u8], &[u8]) = (
            bytemuck::cast_slice(&o.curves),
            bytemuck::cast_slice(&o.bands),
        );
        if cb.len() as u64 > self.curves.size() || bb.len() as u64 > self.bands.size() {
            self.curves = storage(&self.device, "curves", cb.len() as u64);
            self.bands = storage(&self.device, "bands", bb.len() as u64);
            self.outline_group = outline_group(
                &self.device,
                &self.outline_layout,
                &self.curves,
                &self.bands,
            );
            self.empty = true;
        }
        if self.empty {
            self.queue.write_buffer(&self.curves, 0, cb);
            self.queue.write_buffer(&self.bands, 0, bb);
            (o.transient_dirty, self.empty) = (false, false);
        } else {
            for r in &o.changed.0.0 {
                let r = r.start.min(o.curves.len())..r.end.min(o.curves.len());
                let data = bytemuck::cast_slice(&o.curves[r.clone()]);
                self.queue
                    .write_buffer(&self.curves, r.start as u64 * 16, data);
            }
            for r in &o.changed.1.0 {
                let r = r.start.min(o.bands.len())..r.end.min(o.bands.len());
                let data = bytemuck::cast_slice(&o.bands[r.clone()]);
                self.queue
                    .write_buffer(&self.bands, r.start as u64 * 4, data);
            }
        }
        o.changed = Default::default();
        if o.transient_dirty {
            let (c, b) = o.transient_data();
            self.queue
                .write_buffer(&self.curves, 0, bytemuck::cast_slice(c));
            self.queue
                .write_buffer(&self.bands, 0, bytemuck::cast_slice(b));
            o.transient_dirty = false;
        }

        let globals = Globals {
            viewport,
            _pad: [0.0; 2],
        };
        self.queue
            .write_buffer(&self.globals, 0, bytemuck::bytes_of(&globals));

        let bytes: &[u8] = bytemuck::cast_slice(&scene.instances);
        if bytes.len() as u64 > self.instances.size() {
            self.instances = self.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("instances"),
                size: (bytes.len() as u64).next_power_of_two(),
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
        }
        self.queue.write_buffer(&self.instances, 0, bytes);

        self.textures.retain(|_, (b, _)| b.strong_count() > 0);
        let max = self.device.limits().max_texture_dimension_2d;
        for (_, b) in &scene.bitmaps {
            let d = &b.0;
            self.textures.entry(d.id).or_insert_with(|| {
                let weak = Arc::downgrade(&b.0);
                if d.width == 0 || d.height == 0 {
                    return (weak, self.no_image.clone());
                }
                let mut store = d.store.lock().unwrap_or_else(|e| e.into_inner());
                if let Store::Ram(rgba) = &*store {
                    let (size, rgba) = shrink((d.width, d.height), rgba, max);
                    if size != (d.width, d.height) {
                        log::warn!(
                            "bitmap {}x{} exceeds {max}px, drawn at {size:?}",
                            d.width,
                            d.height
                        );
                    }
                    let view = upload(&self.device, &self.queue, size, &rgba);
                    let device = Some(self.device.clone());
                    *store = Store::Gpu(Uploaded { view, device });
                }
                let group = match &*store {
                    Store::Gpu(u) if u.device.as_ref().is_none_or(|d| *d == self.device) => {
                        view_group(&self.device, &self.image_layout, &self.sampler, &u.view)
                    }
                    _ => {
                        log::warn!("bitmap is on another GPU device, not drawn");
                        self.no_image.clone()
                    }
                };
                (weak, group)
            });
        }

        self.collect_timer();
        let timing = self.timer.as_ref().filter(|t| !t.busy);
        {
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: target,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: match scissor {
                            Some(_) => wgpu::LoadOp::Load,
                            None => wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                        },
                        store: wgpu::StoreOp::Store,
                    },
                })],
                timestamp_writes: timing.map(|t| wgpu::RenderPassTimestampWrites {
                    query_set: &t.set,
                    beginning_of_pass_write_index: Some(0),
                    end_of_pass_write_index: None,
                }),
                ..Default::default()
            });
            if let Some([x, y, w, h]) = scissor {
                pass.set_scissor_rect(x, y, w, h);
            }
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &self.bind_group, &[]);
            pass.set_bind_group(1, &self.outline_group, &[]);
            pass.set_vertex_buffer(0, self.instances.slice(..));
            // One draw per image, and one for each run of other instances
            // between them, so painter's order holds.
            let mut next = 0;
            for (i, b) in &scene.bitmaps {
                let i = *i as u32;
                if i > next {
                    pass.set_bind_group(2, &self.no_image, &[]);
                    pass.draw(0..24, next..i);
                }
                pass.set_bind_group(2, &self.textures[&b.0.id].1, &[]);
                pass.draw(0..24, i..i + 1);
                next = i + 1;
            }
            let n = scene.instances.len() as u32;
            if n > next {
                pass.set_bind_group(2, &self.no_image, &[]);
                pass.draw(0..24, next..n);
            }
        }
        if let Some(t) = &mut self.timer
            && !t.busy
        {
            t.began = true;
        }
    }

    /// Puts the canvas into `target` through `p`, with the damage flash `tint`
    /// (physical px) over it; ends the GPU timing a draw in the same encoder began.
    fn present(
        &mut self,
        enc: &mut wgpu::CommandEncoder,
        p: &Present,
        target: &wgpu::TextureView,
        tint: Option<([u32; 4], Color)>,
    ) {
        let (rect, color) = match tint {
            Some((r, c)) => (r.map(|v| v as f32), c.rgba()),
            None => ([0.0; 4], [0.0; 4]),
        };
        let bytes: [[f32; 4]; 2] = [rect, color];
        self.queue
            .write_buffer(&p.tint, 0, bytemuck::cast_slice(&bytes));
        let timing = self.timer.as_ref().filter(|t| !t.busy && t.began);
        {
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: target,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                timestamp_writes: timing.map(|t| wgpu::RenderPassTimestampWrites {
                    query_set: &t.set,
                    beginning_of_pass_write_index: None,
                    end_of_pass_write_index: Some(1),
                }),
                ..Default::default()
            });
            pass.set_pipeline(&p.pipeline);
            pass.set_bind_group(0, &p.group, &[]);
            pass.draw(0..3, 0..1);
        }
        if let Some(t) = timing {
            enc.resolve_query_set(&t.set, 0..2, &t.resolve, 0);
            enc.copy_buffer_to_buffer(&t.resolve, 0, &t.read, 0, 16);
        }
        if let Some(t) = &mut self.timer
            && t.began
        {
            t.ended = true;
        }
    }

    /// Sends `enc` to the GPU, one submit per frame, and reads back the timing
    /// it carries.
    fn submit(&mut self, enc: wgpu::CommandEncoder) {
        self.queue.submit([enc.finish()]);
        if let Some(t) = &mut self.timer
            && t.ended
        {
            (t.busy, t.began, t.ended) = (true, false, false);
            let mapped = t.mapped.clone();
            t.read.slice(..).map_async(wgpu::MapMode::Read, move |r| {
                mapped.store(r.is_ok(), Ordering::Release);
            });
        }
        let _ = self.device.poll(wgpu::PollType::Poll);
    }
}

/// The platform window dfui draws into, implemented by a backend such as
/// `dfui-android-glue` and handed to [`Driver::attach`](crate::platform::Driver::attach).
pub trait Host {
    /// A surface on this window; it is dropped before the window.
    fn surface(
        &self,
        instance: &wgpu::Instance,
    ) -> Result<wgpu::Surface<'static>, wgpu::CreateSurfaceError>;
    /// Physical px.
    fn size(&self) -> (u32, u32);
    /// Physical px per logical px.
    fn scale(&self) -> f32;
    /// Asks the backend to call [`Driver::paint`](crate::platform::Driver::paint) soon.
    fn request_redraw(&self);
    /// Called right before a frame is presented.
    fn pre_present(&self) {}
    /// The display's refresh rate. dfui paces frames by vsync and no longer reads it.
    // No caller left; drop it with the next breaking release.
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    fn refresh_mhz(&self) -> Option<u32> {
        None
    }
    fn fullscreen(&self) -> bool {
        false
    }
    fn set_fullscreen(&self, _on: bool) {}
    /// Shows the given soft keyboard, or hides it.
    fn set_ime(&self, _keyboard: Option<crate::widget::Keyboard>) {}
    /// Where the focused text field's caret is, physical px, so an input
    /// method's candidate window opens beside it.
    fn set_ime_area(&self, _rect: Rect) {}
    /// Edges covered by system bars and cutouts, physical px: top, right, bottom, left.
    fn insets(&self) -> [i32; 4] {
        [0; 4]
    }
    /// Whether [`get_clipboard`](Host::get_clipboard) and
    /// [`set_clipboard`](Host::set_clipboard) reach the system clipboard;
    /// without, dfui keeps copied text in the app.
    fn has_clipboard(&self) -> bool {
        false
    }
    /// The system clipboard's text.
    fn get_clipboard(&self) -> Option<String> {
        None
    }
    /// Whether the system clipboard has text to paste, asked when a field's
    /// edit menu opens; override it where reading the text has side effects.
    fn has_clipboard_text(&self) -> bool {
        self.get_clipboard().is_some_and(|t| !t.is_empty())
    }
    /// Puts `text` on the system clipboard.
    fn set_clipboard(&self, _text: &str) {}
}

pub(crate) struct Renderer {
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    gpu: Gpu,
    /// Retained frame for partial redraws; swapchain images don't keep their
    /// contents, so damage is redrawn here and the whole canvas presented.
    canvas: wgpu::Texture,
    present: Present,
    /// The surface's SDR format, and its HDR10 format if it has one.
    sdr_format: wgpu::TextureFormat,
    hdr_format: Option<wgpu::TextureFormat>,
    /// Output is HDR10.
    hdr: bool,
    /// Canvas contents are invalid (new or resized); next frame must be full.
    fresh: bool,
    /// `DFUI_SHOW_DAMAGE` debug overlay: frame counter cycling the tint color.
    show_damage: Option<usize>,
    /// Last presented frame carries the overlay tint; next one must present.
    tinted: bool,
    /// The app's zoom on top of the window's scale factor.
    zoom: f32,
    /// Last, so it's dropped after the surface drawing into it.
    window: Box<dyn Host>,
}

/// `d` (logical px) rounded out to physical pixels with a 2px margin for AA
/// fringes, within a `size` target; zero-sized when nothing of it is inside.
pub(super) fn scissor(d: Rect, scale: f32, (w, h): (u32, u32)) -> [u32; 4] {
    if d.w <= 0.0 || d.h <= 0.0 {
        return [0; 4];
    }
    let x0 = ((d.x - 2.0) * scale).floor().clamp(0.0, w as f32) as u32;
    let y0 = ((d.y - 2.0) * scale).floor().clamp(0.0, h as f32) as u32;
    let x1 = ((d.x + d.w + 2.0) * scale).ceil().clamp(0.0, w as f32) as u32;
    let y1 = ((d.y + d.h + 2.0) * scale).ceil().clamp(0.0, h as f32) as u32;
    [x0, y0, x1 - x0, y1 - y0]
}

impl Renderer {
    /// Async because adapter and device requests are; on native they resolve
    /// on first poll, on the web they wait for the browser.
    /// `hdr` is the app's wish, so the first swapchain is already the right one.
    pub async fn new(
        instance: wgpu::Instance,
        window: Box<dyn Host>,
        hdr: bool,
    ) -> Result<Renderer, String> {
        // The kept device's instance, so an activity Android starts again in
        // the same process keeps its device and the bitmaps on it.
        #[cfg(not(target_arch = "wasm32"))]
        let instance = shared()
            .as_ref()
            .and_then(|s| s.instance.clone())
            .unwrap_or(instance);
        let surface = window
            .surface(&instance)
            .map_err(|e| format!("can't draw to this window: {e}"))?;
        let kept = kept_for(&surface);
        let adapter = match &kept {
            Some((adapter, ..)) => adapter.clone(),
            None => instance
                .request_adapter(&wgpu::RequestAdapterOptions {
                    compatible_surface: Some(&surface),
                    ..Default::default()
                })
                .await
                .map_err(|e| format!("no usable GPU: {e}"))?,
        };
        let caps = surface.get_capabilities(&adapter);
        // The canvas holds sRGB-encoded values already, so the screen format mustn't encode again.
        let sdr_format = caps
            .formats
            .iter()
            .copied()
            .find(|f| !f.is_srgb())
            .unwrap_or(caps.formats[0]);
        // 10-bit first: PQ needs the precision, and it's what TVs take.
        let hdr_format = caps
            .format_capabilities
            .iter()
            .filter(|f| f.color_spaces.contains(wgpu::SurfaceColorSpaces::BT2100_PQ))
            .map(|f| f.format)
            .max_by_key(|f| *f == wgpu::TextureFormat::Rgb10a2Unorm);
        let (device, queue) = match kept {
            Some((_, device, queue)) => (device, queue),
            None => request_device(&adapter).await?,
        };
        let gpu = Gpu::with_device(device, queue, canvas_format(&adapter));
        log::info!(
            "canvas {:?}, screen {sdr_format:?}, HDR10 {hdr_format:?}",
            gpu.canvas_format
        );
        #[cfg(not(target_arch = "wasm32"))]
        {
            *shared() = Some(Shared {
                instance: Some(instance.clone()),
                adapter: Some(adapter),
                device: gpu.device.clone(),
                queue: gpu.queue.clone(),
            });
        }
        let hdr = hdr && hdr_format.is_some();
        HDR.store(hdr, Ordering::Relaxed);
        let (width, height) = window.size();
        let (format, color_space) = match hdr_format.filter(|_| hdr) {
            Some(f) => (f, wgpu::SurfaceColorSpace::Bt2100Pq),
            None => (sdr_format, wgpu::SurfaceColorSpace::Auto),
        };
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            width: width.max(1),
            height: height.max(1),
            present_mode: wgpu::PresentMode::AutoVsync,
            desired_maximum_frame_latency: 2,
            alpha_mode: caps.alpha_modes[0],
            view_formats: vec![],
            color_space,
        };
        surface.configure(&gpu.device, &config);
        let canvas = canvas(&gpu, (config.width, config.height));
        let present = Present::new(&gpu, &canvas, format, hdr, false);
        Ok(Renderer {
            surface,
            config,
            gpu,
            canvas,
            present,
            sdr_format,
            hdr_format,
            hdr,
            fresh: true,
            show_damage: std::env::var_os("DFUI_SHOW_DAMAGE").map(|_| 0),
            tinted: false,
            zoom: 1.0,
            window,
        })
    }

    pub fn window(&self) -> &dyn Host {
        &*self.window
    }

    pub fn resize(&mut self, w: u32, h: u32) {
        self.config.width = w.max(1);
        self.config.height = h.max(1);
        self.reconfigure();
    }

    /// Applies `config` and starts over with a new canvas.
    fn reconfigure(&mut self) {
        self.surface.configure(&self.gpu.device, &self.config);
        self.canvas = canvas(&self.gpu, (self.config.width, self.config.height));
        self.present = Present::new(&self.gpu, &self.canvas, self.config.format, self.hdr, false);
        self.fresh = true;
    }

    /// Switches the output to HDR10 when `on` and the screen takes it, else to SDR.
    pub fn set_hdr(&mut self, on: bool) {
        let hdr = on && self.hdr_format.is_some();
        if hdr == self.hdr {
            return;
        }
        self.hdr = hdr;
        (self.config.format, self.config.color_space) = match hdr {
            true => (
                self.hdr_format.unwrap_or(self.sdr_format),
                wgpu::SurfaceColorSpace::Bt2100Pq,
            ),
            false => (self.sdr_format, wgpu::SurfaceColorSpace::Auto),
        };
        HDR.store(hdr, Ordering::Relaxed);
        log::info!(
            "output: {} in {:?}",
            if hdr { "HDR10" } else { "SDR" },
            self.config.format
        );
        self.reconfigure();
    }

    /// GPU time of the most recently measured frame, if timestamp queries are supported.
    pub fn gpu_ms(&self) -> Option<f32> {
        self.gpu.timer.as_ref().map(|t| t.last_ns / 1e6)
    }

    /// Redraws `damage` (logical px; empty redraws nothing), or everything when
    /// `None`.
    pub fn set_zoom(&mut self, zoom: f32) {
        self.zoom = zoom;
    }

    /// With `paced`, an unchanged frame is presented anyway, so the caller's
    /// next paint waits for vsync instead of a timer.
    pub fn render(
        &mut self,
        scene: &Scene,
        text: &mut Text,
        damage: Option<Rect>,
        paced: bool,
    ) -> Outcome {
        let scale = self.window.scale() * self.zoom;
        let viewport = [
            self.config.width as f32 / scale,
            self.config.height as f32 / scale,
        ];
        // Content can lie past the window edge; only what's on screen counts.
        let damage = damage.map(|d| d.intersect(&Rect::new(0.0, 0.0, viewport[0], viewport[1])));
        // The window already shows the canvas: nothing to acquire, draw or present.
        let empty = damage.is_some_and(|d| d.w <= 0.0 || d.h <= 0.0);
        if empty && !self.fresh && !self.tinted && !paced {
            return Outcome::Idle;
        }
        let acquire = web_time::Instant::now();
        let frame = match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(t)
            | wgpu::CurrentSurfaceTexture::Suboptimal(t) => t,
            wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                self.surface.configure(&self.gpu.device, &self.config);
                self.window.request_redraw();
                return Outcome::Failed;
            }
            wgpu::CurrentSurfaceTexture::Timeout => {
                self.window.request_redraw();
                return Outcome::Failed;
            }
            _ => return Outcome::Failed,
        };
        let waited = acquire.elapsed();
        let (w, h) = (self.config.width, self.config.height);
        // Area actually redrawn, physical px; `None` is the whole frame.
        let drawn = damage
            .filter(|_| !self.fresh)
            .map(|d| scissor(d, scale, (w, h)));
        let mut enc = self.gpu.device.create_command_encoder(&Default::default());
        if drawn.is_none_or(|[_, _, sw, sh]| sw > 0 && sh > 0) {
            let view = self.canvas.create_view(&Default::default());
            self.gpu.draw(&mut enc, &view, viewport, scene, text, drawn);
        }
        self.fresh = false;
        // The flash goes on the screen only, so the canvas stays clean and
        // each frame shows just its own damage.
        self.tinted = false;
        let mut tint = None;
        if let Some(n) = &mut self.show_damage
            && drawn.is_none_or(|[_, _, dw, dh]| dw > 0 && dh > 0)
        {
            const TINTS: [u32; 4] = [0xff3b30, 0x34c759, 0x007aff, 0xffcc00];
            *n += 1;
            let color = Color::hex(TINTS[*n % TINTS.len()]).alpha(0.3);
            tint = Some((drawn.unwrap_or([0, 0, w, h]), color));
            // One clean follow-up frame (empty damage) so the tint only flashes.
            self.tinted = true;
            self.window.request_redraw();
        }
        let view = frame.texture.create_view(&Default::default());
        self.gpu.present(&mut enc, &self.present, &view, tint);
        self.gpu.submit(enc);
        self.window.pre_present();
        self.gpu.queue.present(frame);
        Outcome::Presented(waited)
    }
}

/// Offscreen render target with its own device, for snapshots and benches:
/// scenes draw into a canvas and reach the 8-bit target through the same
/// present pass as the screen.
pub(crate) struct Offscreen {
    gpu: Gpu,
    canvas: wgpu::Texture,
    present: Present,
    target: wgpu::Texture,
}

impl Offscreen {
    pub(crate) fn new(size: (u32, u32)) -> Offscreen {
        let make = || {
            let instance = wgpu::Instance::new(
                wgpu::InstanceDescriptor::new_without_display_handle_from_env(),
            );
            let adapter = pollster::block_on(instance.request_adapter(&Default::default()))
                .expect("no GPU adapter");
            let (device, queue) =
                pollster::block_on(request_device(&adapter)).expect("request device");
            (adapter, device, queue)
        };
        // One device for all, so a bitmap uploaded by one draws in the next.
        // Setting it up once also dodges Vulkan drivers (NVIDIA's) that crash
        // creating instances on several threads at once, as parallel tests do.
        #[cfg(not(target_arch = "wasm32"))]
        let (adapter, device, queue) = {
            type Device = (wgpu::Adapter, wgpu::Device, wgpu::Queue);
            static DEVICE: std::sync::OnceLock<Device> = std::sync::OnceLock::new();
            DEVICE.get_or_init(make).clone()
        };
        // The web's GPU types stay on their thread.
        #[cfg(target_arch = "wasm32")]
        let (adapter, device, queue) = make();
        let format = wgpu::TextureFormat::Rgba8Unorm;
        let gpu = Gpu::with_device(device, queue, canvas_format(&adapter));
        let target = gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("offscreen"),
            size: wgpu::Extent3d {
                width: size.0,
                height: size.1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let canvas = canvas(&gpu, size);
        let present = Present::new(&gpu, &canvas, format, false, false);
        Offscreen {
            gpu,
            canvas,
            present,
            target,
        }
    }

    #[cfg(test)]
    pub(crate) fn device(&self) -> (&wgpu::Device, &wgpu::Queue) {
        (&self.gpu.device, &self.gpu.queue)
    }

    /// Presents as an HDR10 screen would get it, PQ codes in the 8-bit target.
    #[cfg(test)]
    pub(crate) fn hdr10(&mut self) {
        self.present = Present::new(
            &self.gpu,
            &self.canvas,
            wgpu::TextureFormat::Rgba8Unorm,
            true,
            false,
        );
    }

    /// Draws into the canvas; [`read`](Self::read) presents it.
    pub(crate) fn draw(
        &mut self,
        scene: &Scene,
        text: &mut Text,
        scale: f32,
        scissor: Option<[u32; 4]>,
    ) {
        let mut enc = self.gpu.device.create_command_encoder(&Default::default());
        self.record(&mut enc, scene, text, scale, scissor);
        self.gpu.submit(enc);
    }

    fn record(
        &mut self,
        enc: &mut wgpu::CommandEncoder,
        scene: &Scene,
        text: &mut Text,
        scale: f32,
        scissor: Option<[u32; 4]>,
    ) {
        let s = self.canvas.size();
        let viewport = [s.width as f32 / scale, s.height as f32 / scale];
        let view = self.canvas.create_view(&Default::default());
        self.gpu.draw(enc, &view, viewport, scene, text, scissor);
    }

    fn present(&mut self, enc: &mut wgpu::CommandEncoder) {
        let view = self.target.create_view(&Default::default());
        self.gpu.present(enc, &self.present, &view, None);
    }

    /// Draws, presents and waits for the GPU; returns the GPU time of both
    /// passes from timestamp queries, or wall time when the adapter lacks them.
    pub(crate) fn timed_draw(
        &mut self,
        scene: &Scene,
        text: &mut Text,
        scale: f32,
        scissor: Option<[u32; 4]>,
    ) -> std::time::Duration {
        let start = web_time::Instant::now();
        let mut enc = self.gpu.device.create_command_encoder(&Default::default());
        self.record(&mut enc, scene, text, scale, scissor);
        self.present(&mut enc);
        self.gpu.submit(enc);
        self.gpu
            .device
            .poll(wgpu::PollType::wait_indefinitely())
            .expect("poll");
        let wall = start.elapsed();
        self.gpu.collect_timer();
        match &self.gpu.timer {
            Some(t) => std::time::Duration::from_nanos(t.last_ns as u64),
            None => wall,
        }
    }

    /// Presents the canvas and reads it back as sRGB RGBA8.
    pub(crate) fn read(&mut self) -> Pixels {
        let mut enc = self.gpu.device.create_command_encoder(&Default::default());
        self.present(&mut enc);
        self.gpu.submit(enc);
        read_texture(&self.gpu.device, &self.gpu.queue, &self.target)
    }
}

/// Reads an RGBA8 texture back to the CPU.
pub(crate) fn read_texture(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    target: &wgpu::Texture,
) -> Pixels {
    let s = target.size();
    let (w, h) = (s.width, s.height);
    let row = (w * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
    let buf = device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: (row * h) as u64,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut enc = device.create_command_encoder(&Default::default());
    enc.copy_texture_to_buffer(
        target.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &buf,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(row),
                rows_per_image: None,
            },
        },
        wgpu::Extent3d {
            width: w,
            height: h,
            depth_or_array_layers: 1,
        },
    );
    queue.submit([enc.finish()]);
    buf.slice(..)
        .map_async(wgpu::MapMode::Read, |r| r.expect("map readback"));
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .expect("poll");
    let data = buf.slice(..).get_mapped_range().expect("mapped range");
    let mut rgba = vec![0; (w * h * 4) as usize];
    for y in 0..h {
        let src = &data[(y * row) as usize..][..(w * 4) as usize];
        rgba[(y * w * 4) as usize..][..(w * 4) as usize].copy_from_slice(src);
    }
    Pixels {
        width: w,
        height: h,
        rgba,
    }
}

/// Draws scenes with someone else's device into their texture, e.g. a game's.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) struct Embed {
    gpu: Gpu,
    canvas: wgpu::Texture,
    present: Present,
    format: wgpu::TextureFormat,
}

#[cfg(not(target_arch = "wasm32"))]
impl Embed {
    /// `format` is the target's; sRGB targets get linear values.
    pub(crate) fn new(
        device: wgpu::Device,
        queue: wgpu::Queue,
        format: wgpu::TextureFormat,
        size: (u32, u32),
    ) -> Embed {
        #[cfg(not(target_arch = "wasm32"))]
        {
            *shared() = Some(Shared {
                instance: None,
                adapter: None,
                device: device.clone(),
                queue: queue.clone(),
            });
        }
        let mut gpu = Gpu::with_device(device, queue, wgpu::TextureFormat::Rgba16Float);
        // Its readback rides on our submits; the host submits here.
        gpu.timer = None;
        let canvas = canvas(&gpu, (size.0.max(1), size.1.max(1)));
        let present = Present::new(&gpu, &canvas, format, false, true);
        Embed {
            gpu,
            canvas,
            present,
            format,
        }
    }

    /// Physical px.
    pub(crate) fn resize(&mut self, (w, h): (u32, u32)) {
        let s = self.canvas.size();
        if (s.width, s.height) == (w.max(1), h.max(1)) {
            return;
        }
        self.canvas = canvas(&self.gpu, (w.max(1), h.max(1)));
        self.present = Present::new(&self.gpu, &self.canvas, self.format, false, true);
    }

    /// Records the scene into `enc`; the target must be the size given to `resize`.
    pub(crate) fn render(
        &mut self,
        enc: &mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
        scene: &Scene,
        text: &mut Text,
        scale: f32,
    ) {
        let s = self.canvas.size();
        let viewport = [s.width as f32 / scale, s.height as f32 / scale];
        let view = self.canvas.create_view(&Default::default());
        self.gpu.draw(enc, &view, viewport, scene, text, None);
        self.gpu.present(enc, &self.present, target, None);
    }
}

/// Renders scenes offscreen in order, each optionally scissored, and reads
/// the result back as sRGB RGBA8.
pub(crate) fn render_offscreen(
    passes: &[(&Scene, Option<[u32; 4]>)],
    text: &mut Text,
    size: (u32, u32),
    scale: f32,
) -> Pixels {
    let mut off = Offscreen::new(size);
    for &(scene, scissor) in passes {
        off.draw(scene, text, scale, scissor);
    }
    off.read()
}
