use std::process::ExitCode;

use glam::{Mat4, vec2};

use bawg::renderer::{
    Renderer,
    app::{Handler, run},
    error::GpuError,
    gpu_util::storage_upload,
};

use encase::ShaderType;

use web_time::Instant;

#[cfg(target_arch = "wasm32")]
use wasm_bindgen::prelude::*;

#[derive(ShaderType)]
struct ViewProj {
    view: Mat4,
    proj: Mat4,
}

struct Example {
    render_tex_view: wgpu::TextureView,
    render_bind_group: wgpu::BindGroup,

    uniform_buf: wgpu::Buffer,

    render_pipeline: wgpu::RenderPipeline,
    bind_groups: [wgpu::BindGroup; 16],

    instant: Instant,
}

impl Handler for Example {
    fn start(rdr: &Renderer) -> Result<Self, GpuError> {
        let cube_shader = rdr
            .device
            .create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("Cube shader"),
                source: wgpu::ShaderSource::Wgsl(include_str!("./cube.wgsl").into()),
            });

        let render_pipeline = rdr
            .device
            .create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("Cube render pipeline"),
                layout: None,
                vertex: wgpu::VertexState {
                    module: &cube_shader,
                    entry_point: None,
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                fragment: Some(wgpu::FragmentState {
                    module: &cube_shader,
                    entry_point: None,
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: rdr.surface_format,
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

        let view_proj_uni = rdr.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("uniforms for moving tex"),
            size: ViewProj::min_size().get(),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let bind_groups = rdr.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some(&format!("Cube bind group")),
            layout: &render_pipeline.get_bind_group_layout(0),
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::Sampler(&sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: uniform_buf.as_entire_binding(),
                },
            ],
        });

        let window_size = rdr.window.inner_size();

        let render_tex = rdr.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("low res render tex"),
            dimension: wgpu::TextureDimension::D2,
            size: wgpu::Extent3d {
                width: window_size.width / 64,
                height: window_size.height / 64,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            format: rdr.surface_format,
            view_formats: &[],
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
        });

        let render_tex_view = render_tex.create_view(&wgpu::TextureViewDescriptor::default());

        let render_sampler = rdr.device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("render tex sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Nearest,
            ..Default::default()
        });

        let render_bind_group = rdr.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("render_bind_group"),
            layout: &render_tex_pipeline.get_bind_group_layout(0),
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::Sampler(&render_sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&render_tex_view),
                },
            ],
        });

        let settings = Settings {
            addr_mode_u: wgpu::AddressMode::Repeat,
            addr_mode_v: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            scale: 1.0,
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

    fn render(&mut self, rdr: &mut Renderer) -> Result<(), GpuError> {
        let clear_color = wgpu::Color {
            r: 0.5,
            g: 0.4,
            b: 0.7,
            a: 1.0,
        };

        let time = self.instant.elapsed().as_secs_f32();

        let win_size = rdr.window.inner_size();
        let uniforms = Uniforms {
            scale: vec2(
                4.0 / (win_size.width / 64) as f32 * self.settings.scale,
                4.0 / (win_size.height / 64) as f32 * self.settings.scale,
            ),
            offset: vec2((time * 0.25).sin() * 0.8, -0.8),
        };

        storage_upload(&rdr.queue, &self.uniform_buf, &uniforms)?;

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

        let mut encoder = rdr
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("Render encoder"),
            });

        let bind_group_idx = (if self.settings.addr_mode_u == wgpu::AddressMode::Repeat {
            1
        } else {
            0
        }) + (if self.settings.addr_mode_v == wgpu::AddressMode::Repeat {
            2
        } else {
            0
        }) + (if self.settings.mag_filter == wgpu::FilterMode::Linear {
            4
        } else {
            0
        }) + (if self.settings.min_filter == wgpu::FilterMode::Linear {
            8
        } else {
            0
        });

        {
            let mut pass = encoder.begin_render_pass(&lowres_render_pass);
            pass.set_pipeline(&self.render_pipeline);
            pass.set_bind_group(0, &self.bind_groups[bind_group_idx], &[]);
            pass.draw(0..6, 0..1);
        }

        let surface_render_pass = wgpu::RenderPassDescriptor {
            label: Some("surface render pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: rdr.surface_view.as_ref().unwrap(),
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

        rdr.queue.submit([encoder.finish()]);

        Ok(())
    }

    fn ui(&mut self, ctx: &egui::Context) {
        egui::Window::new("Textures").show(ctx, |ui| {
            ui.label("Sampler options");

            egui::ComboBox::from_label("Address mode U")
                .selected_text(format!("{:?}", self.settings.addr_mode_u))
                .show_ui(ui, |ui| {
                    ui.selectable_value(
                        &mut self.settings.addr_mode_u,
                        wgpu::AddressMode::Repeat,
                        "Repeat",
                    );
                    ui.selectable_value(
                        &mut self.settings.addr_mode_u,
                        wgpu::AddressMode::ClampToEdge,
                        "Clamp to edge",
                    );
                });

            egui::ComboBox::from_label("Address mode V")
                .selected_text(format!("{:?}", self.settings.addr_mode_v))
                .show_ui(ui, |ui| {
                    ui.selectable_value(
                        &mut self.settings.addr_mode_v,
                        wgpu::AddressMode::Repeat,
                        "Repeat",
                    );
                    ui.selectable_value(
                        &mut self.settings.addr_mode_v,
                        wgpu::AddressMode::ClampToEdge,
                        "Clamp to edge",
                    );
                });

            egui::ComboBox::from_label("Mag filter mode")
                .selected_text(format!("{:?}", self.settings.mag_filter))
                .show_ui(ui, |ui| {
                    ui.selectable_value(
                        &mut self.settings.mag_filter,
                        wgpu::FilterMode::Linear,
                        "Linear",
                    );
                    ui.selectable_value(
                        &mut self.settings.mag_filter,
                        wgpu::FilterMode::Nearest,
                        "Nearest",
                    );
                });

            egui::ComboBox::from_label("Min filter mode")
                .selected_text(format!("{:?}", self.settings.min_filter))
                .show_ui(ui, |ui| {
                    ui.selectable_value(
                        &mut self.settings.min_filter,
                        wgpu::FilterMode::Linear,
                        "Linear",
                    );
                    ui.selectable_value(
                        &mut self.settings.min_filter,
                        wgpu::FilterMode::Nearest,
                        "Nearest",
                    );
                });

            ui.add(egui::Slider::new(&mut self.settings.scale, 0.0..=5.0).text("Scale"));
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
