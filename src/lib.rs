use std::sync::Arc;

use thiserror::Error;

use winit::{
    application::ApplicationHandler,
    event::*,
    event_loop::{ActiveEventLoop, EventLoop},
    keyboard::{KeyCode, PhysicalKey},
    window::Window,
};

use encase::{ShaderType, UniformBuffer};

use web_time::Instant;

use rand::random_range;

#[cfg(target_arch = "wasm32")]
use wasm_bindgen::prelude::*;
#[cfg(target_arch = "wasm32")]
use winit::platform::web::EventLoopExtWebSys;

#[derive(Error, Debug)]
pub enum RendererError {
    #[error("failed creating wgpu surface")]
    CreateSurface(#[from] wgpu::CreateSurfaceError),

    #[error("failed requesting wgpu adapter")]
    RequestAdapter(#[from] wgpu::RequestAdapterError),

    #[error("failed requesting wgpu device")]
    RequestDevice(#[from] wgpu::RequestDeviceError),

    #[error("failed to get mapped range from buffer")]
    MapRange(#[from] wgpu::MapRangeError),

    #[error("failed to map buffer")]
    Map(#[from] wgpu::BufferAsyncError),

    #[error("device poll failed")]
    Poll(#[from] wgpu::PollError),

    #[error("buffer map callback never reported back")]
    CallbackDropped(#[from] flume::RecvError),

    #[error("failed starting winit event loop")]
    EventLoop(#[from] winit::error::EventLoopError),

    #[error("failed to write to encase staging buffer")]
    Encase(#[from] encase::internal::Error),

    #[error("wgpu current surface texture lost")]
    LostDevice,
}

async fn compute_example(device: &wgpu::Device, queue: &wgpu::Queue) -> Result<(), RendererError> {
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
        size: std::mem::size_of_val(&input) as u64,
        usage: wgpu::BufferUsages::STORAGE
            | wgpu::BufferUsages::COPY_SRC
            | wgpu::BufferUsages::COPY_DST,
    });

    let result_buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("work result buffer"),
        mapped_at_creation: false,
        size: std::mem::size_of_val(&input) as u64,
        usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
    });

    queue.write_buffer(&work_buffer, 0, bytemuck::cast_slice(&input));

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
        bytemuck::cast_slice::<u8, f32>(&view).to_vec()
    };

    log::info!("input: {:?}", input);
    log::info!("result: {:?}", result);

    result_buffer.unmap();

    return Ok(());
}

#[derive(ShaderType, Clone)]
struct UniformData {
    color: glam::Vec4,
    scale: glam::Vec2,
    offset: glam::Vec2,
}

pub struct State {
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    is_surface_configured: bool,

    window: Arc<Window>,

    render_pipeline: wgpu::RenderPipeline,

    object_infos: [(UniformData, wgpu::Buffer, wgpu::BindGroup); 100],

    instant: Instant,
}

impl State {
    pub async fn new(window: Arc<Window>) -> Result<Self, RendererError> {
        let size = window.inner_size();

        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
            // #[cfg(not(target_arch = "wasm32"))]
            backends: wgpu::Backends::PRIMARY,
            // #[cfg(target_arch = "wasm32")]
            // backends: wgpu::Backends::BROWSER_WEBGPU,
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
                buffers: &[],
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

        let object_infos: [(UniformData, wgpu::Buffer, wgpu::BindGroup); 100] =
            std::array::from_fn(|i| {
                let r = || random_range(-1.0..1.0);

                let uniform_data = UniformData {
                    color: glam::vec4(r(), r(), r(), 1.0),
                    scale: glam::vec2(r(), r()),
                    offset: glam::vec2(r(), r()),
                };

                let uniform_buffer = device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some(&format!("uniform buffer for obj: {i}")),
                    mapped_at_creation: false,
                    size: UniformData::min_size().get(),
                    usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                });

                let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some(&format!("Render bind group for obj: {i}")),
                    layout: &render_pipeline.get_bind_group_layout(0),
                    entries: &[wgpu::BindGroupEntry {
                        binding: 0,
                        resource: uniform_buffer.as_entire_binding(),
                    }],
                });

                (uniform_data, uniform_buffer, bind_group)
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

    fn handle_key(&self, event_loop: &ActiveEventLoop, code: KeyCode, is_pressed: bool) {
        match (code, is_pressed) {
            (KeyCode::Escape, true) => event_loop.exit(),
            _ => {}
        }
    }

    fn update(&mut self) {}

    pub fn render(&mut self) -> Result<(), RendererError> {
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
                return Err(RendererError::LostDevice);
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

        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("Render encoder"),
            });

        {
            let mut render_pass = encoder.begin_render_pass(&render_pass_desc);
            render_pass.set_pipeline(&self.render_pipeline);

            for (uniform_data, uniform_buffer, bind_group) in &self.object_infos {
                let t = self.instant.elapsed().as_secs_f32();

                let mut data = uniform_data.clone();
                data.scale *= glam::vec2((t + data.scale.x).sin(), (t + data.scale.y).cos());
                data.offset *= glam::vec2((t + data.scale.x).tan(), (t + data.scale.y).tan());
                data.color *= glam::vec4(
                    (t + data.color.x).sin(),
                    (t + data.color.y).cos(),
                    (t + data.color.z).tan(),
                    1.0,
                );

                let mut staging = UniformBuffer::new(Vec::<u8>::new());
                staging.write(&data)?;

                self.queue.write_buffer(uniform_buffer, 0, staging.as_ref());

                render_pass.set_bind_group(0, &*bind_group, &[]);
                render_pass.draw(0..3, 0..1);
            }
        }

        self.queue.submit([encoder.finish()]);
        self.queue.present(output);

        Ok(())
    }
}

pub struct App {
    #[cfg(target_arch = "wasm32")]
    proxy: Option<winit::event_loop::EventLoopProxy<State>>,

