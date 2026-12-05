use std::{f32::consts::PI, process::ExitCode};

use wgpu::util::DeviceExt;

use wgpu_engine::{
    app::{Handler, run},
    error::GpuError,
    gpu_util,
};

use rand::RngExt;
use web_time::Instant;

use glam::{U8Vec4, Vec2, vec2, vec4};

use bytemuck::{Pod, Zeroable, cast_slice};

#[cfg(target_arch = "wasm32")]
use wasm_bindgen::prelude::*;

const NUM_OBJECTS: usize = 100;

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
struct ObjectData {
    color: U8Vec4,
    scale: Vec2,
    offset: Vec2,
}

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable, Default)]
struct Vertex {
    pos: Vec2,
    color: U8Vec4,
}

fn create_circle_verts(
    radius: f32,
    subdivisions: u32,
    inner_radius: f32,
    start_angle: f32,
    end_angle: f32,
) -> (Vec<Vertex>, Vec<u32>) {
    ////////// TODO: could make this faster by writing directly into a gpu buffer

    let num_verts = (subdivisions + 1) * 2;
    let mut verts = Vec::<Vertex>::with_capacity(num_verts as usize);
    let mut idxs = Vec::<u32>::with_capacity(subdivisions as usize * 3 * 2);

    let inner_color = (vec4(1.0, 1.0, 1.0, 1.0) * 255.0).as_u8vec4();
    let outer_color = (vec4(0.1, 0.1, 0.1, 1.0) * 255.0).as_u8vec4();

    let angle_step = (end_angle - start_angle) / subdivisions as f32;

    verts.extend((0..=subdivisions).flat_map(|i| {
        let angle = start_angle + i as f32 * angle_step;

        let (s, c) = angle.sin_cos();

        [
            Vertex {
                pos: vec2(c * radius, s * radius),
                color: outer_color,
            },
            Vertex {
                pos: vec2(c * inner_radius, s * inner_radius),
                color: inner_color,
            },
        ]
    }));

    idxs.extend((0..subdivisions).flat_map(|i| {
        let offset = i * 2;

        [
            // 1st triangle
            offset + 0,
            offset + 1,
            offset + 2,
            // 2nd triangle
            offset + 2,
            offset + 1,
            offset + 3,
        ]
    }));

    (verts, idxs)
}

struct Game {
    instant: Instant,
}

impl Game {
    fn new() -> Self {
        Self {
            instant: Instant::now(),
        }
    }
}

impl Handler for Game {
    fn start(&mut self, device: &wgpu::Device, queue: &wgpu::Queue) -> Result<(), GpuError> {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Hardcoded red triangle shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("../shaders/triangle.wgsl").into()),
        });

        let render_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Hardcoded red triangle render pipeline"),
            layout: None,
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: None, // None: must be one vertex entry point
                compilation_options: Default::default(),
                buffers: &[
                    Some(wgpu::VertexBufferLayout {
                        array_stride: size_of::<Vertex>() as u64,
                        step_mode: wgpu::VertexStepMode::Vertex,
                        attributes: &wgpu::vertex_attr_array![
                            0 => Float32x2, // pos
                            1 => Unorm8x4,  // color
                        ],
                    }),
                    Some(wgpu::VertexBufferLayout {
                        array_stride: size_of::<ObjectData>() as u64,
                        step_mode: wgpu::VertexStepMode::Instance,
                        attributes: &wgpu::vertex_attr_array![
                            2 => Unorm8x4, // color
                            3 => Float32x2, // scale
                            4 => Float32x2, // offset
                        ],
                    }),
                ],
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: None, // same here
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: surface_format,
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

        let (verts, idxs) = create_circle_verts(0.5, 24, 0.25, 0.0, PI * 2.0);

        let vert_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("circle vertex buffer"),
            contents: cast_slice(&verts),
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        });

        let idx_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("circle index buffer"),
            contents: cast_slice(&idxs),
            usage: wgpu::BufferUsages::INDEX | wgpu::BufferUsages::COPY_DST,
        });

        let object_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("storage buffer for objs"),
            mapped_at_creation: false,
            size: size_of::<ObjectData>() as u64 * NUM_OBJECTS as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        });

        let mut rng = rand::rng();
        let mut r = || rng.random_range(-1.0..1.0);

        let object_infos: [ObjectData; NUM_OBJECTS] = std::array::from_fn(|_| ObjectData {
            color: (vec4(r(), r(), r(), 1.0) * 255.0).as_u8vec4(),
            scale: vec2(r(), r()),
            offset: vec2(r(), r()),
        });

        Ok(())
    }

    fn render(&mut self) -> Result<(), GpuError> {
        let output = match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(surface_tex)
            | wgpu::CurrentSurfaceTexture::Suboptimal(surface_tex) => surface_tex,

            wgpu::CurrentSurfaceTexture::Timeout
            | wgpu::CurrentSurfaceTexture::Occluded
            | wgpu::CurrentSurfaceTexture::Validation => {
                // skip frame
                return Ok(());
            }

            wgpu::CurrentSurfaceTexture::Outdated => {
                self.surface.configure(&self.device, &self.config);
                return Ok(());
            }

            wgpu::CurrentSurfaceTexture::Lost => {
                return Err(GpuError::LostDevice);
            }
        };

        let clear_color = wgpu::Color {
            r: 0.5,
            g: 0.4,
            b: 0.7,
            a: 1.0,
        };

        let render_pass_desc = wgpu::RenderPassDescriptor {
            label: Some("Basic render pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &output
                    .texture
                    .create_view(&wgpu::TextureViewDescriptor::default()),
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

        let object_draw_infos = self.object_infos.each_ref().map(|o| {
            let t = self.instant.elapsed().as_secs_f32();

            ObjectData {
                scale: o.scale * vec2((t + o.scale.x).sin(), (t + o.scale.y).cos()),
                offset: o.offset * vec2((t + o.scale.x).tan(), (t + o.scale.y).tan()),
                color: (vec4(
                    (t + o.color.x as f32).sin().abs(),
                    (t + o.color.y as f32).cos().abs(),
                    (t + o.color.z as f32).tan().abs(),
                    1.0,
                ) * 255.0)
                    .as_u8vec4(),
            }
        });

        self.queue
            .write_buffer(&self.object_buffer, 0, cast_slice(&object_draw_infos));

        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("Render encoder"),
            });

        {
            let mut render_pass = encoder.begin_render_pass(&render_pass_desc);
            render_pass.set_pipeline(&self.render_pipeline);
            render_pass.set_vertex_buffer(0, self.vert_buffer.slice(..));
            render_pass.set_vertex_buffer(1, self.object_buffer.slice(..));
            render_pass.set_index_buffer(self.idx_buffer.slice(..), wgpu::IndexFormat::Uint32);
            render_pass.draw_indexed(0..self.circle_num_idxs as u32, 0, 0..NUM_OBJECTS as u32);
        }

        self.queue.submit([encoder.finish()]);
        self.queue.present(output);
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
    let game: Game = Game::new();

    if let Err(err) = run(game) {
        report(&err);
        return ExitCode::FAILURE;
    }

    ExitCode::SUCCESS
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen(start)]
pub fn web_start() -> Result<(), wasm_bindgen::JsValue> {
    let game: Game = Game::new();

    console_error_panic_hook::set_once();
    run(game).unwrap_throw();

    Ok(())
}
