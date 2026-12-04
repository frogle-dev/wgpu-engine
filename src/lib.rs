pub mod app;

mod error;
mod gpu_util;
mod gpuvec;

use error::GpuError;

use glam::{U8Vec4, Vec2, u8vec4, vec2, vec4};
use gpuvec::{GpuVec4, gpuvec4};

use bytemuck::{Pod, Zeroable, cast_slice};

use rand::RngExt;
use web_time::Instant;

use std::{f32::consts::PI, sync::Arc};

use winit::window::Window;

use wgpu::util::DeviceExt;

async fn compute_example(device: &wgpu::Device, queue: &wgpu::Queue) -> Result<(), GpuError> {
    let compute = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("Doubling compute shader"),
        source: wgpu::ShaderSource::Wgsl(include_str!("../shaders/comp.wgsl").into()),
    });

    let compute_pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
        label: Some("Doubling compute pipeline"),
        layout: None,
        module: &compute,
        entry_point: None,
        compilation_options: Default::default(),
        cache: None,
    });

    let input = [1.0_f32, 3.0, 5.0];

    let work_buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("work buffer"),
        mapped_at_creation: false,
        size: size_of_val(&input) as u64,
        usage: wgpu::BufferUsages::STORAGE
            | wgpu::BufferUsages::COPY_SRC
            | wgpu::BufferUsages::COPY_DST,
    });

    let result_buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("work result buffer"),
        mapped_at_creation: false,
        size: size_of_val(&input) as u64,
        usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
    });

    gpu_util::storage_upload(queue, &work_buffer, &input)?;

    let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("work buffer bind group"),
        layout: &compute_pipeline.get_bind_group_layout(0),
        entries: &[wgpu::BindGroupEntry {
            binding: 0,
            resource: work_buffer.as_entire_binding(),
        }],
    });

    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
        label: Some("doubling encoder"),
    });

    let (tx, rx) = flume::bounded(1);

    encoder.map_buffer_on_submit(&result_buffer, wgpu::MapMode::Read, .., move |res| {
        let _ = tx.send(res);
    });

    {
        let mut compute_pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("doubling compute pass"),
            timestamp_writes: None,
        });

        compute_pass.set_pipeline(&compute_pipeline);
        compute_pass.set_bind_group(0, Some(&bind_group), &[]);
        compute_pass.dispatch_workgroups(input.len() as u32, 1, 1);
    }

    encoder.copy_buffer_to_buffer(&work_buffer, 0, &result_buffer, 0, result_buffer.size());

    queue.submit([encoder.finish()]);

    // on native this will block the thread until the buffer mapping finishes and the callback runs
    // on browser this is a no op since the thread cant be blocked
    device.poll(wgpu::PollType::wait_indefinitely())?;

    rx.recv_async().await??;

    let result = {
        // scope is to drop view after getting the data out of it
        let view = result_buffer.get_mapped_range(..)?;
        cast_slice::<u8, f32>(&view).to_vec()
    };

    log::info!("input: {:?}", input);
    log::info!("result: {:?}", result);

    result_buffer.unmap();

    return Ok(());
}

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

pub trait Handler: 'static {
    fn start(&self) {}
    fn render(&self) {}
}

pub struct State {
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    is_surface_configured: bool,

    window: Arc<Window>,

    render_pipeline: wgpu::RenderPipeline,

    object_infos: [ObjectData; 100],

    object_buffer: wgpu::Buffer,

    vert_buffer: wgpu::Buffer,
    idx_buffer: wgpu::Buffer,
    circle_num_idxs: usize,

    instant: Instant,
}

impl State {
    pub async fn new(window: Arc<Window>) -> Result<Self, GpuError> {
        let size = window.inner_size();

        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
            backends: wgpu::Backends::PRIMARY,
            flags: Default::default(),
            memory_budget_thresholds: Default::default(),
            backend_options: Default::default(),
            display: None,
        });

        let surface = instance.create_surface(window.clone())?;

        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::default(),
                compatible_surface: Some(&surface),
                force_fallback_adapter: false,
                apply_limit_buckets: true,
            })
            .await?;

        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor {
                label: Some("Main device"),
                required_features: wgpu::Features::empty(),
                experimental_features: wgpu::ExperimentalFeatures::disabled(),
                required_limits: wgpu::Limits::default(),
                memory_hints: Default::default(),
                trace: wgpu::Trace::Off,
            })
            .await?;

        let surface_caps = surface.get_capabilities(&adapter);
        let surface_format = surface_caps
            .formats
            .iter()
            .find(|f| f.is_srgb())
            .copied()
            .unwrap_or(surface_caps.formats[0]);

        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format: surface_format,
            width: size.width,
            height: size.height,
            present_mode: wgpu::PresentMode::AutoVsync,
            alpha_mode: surface_caps.alpha_modes[0],
            view_formats: vec![],
            desired_maximum_frame_latency: 2,
            color_space: wgpu::SurfaceColorSpace::Auto,
        };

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

        let instant = Instant::now();

        compute_example(&device, &queue).await?;

        Ok(Self {
            surface,
            device,
            queue,
            config,
            is_surface_configured: false,
            window,
            render_pipeline,
            object_infos,
            object_buffer,
            vert_buffer,
            idx_buffer,
            circle_num_idxs: idxs.len(),
            instant,
        })
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        if width > 0 && height > 0 {
            self.config.width = width;
            self.config.height = height;
            self.surface.configure(&self.device, &self.config);
            self.is_surface_configured = true;
        }
    }

    // fn update(&mut self) {}

    pub fn render(&mut self) -> Result<(), GpuError> {
        self.window.request_redraw();

        if !self.is_surface_configured {
            return Ok(());
        }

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

        Ok(())
    }
}
