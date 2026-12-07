//! wgpu 2B harita çizimi: tek tam ekran geçiş, sahiplik ve arazi dokuları.
//!
//! Sahiplik dokusu çekirdekten gelen `u16` diliminden yüklenir. Sınırlar,
//! kıyılar ve yükseklik gölgelemesi parça gölgelendiricide hesaplanır; böylece
//! milyonlarca kare için tek çizim çağrısı yeter.

use std::sync::Arc;

use glam::Vec2;
use wgpu::util::DeviceExt;
use winit::window::Window;

pub const MAX_PLAYERS: usize = 32;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct CamUniform {
    center: [f32; 2],
    pixels_per_tile: f32,
    time: f32,
    viewport: [f32; 2],
    map_size: [f32; 2],
    palette: [[f32; 4]; MAX_PLAYERS],
}

#[derive(Clone, Debug)]
pub struct Camera {
    pub center: Vec2,
    pub pixels_per_tile: f32,
    pub viewport: Vec2,
    pub map_size: Vec2,
}

impl Camera {
    pub fn new(map_size: Vec2) -> Self {
        Self {
            center: map_size * 0.5,
            pixels_per_tile: 2.0,
            viewport: Vec2::new(1280.0, 720.0),
            map_size,
        }
    }

    pub fn clamp(&mut self) {
        self.pixels_per_tile = self.pixels_per_tile.clamp(0.05, 64.0);
        let half = self.viewport * 0.5 / self.pixels_per_tile;
        let min = half.min(self.map_size * 0.5);
        let max = (self.map_size - half).max(min);
        self.center = self.center.clamp(min, max);
        if self.map_size.x * self.pixels_per_tile < self.viewport.x {
            self.center.x = self.map_size.x * 0.5;
        }
        if self.map_size.y * self.pixels_per_tile < self.viewport.y {
            self.center.y = self.map_size.y * 0.5;
        }
    }

    pub fn pan(&mut self, delta_px: Vec2) {
        self.center -= delta_px / self.pixels_per_tile;
        self.clamp();
    }

    pub fn zoom_at(&mut self, factor: f32, cursor_px: Vec2) {
        let before = self.screen_to_world(cursor_px);
        self.pixels_per_tile = (self.pixels_per_tile * factor).clamp(0.05, 64.0);
        let after = self.screen_to_world(cursor_px);
        self.center += before - after;
        self.clamp();
    }

    pub fn screen_to_world(&self, px: Vec2) -> Vec2 {
        self.center + (px - self.viewport * 0.5) / self.pixels_per_tile
    }

    pub fn world_to_screen(&self, world: Vec2) -> Vec2 {
        (world - self.center) * self.pixels_per_tile + self.viewport * 0.5
    }
}

#[derive(Debug)]
pub enum DrawError {
    Validation,
    Skip,
}

impl std::fmt::Display for DrawError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "yüzey doğrulama hatası")
    }
}

impl std::error::Error for DrawError {}

pub struct Gfx {
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    pipeline: wgpu::RenderPipeline,
    bind_layout: wgpu::BindGroupLayout,
    bind_group: wgpu::BindGroup,
    cam_buf: wgpu::Buffer,
    owner_tex: Option<wgpu::Texture>,
    terrain_tex: Option<wgpu::Texture>,
    pub size: (u32, u32),
    map_size: (u32, u32),
    palette: [[f32; 4]; MAX_PLAYERS],
    clear: wgpu::Color,
}

