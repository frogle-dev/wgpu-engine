struct VertexOutput {
    @builtin(position) pos: vec4f,
    @location(0) uv: vec2f,
};

@vertex
fn vs(@builtin(vertex_index) vertex_index: u32) -> VertexOutput {
    let pos = array(
        // 1st triangle
        vec2f(-1.0, -1.0),
        vec2f(1.0, -1.0),
        vec2f(-1.0, 1.0),

        // 2nd triangle
        vec2f(-1.0, 1.0),
        vec2f(1.0, -1.0),
        vec2f(1.0, 1.0),
    );

    var vs_output: VertexOutput;

    let xy = pos[vertex_index];
    vs_output.pos = vec4f(xy, 0.0, 1.0);
    vs_output.uv = vec2f(max(xy.x, 0), 1.0 - max(xy.y, 0));

    return vs_output;
}

@group(0) @binding(0) var render_tex_sampler: sampler;
@group(0) @binding(1) var render_tex: texture_2d<f32>;

@fragment
fn fs(fs_input: VertexOutput) -> @location(0) vec4f {
    return textureSample(render_tex, render_tex_sampler, fs_input.uv);
}
