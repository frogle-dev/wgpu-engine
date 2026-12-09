use std::{process::ExitCode};

use glam::{Vec2, vec2, Vec3, Vec4};
use wgpu::util::DeviceExt;

use wgpu_engine::{
    app::{Handler, run},
    error::GpuError,
    gpu_util::storage_upload,
};

use encase::ShaderType;

use web_time::Instant;

#[cfg(target_arch = "wasm32")]
use wasm_bindgen::prelude::*;

struct Settings {
    addr_mode_u: wgpu::AddressMode,
    addr_mode_v: wgpu::AddressMode,
    mag_filter: wgpu::FilterMode,
    min_filter: wgpu::FilterMode,
}

#[derive(ShaderType)]
struct Uniforms {
    scale: Vec2,
    offset: Vec2,
}

/// tl - top left pixel
/// tr - top right pixel
/// bl - bottom left pixel
/// br - bottom right pixel
/// the colors of these 4 pixels are blended into 1 color
fn bilinear_filter(tl: Vec3, tr: Vec3, bl: Vec3, br: Vec3, t1: f32, t2: f32) -> Vec3 {
    let t = tl.lerp(tr, t1);
    let b = bl.lerp(br, t1);

    t.lerp(b, t2)
}

/// format: rgba8unorm
fn create_next_mip_level(data: &[Vec3], width: usize, height: usize) -> (&[Vec3], usize, usize) {
    let dst_width = (width / 2).max(1);
    let dst_height = (height / 2).max(1);
    let mut dst = vec![Vec3::ZERO; dst_width * dst_height];

    let get_src_pixel = |x: usize, y: usize| {
        let idx = y * width + x;

        data[idx]
    };

    for y in 0..height {
        for x in 0..width {
            let u = (x as f32 + 0.5) / dst_width as f32;
            let v = (y as f32 + 0.5) / dst_height as f32;

            let su = u * width as f32 - 0.5;
            let sv = v * height as f32 - 0.5;

            let tx = su as usize;
            let ty = sv as usize;

            let t1 = su % 1.0;
            let t2 = sv % 1.0;

            let tl = get_src_pixel(tx + 0, ty + 0);
            let tr = get_src_pixel(tx + 1, ty + 0);
            let bl = get_src_pixel(tx + 0, ty + 1);
            let br = get_src_pixel(tx + 1, ty + 1);

            let dst_idx = y * dst_width + x;
            dst[dst_idx] = bilinear_filter(tl, tr, bl, br, t1, t2);
        }
    }

    (data, dst_width, dst_height)
}

fn generate_mipmaps(data: &[Vec3], width: usize) {
    let height = data.len() / width;

    let mut 

    while 
}

struct Example {
    render_tex_pipeline: wgpu::RenderPipeline,
    render_tex_view: wgpu::TextureView,
    render_bind_group: wgpu::BindGroup,

    uniform_buf: wgpu::Buffer,

    render_pipeline: wgpu::RenderPipeline,
    bind_groups: [wgpu::BindGroup; 16],
    settings: Settings,

    instant: Instant,
}

