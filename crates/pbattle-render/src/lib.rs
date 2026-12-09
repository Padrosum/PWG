//! wgpu 2B harita çizimi: sahiplik ve arazi dokularından tek tam ekran geçiş.
//!
//! Harita, arayüzle aynı `wgpu::Device` üzerinde ekran dışı bir RGBA8
//! dokusuna çizilir; arayüz bu dokuyu görüntü olarak gösterir. Sınırlar,
//! kıyılar ve vurgu parça gölgelendiricide hesaplanır.

use glam::Vec2;
use pbattle_map::Map;

pub use wgpu;

pub const MAX_PLAYERS: usize = 32;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct CamUniform {
    center: [f32; 2],
    pixels_per_tile: f32,
    time: f32,
    viewport: [f32; 2],
    map_size: [f32; 2],
    hover: u32,
    me: u32,
    flags: u32,
    relief: f32,
    palette: [[f32; 4]; MAX_PLAYERS],
    /// x: ülke dolgu yoğunluğu, y: nehir görünürlüğü, z: şimdiki tick
    /// damgası (kesirli), w: hareket düzeyi (0 kapalı, 1 sade, 2 tam).
    extra: [f32; 4],
}

/// Görüntü ayarları (ayarlar menüsünden).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RenderOptions {
    /// Kabartma gölgesinin gücü, 0-1.
    pub relief: f32,
    /// Ülke renginin araziyi örtme oranı, 0-1.
    pub fill: f32,
    /// Eş yükselti çizgileri.
    pub contours: bool,
    /// Yakın planda kare ızgarası.
    pub grid: bool,
    /// Nehirleri çiz.
    pub rivers: bool,
    /// Hareket düzeyi: 0 kapalı, 1 sade (fetih parıltısı), 2 tam (deniz de).
    pub motion: u8,
}

impl Default for RenderOptions {
    fn default() -> Self {
        Self {
            relief: 0.85,
            fill: 0.68,
            contours: true,
            grid: true,
            rivers: true,
            motion: 2,
        }
    }
}

impl RenderOptions {
    fn flags(&self) -> u32 {
        u32::from(self.contours) | u32::from(self.grid) << 1 | u32::from(self.rivers) << 2
    }
}

/// Merkez + kare başına piksel. Tüm koordinatlar fiziksel pikseldir.
#[derive(Clone, Debug)]
pub struct Camera {
    pub center: Vec2,
    pub pixels_per_tile: f32,
    pub viewport: Vec2,
    pub map_size: Vec2,
}

impl Camera {
    pub fn new(map_size: Vec2, viewport: Vec2) -> Self {
        let mut c = Self {
            center: map_size * 0.5,
            pixels_per_tile: 1.0,
            viewport,
            map_size,
        };
        c.fit();
        c
    }

    /// Haritanın tamamını görünüme sığdırır.
    pub fn fit(&mut self) {
        let s = (self.viewport / self.map_size).min_element();
        self.pixels_per_tile = s * 0.95;
        self.center = self.map_size * 0.5;
        self.clamp();
    }

    pub fn min_zoom(&self) -> f32 {
        (self.viewport / self.map_size).min_element() * 0.5
    }

    pub fn clamp(&mut self) {
        self.pixels_per_tile = self.pixels_per_tile.clamp(self.min_zoom(), 48.0);
        self.center = self.center.clamp(Vec2::ZERO, self.map_size);
    }

    pub fn pan(&mut self, delta_px: Vec2) {
        self.center -= delta_px / self.pixels_per_tile;
        self.clamp();
    }

