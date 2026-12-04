use std::process::ExitCode;

use flume::RecvError::Disconnected;
use wgpu_engine::{
    app::{Handler, run},
    error::GpuError,
    gpu_util,
};

use bytemuck::cast_slice;

#[cfg(target_arch = "wasm32")]
use wasm_bindgen::prelude::*;

#[derive(Default)]
struct Game {
    rx: Option<flume::Receiver<Result<(), wgpu::BufferAsyncError>>>,
}

impl Handler for Game {
    fn start(&mut self, device: &wgpu::Device, queue: &wgpu::Queue) -> Result<(), GpuError> {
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

        let input = [1.0_f32, 3.0, 5.0, 32.0, 1000.0, 71.0, 99.0, 55.321];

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
        self.rx = Some(rx);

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
        // device.poll(wgpu::PollType::wait_indefinitely())?;

        let result = {
            // scope is to drop view after getting the data out of it
            let view = result_buffer.get_mapped_range(..)?;
            cast_slice::<u8, f32>(&view).to_vec()
        };

        log::info!("input: {:?}", input);
        log::info!("result wow: {:?}", result);

        result_buffer.unmap();

        Ok(())
    }

    fn render(&mut self) -> Result<(), GpuError> {
        if let Some(rx) = &mut self.rx {
            match rx.try_recv() {
                Ok(map_err) => return Err(map_err),
                Err(err) => match err {
                    Disconnected => return Err(err),
                    _ => {}
                },
            }
            // rx.unwrap().try_recv() {
            //     Ok(map_err) => map_err,
            //     Err(err) => match err {
            //         Disconnected => return err,
            //     },
            // };
        }

        Ok(())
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
    let game: Game = Game::default();

    if let Err(err) = run(game) {
        report(&err);
        return ExitCode::FAILURE;
    }

    ExitCode::SUCCESS
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen(start)]
pub fn web_start() -> Result<(), wasm_bindgen::JsValue> {
    let game: Game = Game::default();

    console_error_panic_hook::set_once();
    run(game).unwrap_throw();

    Ok(())
}
