@group(0) @binding(0) var image: texture_2d<f32>;
@group(0) @binding(1) var linear_sampler: sampler;
struct Channel {
    transform: vec4<f32>, // opacity, scale, x, y
    grade: vec4<f32>, // gain, contrast, saturation, bloom
    finish: vec4<f32>, // grain, vignette, frame, blend mode
    filters: vec4<f32>, // bloom radius, threshold, blur amount, blur radius
    creative: vec4<f32>, // chromatic amount, hue amount, hue sin, hue cos
    stylize: vec4<f32>, // posterize amount, levels, kaleidoscope amount, sectors
    geometry: vec4<f32>, // kaleidoscope rotation radians, reserved
}
@group(0) @binding(2) var<uniform> channel: Channel;
@group(0) @binding(3) var bloom_image: texture_2d<f32>;
@group(0) @binding(4) var blur_image: texture_2d<f32>;

struct Vertex {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
}

@vertex fn vertex(@builtin(vertex_index) id: u32) -> Vertex {
    let uv = vec2<f32>(f32(id & 1u), f32(id >> 1u)) * 2.;
    let p = (uv - 0.5 - channel.transform.zw) / channel.transform.y + 0.5;
    return Vertex(vec4<f32>(uv * vec2<f32>(2., -2.) + vec2<f32>(-1., 1.), 0., 1.), p);
}

@vertex fn filter_vertex(@builtin(vertex_index) id: u32) -> Vertex {
    let uv = vec2<f32>(f32(id & 1u), f32(id >> 1u)) * 2.;
    return Vertex(vec4<f32>(uv * vec2<f32>(2., -2.) + vec2<f32>(-1., 1.), 0., 1.), uv);
}

// The halo is filtered on a quarter-resolution texture, with the same radial
// kernel and energy as the original bloom. Only the soft halo is upsampled;
// the actual visualization retains its full-resolution texture.
fn highlight(uv: vec2<f32>) -> vec3<f32> {
    let rgb = textureSampleLevel(image, linear_sampler, uv, 0.).rgb;
    return rgb * smoothstep(channel.filters.y, .96, max(rgb.r, max(rgb.g, rgb.b)));
}
@fragment fn bloom_prefilter(v: Vertex) -> @location(0) vec4<f32> {
    let size = vec2<f32>(textureDimensions(image));
    let r = min(size.x, size.y) * mix(.001, .0187778, channel.filters.x) / size;
    var halo = vec3<f32>(0.);
    const directions = array<vec2<f32>, 8>(
        vec2<f32>(1., 0.), vec2<f32>(.70710678, .70710678),
        vec2<f32>(0., 1.), vec2<f32>(-.70710678, .70710678),
        vec2<f32>(-1., 0.), vec2<f32>(-.70710678, -.70710678),
        vec2<f32>(0., -1.), vec2<f32>(.70710678, -.70710678));
    const rotated = array<vec2<f32>, 8>(
        vec2<f32>(.92387953, .38268343), vec2<f32>(.38268343, .92387953),
        vec2<f32>(-.38268343, .92387953), vec2<f32>(-.92387953, .38268343),
        vec2<f32>(-.92387953, -.38268343), vec2<f32>(-.38268343, -.92387953),
        vec2<f32>(.38268343, -.92387953), vec2<f32>(.92387953, -.38268343));
    for (var i = 0u; i < 8u; i++) {
        let offset = directions[i] * r;
        halo += highlight(v.uv + offset * .34);
        halo += highlight(v.uv + rotated[i] * r) * .65;
        halo += highlight(v.uv + offset * 1.85) * .35;
    }
    return vec4<f32>(halo / 16., 1.);
}

// A normalized 3x3 Gaussian on a half-size texture. Bilinear taps effectively
// cover additional neighboring pixels. Mixing the filtered image with its
// full-resolution source preserves detail when the amount is low.
@fragment fn blur_prefilter(v: Vertex) -> @location(0) vec4<f32> {
    let size = vec2<f32>(textureDimensions(image));
    let r = max(1., min(size.x,size.y) * mix(.001,.028,channel.filters.w)) / size;
    var result = vec4<f32>(0.);
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            let weight = f32((2-abs(x))*(2-abs(y))) / 16.;
            result += textureSampleLevel(image, linear_sampler, v.uv + vec2<f32>(f32(x),f32(y))*r, 0.) * weight;
        }
    }
    return result;
}