impl Gfx {
    pub async fn new(window: Arc<Window>) -> anyhow::Result<Self> {
        let size = window.inner_size();
        let mut desc = wgpu::InstanceDescriptor::new_without_display_handle();
        desc.backends =
            wgpu::Backends::from_env().unwrap_or(wgpu::Backends::VULKAN | wgpu::Backends::GL);
        let instance = wgpu::Instance::new(desc);
        let surface = instance.create_surface(window)?;
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                force_fallback_adapter: false,
                compatible_surface: Some(&surface),
                ..Default::default()
            })
            .await?;
        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor {
                label: Some("pbattle"),
                required_features: wgpu::Features::empty(),
                required_limits: wgpu::Limits::default(),
                ..Default::default()
            })
            .await?;

        let caps = surface.get_capabilities(&adapter);
        let format = caps
            .formats
            .iter()
            .copied()
            .find(|f| f.is_srgb())
            .unwrap_or(caps.formats[0]);
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            width: size.width.max(1),
            height: size.height.max(1),
            present_mode: caps.present_modes[0],
            alpha_mode: caps.alpha_modes[0],
            view_formats: vec![],
            desired_maximum_frame_latency: 2,
            color_space: wgpu::SurfaceColorSpace::Auto,
        };
        surface.configure(&device, &config);

        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("map"),
            source: wgpu::ShaderSource::Wgsl(include_str!("map.wgsl").into()),
        });

        let bind_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("map"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Uint,
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Uint,
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
            ],
        });

        let cam_buf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("cam"),
            contents: bytemuck::bytes_of(&CamUniform {
                center: [0.0; 2],
                pixels_per_tile: 1.0,
                time: 0.0,
                viewport: [1.0; 2],
                map_size: [1.0; 2],
                palette: [[0.0; 4]; MAX_PLAYERS],
            }),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });

        let dummy = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("dummy"),
            size: wgpu::Extent3d {
                width: 1,
                height: 1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::R16Uint,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let dummy_view = dummy.create_view(&wgpu::TextureViewDescriptor::default());

        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("map"),
            layout: &bind_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: cam_buf.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&dummy_view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(&dummy_view),
                },
            ],
        });

        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("map"),
            bind_group_layouts: &[Some(&bind_layout)],
            immediate_size: 0,
        });

        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("map"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                buffers: &[],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });

        Ok(Self {
            surface,
            device,
            queue,
            config,
            pipeline,
            bind_layout,
            bind_group,
            cam_buf,
            owner_tex: None,
            terrain_tex: None,
            size: (size.width.max(1), size.height.max(1)),
            map_size: (1, 1),
            palette: [[0.0; 4]; MAX_PLAYERS],
            clear: wgpu::Color {
                r: 0.02,
                g: 0.04,
                b: 0.07,
                a: 1.0,
            },
        })
    }

    pub fn resize(&mut self, w: u32, h: u32) {
        if w == 0 || h == 0 {
            return;
        }
        self.size = (w, h);
        self.config.width = w;
        self.config.height = h;
        self.surface.configure(&self.device, &self.config);
    }

    pub fn set_map(&mut self, map: &pbattle_map::Map) {
        self.map_size = (map.width(), map.height());
        let size = wgpu::Extent3d {
            width: map.width(),
            height: map.height(),
            depth_or_array_layers: 1,
        };
        let owner = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("owner"),
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::R16Uint,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let terrain = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("terrain"),
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::R8Uint,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let row = align(map.width() as usize, 256);
        let mut tdata = vec![0u8; row * map.height() as usize];
        for y in 0..map.height() as usize {
            let src = y * map.width() as usize;
            tdata[y * row..y * row + map.width() as usize]
                .copy_from_slice(&terrain_bytes(map)[src..src + map.width() as usize]);
        }
        self.queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &terrain,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &tdata,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(row as u32),
                rows_per_image: Some(map.height()),
            },
            size,
        );

        let owner_view = owner.create_view(&wgpu::TextureViewDescriptor::default());
        let terrain_view = terrain.create_view(&wgpu::TextureViewDescriptor::default());
        self.bind_group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("map"),
            layout: &self.bind_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: self.cam_buf.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&owner_view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(&terrain_view),
                },
            ],
        });
        self.owner_tex = Some(owner);
        self.terrain_tex = Some(terrain);
    }

    pub fn upload_owners(&mut self, owners: &[u16]) {
        let Some(tex) = &self.owner_tex else { return };
        let (w, h) = self.map_size;
        let row = align(w as usize * 2, 256);
        let mut data = vec![0u8; row * h as usize];
        for y in 0..h as usize {
            for x in 0..w as usize {
                let raw = owners[y * w as usize + x];
                let v = if raw == u16::MAX { 0u16 } else { raw + 1 }.to_le_bytes();
                let i = y * row + x * 2;
                data[i..i + 2].copy_from_slice(&v);
            }
        }
        self.queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: tex,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &data,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(row as u32),
                rows_per_image: Some(h),
            },
            wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
        );
    }

    /// Renkleri sRGB'den doğrusal uzaya çevirip paleti tazeler.
    pub fn set_palette(&mut self, colors: &[u32]) {
        for (i, &c) in colors.iter().take(MAX_PLAYERS).enumerate() {
            let r = ((c >> 16) & 0xff) as f32 / 255.0;
            let g = ((c >> 8) & 0xff) as f32 / 255.0;
            let b = (c & 0xff) as f32 / 255.0;
            self.palette[i] = [r.powf(2.2), g.powf(2.2), b.powf(2.2), 1.0];
        }
    }

    pub fn begin_frame(&mut self) -> Result<Frame, DrawError> {
        let tex = match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(t)
            | wgpu::CurrentSurfaceTexture::Suboptimal(t) => t,
            wgpu::CurrentSurfaceTexture::Timeout | wgpu::CurrentSurfaceTexture::Occluded => {
                return Err(DrawError::Skip);
            }
            wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                self.surface.configure(&self.device, &self.config);
                return Err(DrawError::Skip);
            }
            wgpu::CurrentSurfaceTexture::Validation => return Err(DrawError::Validation),
        };
        let view = tex
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());
        Ok(Frame { tex, view })
    }

    pub fn map_commands(&mut self, frame: &Frame, cam: &Camera, time: f32) -> wgpu::CommandBuffer {
        let uniform = CamUniform {
            center: cam.center.into(),
            pixels_per_tile: cam.pixels_per_tile,
            time,
            viewport: cam.viewport.into(),
            map_size: [self.map_size.0 as f32, self.map_size.1 as f32],
            palette: self.palette,
        };
        self.queue
            .write_buffer(&self.cam_buf, 0, bytemuck::bytes_of(&uniform));

        let mut enc = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("frame"),
            });
        {
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("map"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &frame.view,
                    resolve_target: None,
                    depth_slice: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(self.clear),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &self.bind_group, &[]);
            pass.draw(0..3, 0..1);
        }
        enc.finish()
    }

    pub fn ui_encoder(&mut self) -> wgpu::CommandEncoder {
        self.device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("ui") })
    }

    pub fn device(&self) -> &wgpu::Device {
        &self.device
    }

    pub fn queue(&self) -> &wgpu::Queue {
        &self.queue
    }

    pub fn format(&self) -> wgpu::TextureFormat {
        self.config.format
    }

    pub fn present(&self, frame: Frame) {
        self.queue.present(frame.tex);
    }
}

