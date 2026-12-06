use std::{f32::consts::PI, process::ExitCode};

use wgpu::util::DeviceExt;

use wgpu_engine::{
    app::{Handler, run},
    error::GpuError,
};

use rand::RngExt;
use web_time::Instant;

// use glam::{U8Vec4, Vec2, vec2, vec4};
//
use bytemuck::{cast_slice};

#[cfg(target_arch = "wasm32")]
use wasm_bindgen::prelude::*;

struct Game {
    render_pipeline: wgpu::RenderPipeline,
    bind_group: wgpu::BindGroup,
}

impl Handler for Game {
    fn start(state: &wgpu_engine::State) -> Result<Self, GpuError> {
        let shader = state
            .device
            .create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("Textures shader"),
                source: wgpu::ShaderSource::Wgsl(include_str!("./textures.wgsl").into()),
            });

        let render_pipeline =
            state
                .device
                .create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                    label: Some("Hardcoded red triangle render pipeline"),
                    layout: None,
                    vertex: wgpu::VertexState {
                        module: &shader,
                        entry_point: None, // None: must be one vertex entry point
                        compilation_options: Default::default(),
                        buffers: &[],
                    },
                    fragment: Some(wgpu::FragmentState {
                        module: &shader,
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

        let texture = state.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("simple tex"),
            dimension: wgpu::TextureDimension::D2,
            size: extent,
            mip_level_count: 1,
            sample_count: 1,
            format: wgpu::TextureFormat::Rgba8Unorm,
            view_formats: &[],
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        });

        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());

        state.queue.write_texture(texture.as_image_copy(), bytemuck::cast_slice(&tex_data), wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(TEX_WIDTH as u32 * 4),
            rows_per_image: None,
        }, extent);

        let sampler = state.device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("sampler"),
            mag_filter: wgpu::FilterMode::Linear,
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            ..Default::default()
        });

        let bind_group = state.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Textures bind group"),
            layout: &render_pipeline.get_bind_group_layout(0),
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0, resource: wgpu::BindingResource::Sampler(&sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 1, resource: wgpu::BindingResource::TextureView(&view),
                },
            ],
        });

        Ok(Self {
            render_pipeline,
            bind_group,
        })
    }

    fn render(&mut self, state: &mut wgpu_engine::State) -> Result<(), GpuError> {
        let clear_color = wgpu::Color {
            r: 0.5,
            g: 0.4,
            b: 0.7,
            a: 1.0,
        };

        let render_pass_desc = wgpu::RenderPassDescriptor {
            label: Some("Basic render pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: state.surface_view.as_ref().unwrap(),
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

        {
            let mut render_pass = encoder.begin_render_pass(&render_pass_desc);
            render_pass.set_pipeline(&self.render_pipeline);
            render_pass.set_bind_group(0, &self.bind_group, &[]);
            render_pass.draw(0..6, 0..1);
        }

        state.queue.submit([encoder.finish()]);

        Ok(())
    }

    fn ui(&self, ui: &mut egui::Ui) {
        ui.label("egui");

        if ui.button("click me").clicked() {
            println!("clicked");
        }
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
    if let Err(err) = run::<Game>() {
        report(&err);
        return ExitCode::FAILURE;
    }

    ExitCode::SUCCESS
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen(start)]
pub fn web_start() -> Result<(), wasm_bindgen::JsValue> {
    console_error_panic_hook::set_once();
    run::<Game>().unwrap_throw();

    Ok(())
}