fn folded_uv(uv: vec2<f32>) -> vec2<f32> {
    if channel.stylize.z <= 0. { return uv; }
    let size = vec2<f32>(textureDimensions(image));
    let aspect = size / min(size.x, size.y);
    let p = (uv - .5) * aspect;
    let theta = atan2(p.y,p.x) - channel.geometry.x;
    let sector = 6.28318530718 / channel.stylize.w;
    let mirrored = abs(fract(theta / sector + .5)-.5) * sector + channel.geometry.x;
    let folded = .5 + length(p) * vec2<f32>(cos(mirrored),sin(mirrored))/aspect;
    return mix(uv, folded, channel.stylize.z);
}
fn source_sample(uv: vec2<f32>) -> vec4<f32> {
    let sharp = textureSampleLevel(image, linear_sampler, uv, 0.);
    if channel.filters.z <= 0. { return sharp; }
    return mix(sharp,textureSampleLevel(blur_image,linear_sampler,uv,0.),channel.filters.z);
}
fn hue_shift(rgb: vec3<f32>) -> vec3<f32> {
    // Rotate chroma in YIQ. Neutral grays retain luminance at every angle.
    let y = (dot(rgb,vec3<f32>(.299,.587,.114)));
    let i = dot(rgb,vec3<f32>(.596,-.274,-.322));
    let q = dot(rgb,vec3<f32>(.211,-.523,.312));
    let u = i*channel.creative.w - q*channel.creative.z;
    let v = i*channel.creative.z + q*channel.creative.w;
    return vec3<f32>(y+.956*u+.621*v, y-.272*u-.647*v, y-1.106*u+1.703*v);
}
fn layer_color(v: Vertex) -> vec4<f32> {
    if any(v.uv < vec2<f32>(0.)) || any(v.uv > vec2<f32>(1.)) { discard; }
    let uv = folded_uv(v.uv);
    var src = source_sample(uv);
    if channel.creative.x > 0. {
        let shift = (uv-.5)*channel.creative.x*.055;
        let red = source_sample(uv+shift);
        let blue = source_sample(uv-shift);
        src = vec4<f32>(red.r,src.g,blue.b,max(src.a, max(red.a,blue.a)));
    }
    let g = channel.grade;
    let f = channel.finish;
    // Keep additive pixels intact on the ungraded path, including zero-alpha light.
    if all(g == vec4<f32>(1.,1.,1.,0.)) && all(f.xy == vec2<f32>(0.)) &&
        all(channel.creative.xy == vec2<f32>(0.)) && channel.stylize.x <= 0. && f.w != 3. {
        return src * channel.transform.x;
    }
    // A shader may intentionally emit additive light with zero alpha. When
    // grading, allow those pixels enough coverage to retain their color.
    var alpha = max(src.a, max(src.r,max(src.g,src.b)));
    let luma = dot(src.rgb, vec3<f32>(.2126,.7152,.0722));
    let mid = vec3<f32>(.5 * alpha);
    var rgb = (mix(vec3<f32>(luma),src.rgb,g.z) * g.x - mid) * g.y + mid;
    if g.w > 0. {
        let light = textureSampleLevel(bloom_image,linear_sampler,uv,0.).rgb * (g.w*2.4);
        rgb += light;
        alpha = min(1.,alpha + max(light.r,max(light.g,light.b)));
    }
    if channel.creative.y > 0. {
        rgb = mix(rgb,hue_shift(rgb),channel.creative.y);
    }
    if channel.stylize.x > 0. {
        let levels = channel.stylize.y-1.;
        let straight = clamp(rgb / max(alpha,.00001),vec3<f32>(0.),vec3<f32>(1.));
        rgb = mix(rgb,round(straight*levels)/levels*alpha,channel.stylize.x);
    }
    if f.x > 0. {
        let noise = fract(52.982 * fract(dot(v.position.xy,vec2<f32>(.06711056,.00583715)) + fract(f.z*.618034)));
        rgb += vec3<f32>((noise - .5)*.24*f.x*alpha);
    }
    let p = v.uv*2.-1.;
    rgb *= 1.-f.y*smoothstep(.15,1.86,dot(p,p));
    return vec4<f32>(clamp(rgb,vec3<f32>(0.),vec3<f32>(alpha)),alpha)*channel.transform.x;
}

@fragment fn fragment(v: Vertex) -> @location(0) vec4<f32> {
    let result = layer_color(v);
    if channel.finish.w == 3. {
        return vec4<f32>(result.rgb + vec3<f32>(1.-result.a), result.a);
    }
    return result;
}

@group(1) @binding(0) var backdrop: texture_2d<f32>;