pub struct Frame {
    tex: wgpu::SurfaceTexture,
    pub view: wgpu::TextureView,
}

fn terrain_bytes(map: &pbattle_map::Map) -> &[u8] {
    map.raw_slice()
}

fn align(v: usize, a: usize) -> usize {
    v.div_ceil(a) * a
}

/// Egui küçük haritası için RGBA8 tampon.
pub fn minimap_rgba(game: &pbattle_core::Game, max_w: u32) -> (Vec<u8>, u32, u32) {
    let map = &game.map;
    let scale = (map.width() as f32 / max_w as f32).max(1.0);
    let w = (map.width() as f32 / scale).round().max(1.0) as u32;
    let h = (map.height() as f32 / scale).round().max(1.0) as u32;
    let mut px = vec![0u8; (w * h * 4) as usize];
    for y in 0..h {
        for x in 0..w {
            let sx = (x as f32 * scale) as u32;
            let sy = (y as f32 * scale) as u32;
            let t = map.idx(sx.min(map.width() - 1), sy.min(map.height() - 1));
            let (r, g, b) = if map.is_water(t) {
                (16, 32, 50)
            } else if map.is_impassable(t) {
                (60, 60, 60)
            } else if let Some(owner) = game.owner_at(t) {
                let c = game.player(owner).map(|p| p.color).unwrap_or(0xffffff);
                (
                    ((c >> 16) & 0xff) as u8,
                    ((c >> 8) & 0xff) as u8,
                    (c & 0xff) as u8,
                )
            } else {
                (110, 120, 80)
            };
            let i = ((y * w + x) * 4) as usize;
            px[i] = r;
            px[i + 1] = g;
            px[i + 2] = b;
            px[i + 3] = 255;
        }
    }
    (px, w, h)
}
