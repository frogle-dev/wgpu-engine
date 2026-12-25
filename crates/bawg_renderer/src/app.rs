use crate::GpuError;
use crate::Renderer;

use std::sync::Arc;

use winit::{
    application::ApplicationHandler,
    event::*,
    event_loop::{ActiveEventLoop, EventLoop},
    keyboard::{KeyCode, PhysicalKey},
    window::Window,
};

#[cfg(target_arch = "wasm32")]
use wasm_bindgen::prelude::*;
#[cfg(target_arch = "wasm32")]
use winit::platform::web::EventLoopExtWebSys;

pub trait Handler: 'static + Sized {
    #[allow(unused)]
    fn start(rdr: &Renderer) -> Result<Self, GpuError>;

    fn update(&mut self) -> Result<(), GpuError> {
        Ok(())
    }

    #[allow(unused)]
    fn render(&mut self, rdr: &mut Renderer) -> Result<(), GpuError> {
        Ok(())
    }

    #[allow(unused)]
    fn ui(&mut self, ctx: &egui::Context) {}

    ////////////// TODO: move handle key here
}

pub struct App<H: Handler> {
    #[cfg(target_arch = "wasm32")]
    proxy: Option<winit::event_loop::EventLoopProxy<Renderer>>,

    handler: Option<H>,
    rdr: Option<Renderer>,
}

impl<H: Handler> App<H> {
    pub fn new(#[cfg(target_arch = "wasm32")] event_loop: &EventLoop<Renderer>) -> Self {
        #[cfg(target_arch = "wasm32")]
        let proxy = Some(event_loop.create_proxy());

        Self {
            rdr: None,
            handler: None,

            #[cfg(target_arch = "wasm32")]
            proxy,
        }
    }

    fn init_engine(&mut self, rdr: Renderer) {
        self.rdr = Some(rdr);

        self.handler = Some(H::start(self.rdr.as_ref().unwrap()).unwrap());
    }

    fn handle_key(&self, event_loop: &ActiveEventLoop, code: KeyCode, is_pressed: bool) {
        match (code, is_pressed) {
            (KeyCode::Escape, true) => event_loop.exit(),
            _ => {}
        }
    }
}

impl<H: Handler> ApplicationHandler<Renderer> for App<H> {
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
            self.init_engine(pollster::block_on(Renderer::new(window)).unwrap());
        }

        #[cfg(target_arch = "wasm32")]
        {
            if let Some(proxy) = self.proxy.take() {
                wasm_bindgen_futures::spawn_local(async move {
                    assert!(
                        proxy
                            .send_event(
                                Renderer::new(window)
                                    .await
                                    .expect("Unable to create canvas!")
                            )
                            .is_ok()
                    )
                });
            }
        }
    }

    #[allow(unused_mut)]
    fn user_event(&mut self, _event_loop: &ActiveEventLoop, mut event: Renderer) {
        #[cfg(target_arch = "wasm32")]
        {
            event.window.request_redraw();
            event.resize(
                event.window.inner_size().width,
                event.window.inner_size().height,
            );
        }

        self.init_engine(event);
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        _window_id: winit::window::WindowId,
        event: WindowEvent,
    ) {
        let Some(rdr) = &mut self.rdr else {
            return;
        };

        let response = rdr.ui_state.on_window_event(&rdr.window, &event);
        if response.repaint {
            rdr.window.request_redraw();
        }

        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(size) => rdr.resize(size.width, size.height),
            WindowEvent::RedrawRequested => {
                rdr.update().unwrap();
                self.handler.as_mut().unwrap().update().unwrap();

                let Some(output) = rdr.setup_frame().unwrap() else {
                    return;
                };

                self.handler.as_mut().unwrap().render(rdr).unwrap();
                rdr.present_frame(output, |ctx| {
                    self.handler.as_mut().unwrap().ui(ctx);
                });
            }
            WindowEvent::KeyboardInput {
                event:
                    KeyEvent {
                        physical_key: PhysicalKey::Code(code),
                        state: key_state,
                        ..
                    },
                ..
            } if !response.consumed => {
                self.handle_key(event_loop, code, key_state.is_pressed());
            }

            _ => {}
        }
    }
}

pub fn run<H: Handler>() -> Result<(), GpuError> {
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
        let mut app = App::<H>::new();
        event_loop.run_app(&mut app)?;
    }

    #[cfg(target_arch = "wasm32")]
    {
        let app = App::<H>::new(&event_loop);
        event_loop.spawn_app(app);
    }

    Ok(())
}
