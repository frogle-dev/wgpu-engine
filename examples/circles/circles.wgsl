struct Vertex {
    @location(0) pos: vec2f,
    @location(1) color: vec4f,
};

struct VertexInstanced {
    @location(2) color: vec4f,
    @location(3) scale: vec2f,
    @location(4) offset: vec2f,
};

struct VertexOutput {
    @builtin(position) position: vec4f,
    @location(0) color: vec4f,
};

@vertex 
fn vs(vert: Vertex, vert_inst: VertexInstanced) -> VertexOutput {
    var vs_output: VertexOutput;
    vs_output.position = vec4f(vert.pos * vert_inst.scale + vert_inst.offset, 0.0, 1.0);
    vs_output.color = vert_inst.color * vert.color;

    return vs_output;
}

@fragment 
fn fs(fs_input: VertexOutput) -> @location(0) vec4f {
    return fs_input.color;
}
