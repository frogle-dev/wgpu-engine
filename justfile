build example:
    cargo build --example {{example}}

build-web example:
    CARGO_PROFILE_RELEASE_STRIP=false cargo build --example {{example}} --target wasm32-unknown-unknown --release
    wasm-bindgen --out-dir examples/{{example}}/js target/wasm32-unknown-unknown/release/examples/{{example}}.wasm --target web

run example:
    cargo run --example {{example}}

run-log example:
    RUST_LOG=wgpu_hal=debug cargo run --example {{example}}

local-host example: (build-web example)
    python3 serve.py ./examples/{{example}}

