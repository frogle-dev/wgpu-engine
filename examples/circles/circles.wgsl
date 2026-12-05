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

// @group(0) @binding(0) var<storage, read> datas: array<Data>;

// @group(0) @binding(1) var<storage, read> vert_pos: array<Vertex>;

@vertex 
fn vs(vert: Vertex, vert_inst: VertexInstanced) -> VertexOutput {
    let pos = array(
        vec2f(0.0, 0.5),
        vec2f(-0.5, -0.5),
        vec2f(0.5, -0.5)
    );

    let color = array(
        vec4f(1, 1, 1, 1),
        vec4f(0.5, 0.5, 0.5, 1),
        vec4f(0.25, 0.25, 0.25, 1),
    );

    // let data = datas[instance_index];

    var vs_output: VertexOutput;
    vs_output.position = vec4f(vert.pos * vert_inst.scale + vert_inst.offset, 0.0, 1.0);
    vs_output.color = vert_inst.color * vert.color;

    return vs_output;
}

@fragment 
fn fs(fs_input: VertexOutput) -> @location(0) vec4f {
    return fs_input.color;
}
