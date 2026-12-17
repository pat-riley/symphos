@group(0) @binding(0) var image: texture_2d<f32>;
@group(0) @binding(1) var linear_sampler: sampler;
@group(0) @binding(2) var<uniform> transform: vec4<f32>;

struct Vertex {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
}

@vertex fn vertex(@builtin(vertex_index) id: u32) -> Vertex {
    let uv = vec2<f32>(f32(id & 1u), f32(id >> 1u)) * 2.;
    let p = (uv - 0.5 - transform.zw) / transform.y + 0.5;
    return Vertex(vec4<f32>(uv * vec2<f32>(2., -2.) + vec2<f32>(-1., 1.), 0., 1.), p);
}

@fragment fn fragment(v: Vertex) -> @location(0) vec4<f32> {
    let color = textureSample(image, linear_sampler, v.uv);
    if any(v.uv < vec2<f32>(0.)) || any(v.uv > vec2<f32>(1.)) { discard; }
    return color * transform.x;
}
