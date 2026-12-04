build example:
    cargo build --example {{example}}

build-web:
    wasm-pack build --target web

run example:
    cargo run --example {{example}}

run-log example:
    RUST_LOG=wgpu_hal=debug cargo run --example {{example}}

local-host:
    python3 -m http.server 8080   
