use std::process::ExitCode;

use web_time::Instant;

use wgpu_engine::{
    app::{Handler, run},
    error::GpuError,
    gpu_util,
};

use bytemuck::cast_slice;

#[cfg(target_arch = "wasm32")]
use wasm_bindgen::prelude::*;

#[derive(Default)]
struct Game {}

impl Handler for Game {
    fn start(state: &wgpu_engine::State) -> Result<Self, GpuError> {
        let compute = state
            .device
            .create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("Doubling compute shader"),
                source: wgpu::ShaderSource::Wgsl(include_str!("../../shaders/comp.wgsl").into()),
            });

        let compute_pipeline =
            state
                .device
                .create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                    label: Some("Doubling compute pipeline"),
                    layout: None,
                    module: &compute,
                    entry_point: None,
                    compilation_options: Default::default(),
                    cache: None,
                });

        let input = (0..10_000)
            .map(|i| (i as f32).sin() * 1000.0)
            .collect::<Vec<f32>>();

        log::info!("input: {:?}", input);

        let work_buffer = state.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("work buffer"),
            mapped_at_creation: false,
            size: size_of_val(input.as_slice()) as u64,
            usage: wgpu::BufferUsages::STORAGE
                | wgpu::BufferUsages::COPY_SRC
                | wgpu::BufferUsages::COPY_DST,
        });

        let result_buffer = state.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("work result buffer"),
            mapped_at_creation: false,
            size: size_of_val(input.as_slice()) as u64,
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
        });

        gpu_util::storage_upload(&state.queue, &work_buffer, &input)?;

        let bind_group = state.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("work buffer bind group"),
            layout: &compute_pipeline.get_bind_group_layout(0),
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: work_buffer.as_entire_binding(),
            }],
        });

        let mut encoder = state
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("doubling encoder"),
            });

        let instant = Instant::now();

        let buf_clone = result_buffer.clone();
        encoder.map_buffer_on_submit(&result_buffer, wgpu::MapMode::Read, .., move |res| {
            res.unwrap();

            let result = {
                // scope is to drop view after getting the data out of it
                let view = buf_clone.get_mapped_range(..).unwrap();
                cast_slice::<u8, f32>(&view).to_vec()
            };

            log::info!("result wow: {:?}", result);

            log::info!("elapsed: {}", instant.elapsed().as_secs_f64());

            buf_clone.unmap();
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

        state.queue.submit([encoder.finish()]);

        Ok(Self {})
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