    state: Option<State>,
}

impl App {
    pub fn new(#[cfg(target_arch = "wasm32")] event_loop: &EventLoop<State>) -> Self {
        #[cfg(target_arch = "wasm32")]
        let proxy = Some(event_loop.create_proxy());

        Self {
            state: None,

            #[cfg(target_arch = "wasm32")]
            proxy,
        }
    }
}

impl ApplicationHandler<State> for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        #[allow(unused_mut)]
        let mut window_attributes = Window::default_attributes()
            .with_resizable(true)
            .with_title("Wgpu test");

        #[cfg(target_arch = "wasm32")]
        {
            use wasm_bindgen::JsCast;
            use winit::platform::web::WindowAttributesExtWebSys;

            const CANVAS_ID: &str = "canvas";

            let window = wgpu::web_sys::window().unwrap_throw();
            let document = window.document().unwrap_throw();
            let canvas = document.get_element_by_id(CANVAS_ID).unwrap_throw();
            let html_canvas_element = canvas.unchecked_into();
            window_attributes = window_attributes.with_canvas(Some(html_canvas_element));
        }

        let window = Arc::new(event_loop.create_window(window_attributes).unwrap());

        #[cfg(not(target_arch = "wasm32"))]
        {
            self.state = Some(pollster::block_on(State::new(window)).unwrap());
        }

        #[cfg(target_arch = "wasm32")]
        {
            if let Some(proxy) = self.proxy.take() {
                wasm_bindgen_futures::spawn_local(async move {
                    assert!(
                        proxy
                            .send_event(State::new(window).await.expect("Unable to create canvas!"))
                            .is_ok()
                    )
                });
            }
        }
    }

    #[allow(unused_mut)]
    fn user_event(&mut self, event_loop: &ActiveEventLoop, mut event: State) {
        #[cfg(target_arch = "wasm32")]
        {
            event.window.request_redraw();
            event.resize(
                event.window.inner_size().width,
                event.window.inner_size().height,
            );
        }

        self.state = Some(event);
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        _window_id: winit::window::WindowId,
        event: WindowEvent,
    ) {
        let state = match &mut self.state {
            Some(canvas) => canvas,
            None => return,
        };

        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(size) => state.resize(size.width, size.height),
            WindowEvent::RedrawRequested => state.render().unwrap(),
            WindowEvent::KeyboardInput {
                event:
                    KeyEvent {
                        physical_key: PhysicalKey::Code(code),
                        state: key_state,
                        ..
                    },
                ..
            } => state.handle_key(event_loop, code, key_state.is_pressed()),
            _ => {}
        }
    }
}

pub fn run() -> Result<(), RendererError> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        let env = env_logger::Env::default().filter_or("RUST_LOG", "info");
        env_logger::init_from_env(env);
    }

    #[cfg(target_arch = "wasm32")]
    {
        console_log::init_with_level(log::Level::Info).unwrap_throw();
    }

    let event_loop = EventLoop::with_user_event().build()?;
    #[cfg(not(target_arch = "wasm32"))]
    {
        let mut app = App::new();
        event_loop.run_app(&mut app)?;
    }

    #[cfg(target_arch = "wasm32")]
    {
        let app = App::new(&event_loop);
        event_loop.spawn_app(app);
    }

    Ok(())
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen(start)]
pub fn run_web() -> Result<(), wasm_bindgen::JsValue> {
    console_error_panic_hook::set_once();
    run().unwrap_throw();

    Ok(())
}
