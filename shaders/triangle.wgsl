struct Data {
    color: vec4f,
    scale: vec2f,
    offset: vec2f,
};

struct Vertex {
    position: vec2f,
};

struct VertexOutput {
    @builtin(position) position: vec4f,
    @location(0) color: vec4f,
};

@group(0) @binding(0) var<storage, read> datas: array<Data>;

@group(0) @binding(1) var<storage, read> vert_pos: array<Vertex>;

@vertex 
fn vs(@builtin(vertex_index) vertex_idx: u32, @builtin(instance_index) instance_index: u32) -> VertexOutput {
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

    let data = datas[instance_index];

    var vs_output: VertexOutput;
    vs_output.position = vec4f(vert_pos[vertex_idx].position * data.scale + data.offset, 0.0, 1.0);
    vs_output.color = data.color;

    return vs_output;
}

@fragment 
fn fs(fs_input: VertexOutput) -> @location(0) vec4f {
    return fs_input.color;
}