fn burn(b: vec3<f32>, s: vec3<f32>) -> vec3<f32> {
    return select(1. - min(vec3<f32>(1.), (1. - b) / max(s, vec3<f32>(.00001))), vec3<f32>(1.), b >= vec3<f32>(1.));
}
fn dodge(b: vec3<f32>, s: vec3<f32>) -> vec3<f32> {
    return select(min(vec3<f32>(1.), b / max(1. - s, vec3<f32>(.00001))), vec3<f32>(0.), b <= vec3<f32>(0.));
}
fn hard_light(b: vec3<f32>, s: vec3<f32>) -> vec3<f32> {
    return select(2. * b * s, 1. - 2. * (1. - b) * (1. - s), s > vec3<f32>(.5));
}
fn soft_light(b: vec3<f32>, s: vec3<f32>) -> vec3<f32> {
    let curve = select(((16. * b - 12.) * b + 4.) * b, sqrt(b), b > vec3<f32>(.25));
    return select(b - (1. - 2. * s) * b * (1. - b), b + (2. * s - 1.) * (curve - b), s > vec3<f32>(.5));
}
fn vivid_light(b: vec3<f32>, s: vec3<f32>) -> vec3<f32> {
    return select(burn(b, 2. * s), dodge(b, 2. * s - 1.), s >= vec3<f32>(.5));
}
fn lum(c: vec3<f32>) -> f32 { return dot(c, vec3<f32>(.3, .59, .11)); }
fn sat(c: vec3<f32>) -> f32 { return max(c.r, max(c.g, c.b)) - min(c.r, min(c.g, c.b)); }
fn set_sat(c: vec3<f32>, s: f32) -> vec3<f32> {
    let lo = min(c.r, min(c.g, c.b));
    return (c - lo) * s / max(sat(c), .00001);
}
fn set_lum(c: vec3<f32>, l: f32) -> vec3<f32> {
    var color = c + l - lum(c);
    let lo = min(color.r, min(color.g, color.b));
    if lo < 0. { color = l + (color - l) * l / max(l - lo, .00001); }
    let hi = max(color.r, max(color.g, color.b));
    if hi > 1. { color = l + (color - l) * (1. - l) / max(hi - l, .00001); }
    return color;
}
fn blend_rgb(b: vec3<f32>, s: vec3<f32>, mode: u32) -> vec3<f32> {
    switch mode {
        case 4u: { return min(b, s); }
        case 5u: { return burn(b, s); }
        case 6u: { return max(vec3<f32>(0.), b + s - 1.); }
        case 7u: { return max(b, s); }
        case 8u: { return dodge(b, s); }
        case 9u: { return hard_light(s, b); }
        case 10u: { return soft_light(b, s); }
        case 11u: { return hard_light(b, s); }
        case 12u: { return vivid_light(b, s); }
        case 13u: { return clamp(b + 2. * s - 1., vec3<f32>(0.), vec3<f32>(1.)); }
        case 14u: { return select(min(b, 2. * s), max(b, 2. * s - 1.), s >= vec3<f32>(.5)); }
        case 15u: { return step(vec3<f32>(.5), vivid_light(b, s)); }
        case 16u: { return abs(b - s); }
        case 17u: { return b + s - 2. * b * s; }
        case 18u: { return max(vec3<f32>(0.), b - s); }
        case 19u: { return min(vec3<f32>(1.), b / max(s, vec3<f32>(.00001))); }
        case 20u: { return set_lum(set_sat(s, sat(b)), lum(b)); }
        case 21u: { return set_lum(set_sat(b, sat(s)), lum(b)); }
        case 22u: { return set_lum(s, lum(b)); }
        case 23u: { return set_lum(b, lum(s)); }
        default: { return s; }
    }
}

@fragment fn destination_blend(v: Vertex) -> @location(0) vec4<f32> {
    let src = layer_color(v);
    let dst = textureLoad(backdrop, vec2<i32>(v.position.xy), 0);
    // Additive shader pixels can have RGB without alpha. Give their light
    // coverage in the advanced blend equations while retaining ordinary alpha.
    let sa = max(src.a, max(src.r, max(src.g, src.b)));
    let da = max(dst.a, max(dst.r, max(dst.g, dst.b)));
    let s = clamp(src.rgb / max(sa, .00001), vec3<f32>(0.), vec3<f32>(1.));
    let b = clamp(dst.rgb / max(da, .00001), vec3<f32>(0.), vec3<f32>(1.));
    let mixed = blend_rgb(b, s, u32(channel.finish.w));
    return vec4<f32>((1. - sa) * dst.rgb + (1. - da) * src.rgb + sa * da * mixed, sa + da * (1. - sa));
}
