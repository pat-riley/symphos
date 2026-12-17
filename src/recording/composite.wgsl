@group(0) @binding(0) var image: texture_2d<f32>;
@group(0) @binding(1) var linear_sampler: sampler;
struct Channel {
    transform: vec4<f32>, // opacity, scale, x, y
    grade: vec4<f32>, // gain, contrast, saturation, bloom
    finish: vec4<f32>, // grain, vignette, frame, multiply
}
@group(0) @binding(2) var<uniform> channel: Channel;

struct Vertex {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
}

@vertex fn vertex(@builtin(vertex_index) id: u32) -> Vertex {
    let uv = vec2<f32>(f32(id & 1u), f32(id >> 1u)) * 2.;
    let p = (uv - 0.5 - channel.transform.zw) / channel.transform.y + 0.5;
    return Vertex(vec4<f32>(uv * vec2<f32>(2., -2.) + vec2<f32>(-1., 1.), 0., 1.), p);
}

// Smooth highlight mask on premultiplied samples. Keep black and clear
// texels dark and let the halo expand the layer's coverage.
fn highlight(uv: vec2<f32>) -> vec3<f32> {
    let rgb = textureSampleLevel(image, linear_sampler, uv, 0.).rgb;
    return rgb * smoothstep(.38, .96, max(rgb.r, max(rgb.g, rgb.b)));
}

@fragment fn fragment(v: Vertex) -> @location(0) vec4<f32> {
    let uv = v.uv;
    if any(uv < vec2<f32>(0.)) || any(uv > vec2<f32>(1.)) { discard; }
    let src = textureSampleLevel(image, linear_sampler, uv, 0.);
    let g = channel.grade;
    let f = channel.finish;
    // Keep additive pixels intact on the ungraded path, including zero-alpha light.
    if all(g == vec4<f32>(1.,1.,1.,0.)) && all(f.xy == vec2<f32>(0.)) && f.w < .5 {
        return src * channel.transform.x;
    }
    let luma = dot(src.rgb, vec3<f32>(.2126,.7152,.0722));
    let mid = vec3<f32>(.5 * src.a);
    var rgb = (mix(vec3<f32>(luma),src.rgb,g.z) * g.x - mid) * g.y + mid;
    var alpha = src.a;
    if g.w > 0. {
        let size = vec2<f32>(textureDimensions(image));
        let r = min(size.x, size.y) * .009 / size;
        var halo = vec3<f32>(0.);
        // Rotated rings of bilinear taps avoid axis-aligned streaks.
        for (var i = 0; i < 8; i++) {
            let a = f32(i)*.78539816;
            let offset = vec2<f32>(cos(a), sin(a)) * r;
            halo += highlight(uv + offset * .34);
            halo += highlight(uv + vec2<f32>(cos(a+.3927),sin(a+.3927))*r)*.65;
            halo += highlight(uv + offset*1.85)*.35;
        }
        let light = halo * (g.w * .15);
        rgb += light;
        alpha = min(1.,alpha + max(light.r,max(light.g,light.b)));
    }
    if f.x > 0. {
        let noise = fract(52.982 * fract(dot(v.position.xy,vec2<f32>(.06711056,.00583715)) + fract(f.z*.618034)));
        rgb += vec3<f32>((noise - .5)*.24*f.x*alpha);
    }
    let p = uv*2.-1.;
    rgb *= 1.-f.y*smoothstep(.15,1.86,dot(p,p));
    let opacity = channel.transform.x;
    let result = vec4<f32>(clamp(rgb,vec3<f32>(0.),vec3<f32>(alpha)),alpha)*opacity;
    if f.w > .5 { return vec4<f32>(result.rgb + vec3<f32>(1.-result.a),result.a); }
    return result;
}
