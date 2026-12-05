learning using:
https://webgpufundamentals.org/

## Building

Prereqs: cargo and rustc

Install just, or just copy the same commands that are in the corresponding just recipes

### Native:

Building:
```
just build [example name]
```
Running:
```
just run [example name]
```

### Web:

prereqs: wasm-bindgen-cli and python3

Building:
```
just build-web [example name]
```

Local host:
```
just local-host [example name]
```