    pub fn zoom_at(&mut self, factor: f32, cursor_px: Vec2) {
        let before = self.screen_to_world(cursor_px);
        self.pixels_per_tile *= factor;
        self.clamp();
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

pub struct MapRenderer {
    device: wgpu::Device,
    queue: wgpu::Queue,
    pipeline: wgpu::RenderPipeline,
    bind_layout: wgpu::BindGroupLayout,
    bind_group: Option<wgpu::BindGroup>,
    cam_buf: wgpu::Buffer,
    pub options: RenderOptions,
    /// Duvar saati (sn), deniz dalgası için.
    pub time: f32,
    /// Şimdiki tick damgası (`Game::stamp`) artı tick kesri; fetih parıltısı için.
    pub tick_stamp: f32,
    owner_tex: Option<wgpu::Texture>,
    changed_tex: Option<wgpu::Texture>,
    fallout_tex: Option<wgpu::Texture>,
    target: Option<wgpu::Texture>,
    map_size: (u32, u32),
    palette: [[f32; 4]; MAX_PLAYERS],
}

impl MapRenderer {
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("map"),
            source: wgpu::ShaderSource::Wgsl(include_str!("map.wgsl").into()),
        });
        let uint_tex = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Uint,
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        };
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
                uint_tex(1),
                uint_tex(2),
                uint_tex(3),
                uint_tex(4),
            ],
        });
        let cam_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("cam"),
            size: std::mem::size_of::<CamUniform>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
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
                    format: wgpu::TextureFormat::Rgba8Unorm,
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
        Self {
            device: device.clone(),
            queue: queue.clone(),
            pipeline,
            bind_layout,
            bind_group: None,
            cam_buf,
            options: RenderOptions::default(),
            time: 0.0,
            tick_stamp: 0.0,
            owner_tex: None,
            changed_tex: None,
            fallout_tex: None,
            target: None,
            map_size: (1, 1),
            palette: [[0.0; 4]; MAX_PLAYERS],
        }
    }

    fn uint_texture(&self, label: &str, map: &Map, format: wgpu::TextureFormat) -> wgpu::Texture {
        self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some(label),
            size: wgpu::Extent3d {
                width: map.width(),
                height: map.height(),
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        })
    }

    fn write(&self, tex: &wgpu::Texture, bytes: &[u8], bytes_per_row: u32) {
        let (w, h) = self.map_size;
        self.queue.write_texture(
            tex.as_image_copy(),
            bytes,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(bytes_per_row),
                rows_per_image: Some(h),
            },
            wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
        );
    }

    pub fn set_map(&mut self, map: &Map) {
        self.map_size = (map.width(), map.height());
        let owner = self.uint_texture("owner", map, wgpu::TextureFormat::R16Uint);
        let terrain = self.uint_texture("terrain", map, wgpu::TextureFormat::R8Uint);
        self.write(&terrain, map.raw_slice(), map.width());
        let changed = self.uint_texture("changed", map, wgpu::TextureFormat::R16Uint);
        self.write(
            &changed,
            bytemuck::cast_slice(&vec![0u16; map.len()]),
            map.width() * 2,
        );
        self.write(
            &owner,
            bytemuck::cast_slice(&vec![u16::MAX; map.len()]),
            map.width() * 2,
        );
        let fallout = self.uint_texture("fallout", map, wgpu::TextureFormat::R8Uint);
        self.write(&fallout, &vec![0u8; map.len()], map.width());
        let view = |t: &wgpu::Texture| t.create_view(&wgpu::TextureViewDescriptor::default());
        self.bind_group = Some(self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("map"),
            layout: &self.bind_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: self.cam_buf.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&view(&owner)),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(&view(&terrain)),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::TextureView(&view(&changed)),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: wgpu::BindingResource::TextureView(&view(&fallout)),
                },
            ],
        }));
        self.owner_tex = Some(owner);
        self.changed_tex = Some(changed);
        self.fallout_tex = Some(fallout);
    }

    /// Çekirdeğin sahiplik dizisini olduğu gibi yükler (`u16::MAX` = tarafsız).
    pub fn upload_owners(&mut self, owners: &[u16]) {
        if let Some(tex) = &self.owner_tex {
            self.write(tex, bytemuck::cast_slice(owners), self.map_size.0 * 2);
        }
    }

    /// Kare başına son el değiştirme damgaları (`Game::change_stamps`).
    /// Boş ya da boyu tutmayan dizi yok sayılır.
    pub fn upload_changes(&mut self, stamps: &[u16]) {
        let (w, h) = self.map_size;
        if stamps.len() != (w * h) as usize {
            return;
        }
        if let Some(tex) = &self.changed_tex {
            self.write(tex, bytemuck::cast_slice(stamps), w * 2);
        }
    }

    /// Kare başına serpinti düzeyi (0-255, `Game::fallout_bytes`).
    pub fn upload_fallout(&mut self, levels: &[u8]) {
        let (w, h) = self.map_size;
        if levels.len() != (w * h) as usize {
            return;
        }
        if let Some(tex) = &self.fallout_tex {
            self.write(tex, levels, w);
        }
    }

    pub fn set_palette(&mut self, colors: &[u32]) {
        for (slot, &c) in self.palette.iter_mut().zip(colors) {
            let ch = |s: u32| (((c >> s) & 0xff) as f32 / 255.0).powf(2.2);
            *slot = [ch(16), ch(8), ch(0), 1.0];
        }
    }

    /// Haritayı çizer. Hedef doku yeniden oluşturulduysa onu döndürür; çağıran
    /// yeni dokuyu arayüze vermelidir.
    pub fn render(
        &mut self,
        cam: &Camera,
        size: (u32, u32),
        hover: Option<u16>,
        me: u16,
    ) -> Option<wgpu::Texture> {
        let bind_group = self.bind_group.as_ref()?;
        let (w, h) = (size.0.max(1), size.1.max(1));
        let mut fresh = None;
        if self
            .target
            .as_ref()
            .is_none_or(|t| t.width() != w || t.height() != h)
        {
            let t = self.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("map-target"),
                size: wgpu::Extent3d {
                    width: w,
                    height: h,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8Unorm,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::TEXTURE_BINDING
                    | wgpu::TextureUsages::COPY_SRC,
                view_formats: &[],
            });
            self.target = Some(t.clone());
            fresh = Some(t);
        }
        let target = self.target.as_ref()?;

        let uniform = CamUniform {
            center: cam.center.into(),
            pixels_per_tile: cam.pixels_per_tile,
            time: self.time,
            viewport: [w as f32, h as f32],
            map_size: [self.map_size.0 as f32, self.map_size.1 as f32],
            hover: hover.map_or(u32::MAX, u32::from),
            me: me as u32,
            flags: self.options.flags(),
            relief: self.options.relief,
            palette: self.palette,
            extra: [
                self.options.fill,
                f32::from(u8::from(self.options.rivers)),
                self.tick_stamp,
                f32::from(self.options.motion),
            ],
        };
        self.queue
            .write_buffer(&self.cam_buf, 0, bytemuck::bytes_of(&uniform));

        let view = target.create_view(&wgpu::TextureViewDescriptor::default());
        let mut enc = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("map") });
        {
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("map"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    resolve_target: None,
                    depth_slice: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, bind_group, &[]);
            pass.draw(0..3, 0..1);
        }
        self.queue.submit(Some(enc.finish()));
        fresh
    }
}

