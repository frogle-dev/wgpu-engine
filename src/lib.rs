pub mod app;
pub mod error;
pub mod gpu_util;

mod gpuvec;

use error::GpuError;

use std::sync::Arc;

use winit::window::Window;

pub struct State {
    pub surface: wgpu::Surface<'static>,
    pub surface_format: wgpu::TextureFormat,
    pub surface_view: Option<wgpu::TextureView>,
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    is_surface_configured: bool,

    window: Arc<Window>,

    ui_ctx: egui::Context,
    ui_state: egui_winit::State,
    ui_renderer: egui_wgpu::Renderer,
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

        let ui_ctx = egui::Context::default();

        let ui_state = egui_winit::State::new(
            ui_ctx.clone(),
            ui_ctx.viewport_id(),
            &window,
            Some(window.scale_factor() as f32),
            None,
            None,
        );

        let ui_renderer = egui_wgpu::Renderer::new(
            &device,
            surface_format,
            egui_wgpu::RendererOptions::default(),
        );

        Ok(Self {
            surface,
            surface_format,
            surface_view: None,
            device,
            queue,
            config,
            is_surface_configured: false,
            window,
            ui_ctx,
            ui_state,
            ui_renderer,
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

    pub fn update(&mut self) -> Result<(), GpuError> {
        // checks for things like a map_on_submit callback finishing
        self.device.poll(wgpu::PollType::Poll)?;

        Ok(())
    }

    /// a return value of Ok(None) means the frame should be skipped
    pub fn setup_frame(&mut self) -> Result<Option<wgpu::SurfaceTexture>, GpuError> {
        self.window.request_redraw();

        if !self.is_surface_configured {
            return Ok(None);
        }

        let output = match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(surface_tex)
            | wgpu::CurrentSurfaceTexture::Suboptimal(surface_tex) => surface_tex,

            wgpu::CurrentSurfaceTexture::Timeout
            | wgpu::CurrentSurfaceTexture::Occluded
            | wgpu::CurrentSurfaceTexture::Validation => {
                return Ok(None);
            }

            wgpu::CurrentSurfaceTexture::Outdated => {
                self.surface.configure(&self.device, &self.config);
                return Ok(None);
            }

            wgpu::CurrentSurfaceTexture::Lost => {
                return Err(GpuError::LostDevice);
            }
        };

        self.surface_view = Some(
            output
                .texture
                .create_view(&wgpu::TextureViewDescriptor::default()),
        );

        Ok(Some(output))
    }

    pub fn present_frame(&mut self, output: wgpu::SurfaceTexture) {
        let raw_input = self.ui_state.take_egui_input(&self.window);
        let mut ui_output = self.ui_ctx.run_pass(raw_input, |ctx| {
            egui::Window::new("Debug").show(ctx, |ui| {
                ui.label("abcdefg");

                if ui.button("click").clicked() {
                    println!("clicked");
                }
            });
        });

        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());

        self.ui_state
            .handle_platform_output(&self.window, ui_output.platform_output);

        let paint_jobs = self
            .ui_ctx
            .tessellate(ui_output.shapes, ui_output.pixels_per_point);

        let screen = egui_wgpu::ScreenDescriptor {
            size_in_pixels: [self.config.width, self.config.height],
            pixels_per_point: ui_output.pixels_per_point,
        };

        let mut textures_delta = std::mem::take(&mut ui_output.textures_delta);

        for (id, delta) in textures_delta.set.drain() {
            self.ui_renderer
                .update_texture(&self.device, &self.queue, id, &delta[0]);
        }

        self.ui_renderer.update_buffers(
            &self.device,
            &self.queue,
            &mut encoder,
            &paint_jobs,
            &screen,
        );

        {
            let mut pass = encoder
                .begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("Egui render pass"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: self.surface_view.as_ref().unwrap(),
                        resolve_target: None,
                        depth_slice: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Load,
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    ..Default::default()
                })
                .forget_lifetime();

            self.ui_renderer.render(&mut pass, &paint_jobs, &screen);
        }

        for id in textures_delta.free.drain() {
            self.ui_renderer.free_texture(&id);
        }

        self.queue.submit([encoder.finish()]);
        self.queue.present(output);
    }
}
