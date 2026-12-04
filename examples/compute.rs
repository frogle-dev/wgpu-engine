use std::process::ExitCode;

use wgpu_engine::app::{Handler, run};

#[cfg(target_arch = "wasm32")]
use wasm_bindgen::prelude::*;

#[derive(Default)]
struct Game {}

impl Handler for Game {
    fn start(&self) {}

    fn render(&self) {}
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
