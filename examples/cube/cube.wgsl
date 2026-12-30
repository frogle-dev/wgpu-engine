struct Vertex {
    @location(0) pos: vec3f,
    @location(1) uv: vec2f,
};

struct VSOutput {
    @builtin(position) pos: vec4f,
    @location(0) uv: vec2f,
};

struct ViewProj {
    view: mat4x4f,
    proj: mat4x4f,
};

struct Model {
    model: mat4x4f,
}

@group(0) @binding(0) var<uniform> view_proj: ViewProj;
@group(0) @binding(1) var<uniform> model: Model;

@vertex
fn vs(vert: Vertex) -> VSOutput {
    var vs_output: VSOutput;
    vs_output.pos = vec4f(vert.pos, 1.0) * view_proj.proj * view_proj.view * model.model;
    vs_output.uv = vert.uv;

    return vs_output;
}

@group(0) @binding(2) var dirt_sampler: sampler;
@group(0) @binding(3) var dirt_tex: texture_2d<f32>;

@fragment
fn fs(fs_input: VSOutput) -> @location(0) vec4f {
    return textureSample(dirt_tex, dirt_sampler, fs_input.uv);
}