/// Küçük harita için RGBA8 tampon (en fazla `max_w` piksel genişlik).
pub fn minimap_rgba(game: &pbattle_core::Game, max_w: u32) -> (Vec<u8>, u32, u32) {
    let map = &game.map;
    let scale = (map.width() as f32 / max_w as f32).max(1.0);
    let w = (map.width() as f32 / scale).round().max(1.0) as u32;
    let h = (map.height() as f32 / scale).round().max(1.0) as u32;
    let mut px = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        for x in 0..w {
            let sx = ((x as f32 * scale) as u32).min(map.width() - 1);
            let sy = ((y as f32 * scale) as u32).min(map.height() - 1);
            let t = map.idx(sx, sy);
            let c = if map.is_water(t) {
                0x1a2a38
            } else if let Some(owner) = game.owner_at(t) {
                game.player(owner).map_or(0xffffff, |p| p.color)
            } else if map.is_impassable(t) {
                0x48463f
            } else if map.is_river(t) {
                0x3f6f86
            } else {
                0x8a8f70
            };
            px.extend_from_slice(&[(c >> 16) as u8, (c >> 8) as u8, c as u8, 255]);
        }
    }
    // Gemileri küçük haritada parlak noktalar olarak göster.
    for s in game.ships() {
        let cx = ((s.x / scale).round() as i32).clamp(0, w as i32 - 1);
        let cy = ((s.y / scale).round() as i32).clamp(0, h as i32 - 1);
        let owner_c = game.player(s.owner).map_or(0xffffff, |p| p.color);
        let warship = s.is_warship();
        for dy in -1i32..=1 {
            for dx in -1i32..=1 {
                if !warship && dx.abs() + dy.abs() > 1 {
                    continue;
                }
                let x = cx + dx;
                let y = cy + dy;
                if x < 0 || y < 0 || x >= w as i32 || y >= h as i32 {
                    continue;
                }
                let c = if dx == 0 && dy == 0 {
                    0xf5f1e8
                } else {
                    owner_c
                };
                let idx = ((y as u32 * w + x as u32) * 4) as usize;
                px[idx] = (c >> 16) as u8;
                px[idx + 1] = (c >> 8) as u8;
                px[idx + 2] = c as u8;
                px[idx + 3] = 255;
            }
        }
    }
    (px, w, h)
}
