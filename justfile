build:
    cargo build

build-web:
    wasm-pack build --target web

run:
    cargo run

run-log:
    RUST_LOG=wgpu_hal=debug cargo run

local-host:
    python3 -m http.server 8080   