impl Handler for Example {
    fn start(state: &wgpu_engine::State) -> Result<Self, GpuError> {
        let tex_shader = state
            .device
            .create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("Textures shader"),
                source: wgpu::ShaderSource::Wgsl(include_str!("./textures.wgsl").into()),
            });

        let render_pipeline =
            state
                .device
                .create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                    label: Some("textures render pipeline"),
                    layout: None,
                    vertex: wgpu::VertexState {
                        module: &tex_shader,
                        entry_point: None, // None: must be one vertex entry point
                        compilation_options: Default::default(),
                        buffers: &[],
                    },
                    fragment: Some(wgpu::FragmentState {
                        module: &tex_shader,
                        entry_point: None,
                        compilation_options: Default::default(),
                        targets: &[Some(wgpu::ColorTargetState {
                            format: state.surface_format,
                            blend: None,
                            write_mask: Default::default(),
                        })],
                    }),
                    primitive: Default::default(),
                    depth_stencil: None,
                    multisample: Default::default(),
                    multiview_mask: None,
                    cache: None,
                });

        let render_tex_shader = state
            .device
            .create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("render tex shader"),
                source: wgpu::ShaderSource::Wgsl(include_str!("./render_tex.wgsl").into()),
            });

        let render_tex_pipeline =
            state
                .device
                .create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                    label: Some("textures render pipeline"),
                    layout: None,
                    vertex: wgpu::VertexState {
                        module: &render_tex_shader,
                        entry_point: None, // None: must be one vertex entry point
                        compilation_options: Default::default(),
                        buffers: &[],
                    },
                    fragment: Some(wgpu::FragmentState {
                        module: &render_tex_shader,
                        entry_point: None,
                        compilation_options: Default::default(),
                        targets: &[Some(wgpu::ColorTargetState {
                            format: state.surface_format,
                            blend: None,
                            write_mask: Default::default(),
                        })],
                    }),
                    primitive: Default::default(),
                    depth_stencil: None,
                    multisample: Default::default(),
                    multiview_mask: None,
                    cache: None,
                });

        const TEX_WIDTH: usize = 5;
        const TEX_HEIGHT: usize = 7;

        let r = [255_u8, 0, 0, 255];
        let y = [255_u8, 255, 0, 255];
        let b = [0_u8, 0, 255, 255];

        #[rustfmt::skip]
        let tex_data: [_; TEX_WIDTH * TEX_HEIGHT] = [
            b, r, r, r, r, 
            r, y, y, y, r,
            r, y, r, r, r,
            r, y, y, r, r,
            r, y, r, r, r,
            r, y, r, r, r,
            r, r, r, r, r,
        ];

        let extent = wgpu::Extent3d {
                width: TEX_WIDTH as u32,
                height: TEX_HEIGHT as u32,
                depth_or_array_layers: 1,
            };

        let texture = state.device.create_texture_with_data(&state.queue ,&wgpu::TextureDescriptor {
            label: Some("simple tex"),
            dimension: wgpu::TextureDimension::D2,
            size: extent,
            mip_level_count: 1,
            sample_count: 1,
            format: wgpu::TextureFormat::Rgba8Unorm,
            view_formats: &[],
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        }, wgpu::util::TextureDataOrder::MipMajor, bytemuck::cast_slice(&tex_data));

        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());

        let uniform_buf = state.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("uniforms for moving tex"),
            size: Uniforms::min_size().get(),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let bind_groups: [wgpu::BindGroup; 16] = std::array::from_fn(|i| {
            let sampler = state.device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("sampler"),
                address_mode_u: if i & 1 == 1 { wgpu::AddressMode::Repeat } else { wgpu::AddressMode::ClampToEdge },
                address_mode_v: if i & 2 == 2 { wgpu::AddressMode::Repeat } else { wgpu::AddressMode::ClampToEdge },
                mag_filter: if i & 4 == 4 { wgpu::FilterMode::Linear } else { wgpu::FilterMode::Nearest },
                min_filter: if i & 8 == 8 { wgpu::FilterMode::Linear } else { wgpu::FilterMode::Nearest },
                ..Default::default()
            });

            state.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some(&format!("Textures bind group {i}")),
                layout: &render_pipeline.get_bind_group_layout(0),
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0, resource: wgpu::BindingResource::Sampler(&sampler),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1, resource: wgpu::BindingResource::TextureView(&view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2, resource: uniform_buf.as_entire_binding(),
                    },
                ],
            })
        });

        let window_size = state.window.inner_size();

        let render_tex = state.device.create_texture(&wgpu::TextureDescriptor{
            label: Some("low res render tex"),
            dimension: wgpu::TextureDimension::D2,
            size: wgpu::Extent3d {
                width: window_size.width / 64,
                height: window_size.height / 64,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            format: state.surface_format,
            view_formats: &[],
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
        });

        let render_tex_view = render_tex.create_view(&wgpu::TextureViewDescriptor::default());

        let render_sampler = state.device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("render tex sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Nearest,
            ..Default::default()
        });

        let render_bind_group = state.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("render_bind_group"),
            layout: &render_tex_pipeline.get_bind_group_layout(0),
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0, resource: wgpu::BindingResource::Sampler(&render_sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 1, resource: wgpu::BindingResource::TextureView(&render_tex_view),
                }
            ],
        });

        let settings = Settings {
            addr_mode_u: wgpu::AddressMode::Repeat,
            addr_mode_v: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear, 
        };

        Ok(Self {
            render_tex_pipeline,
            render_tex_view,
            render_bind_group,

            uniform_buf,

            render_pipeline,
            bind_groups,
            settings,

            instant: Instant::now(),
        })
    }

    fn render(&mut self, state: &mut wgpu_engine::State) -> Result<(), GpuError> {
        let clear_color = wgpu::Color {
            r: 0.5,
            g: 0.4,
            b: 0.7,
            a: 1.0,
        };

        let time = self.instant.elapsed().as_secs_f32();

        let win_size = state.window.inner_size();
        let uniforms = Uniforms {
            scale: vec2(4.0 / (win_size.width / 64) as f32, 4.0 / (win_size.height / 64) as f32),
            offset: vec2((time * 0.25).sin() * 0.8, -0.8),
        };

        storage_upload(&state.queue, &self.uniform_buf, &uniforms)?;

        let lowres_render_pass = wgpu::RenderPassDescriptor {
            label: Some("low res texture render pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &self.render_tex_view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(clear_color),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        };

        let mut encoder = state
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("Render encoder"),
            });

        let bind_group_idx = 
            (if self.settings.addr_mode_u == wgpu::AddressMode::Repeat {1} else {0}) + 
            (if self.settings.addr_mode_v == wgpu::AddressMode::Repeat {2} else {0}) +  
            (if self.settings.mag_filter == wgpu::FilterMode::Linear {4} else {0}) +
            (if self.settings.min_filter == wgpu::FilterMode::Linear {8} else {0});

        {
            let mut pass = encoder.begin_render_pass(&lowres_render_pass);
            pass.set_pipeline(&self.render_pipeline);
            pass.set_bind_group(0, &self.bind_groups[bind_group_idx], &[]);
            pass.draw(0..6, 0..1);
        }

        let surface_render_pass = wgpu::RenderPassDescriptor {
            label: Some("surface render pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: state.surface_view.as_ref().unwrap(),
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(clear_color),
                    store: wgpu::StoreOp::Store,
                },
                depth_slice: None,
                resolve_target: None,
            })],
            ..Default::default()
        };

        {
            let mut pass = encoder.begin_render_pass(&surface_render_pass);
            pass.set_pipeline(&self.render_tex_pipeline);
            pass.set_bind_group(0, &self.render_bind_group, &[]);
            pass.draw(0..6, 0..1);
        }

        state.queue.submit([encoder.finish()]);

        Ok(())
    }

    fn ui(&mut self, ctx: &egui::Context) {
        egui::Window::new("Textures").show(ctx, |ui| {
            ui.label("Sampler options");

            egui::ComboBox::from_label("Address mode U")
                .selected_text(format!("{:?}", self.settings.addr_mode_u))
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.settings.addr_mode_u, wgpu::AddressMode::Repeat, "Repeat");
                    ui.selectable_value(&mut self.settings.addr_mode_u, wgpu::AddressMode::ClampToEdge, "Clamp to edge");
                });

            egui::ComboBox::from_label("Address mode V")
                .selected_text(format!("{:?}", self.settings.addr_mode_v))
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.settings.addr_mode_v, wgpu::AddressMode::Repeat, "Repeat");
                    ui.selectable_value(&mut self.settings.addr_mode_v, wgpu::AddressMode::ClampToEdge, "Clamp to edge");
                });

            egui::ComboBox::from_label("Mag filter mode")
                .selected_text(format!("{:?}", self.settings.mag_filter))
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.settings.mag_filter, wgpu::FilterMode::Linear, "Linear");
                    ui.selectable_value(&mut self.settings.mag_filter, wgpu::FilterMode::Nearest, "Nearest");
                });

            egui::ComboBox::from_label("Min filter mode")
                .selected_text(format!("{:?}", self.settings.min_filter))
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.settings.min_filter, wgpu::FilterMode::Linear, "Linear");
                    ui.selectable_value(&mut self.settings.min_filter, wgpu::FilterMode::Nearest, "Nearest");
                });
        });
    }
}

fn report(err: &dyn std::error::Error) {
    eprintln!("error: {err}");
    let mut source = err.source();
    while let Some(cause) = source {
        eprintln!("| caused by: {cause}");
        source = cause.source();
    }
}

fn main() -> ExitCode {
    if let Err(err) = run::<Example>() {
        report(&err);
        return ExitCode::FAILURE;
    }

    ExitCode::SUCCESS
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen(start)]
pub fn web_start() -> Result<(), wasm_bindgen::JsValue> {
    console_error_panic_hook::set_once();
    run::<Example>().unwrap_throw();

    Ok(())
}
