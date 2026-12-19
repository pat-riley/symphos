// Shared by the two Studio fields, independently of installed Season shaders.
struct Frame {
    clock: vec4f, shape: vec4f, motion: vec4f, audio: vec4f, view: vec4f,
    axis_x: vec4f, axis_y: vec4f, axis_z: vec4f, light: vec4f, color: vec4f,
    gradient: array<vec4f,8>, palette: vec4f, bands: array<vec4f,24>,
    history: array<array<vec4u,6>,24>,
    gradient_positions: array<vec4f,2>,
}
@group(0) @binding(0) var<uniform> f: Frame;
const PI=3.14159265;
const TAU=6.2831853;
struct V { @builtin(position) pos: vec4f, @location(0) uv: vec2f }
@vertex fn vertex(@builtin(vertex_index) i:u32)->V {
    let p=array<vec2f,3>(vec2f(-1,-1),vec2f(3,-1),vec2f(-1,3))[i];
    return V(vec4f(p,0,1),p*vec2f(0.5,-0.5)+0.5);
}
fn rotate(p:vec2f,a:f32)->vec2f {
    let c=cos(a); let s=sin(a);
    return vec2f(c*p.x-s*p.y,s*p.x+c*p.y);
}
fn orient(p:vec3f)->vec3f {
    let v=p*vec3f(1,-1,1);
    return vec3f(dot(f.axis_x.xyz,v),dot(f.axis_y.xyz,v),dot(f.axis_z.xyz,v));
}
fn colorAt(u:f32)->vec4f {
    let n=u32(clamp(f.palette.x,2.0,8.0));
    let t=clamp(u*f.color.y+f.color.x,0.0,1.0);
    if f.palette.w>0.5 { return positioned_gradient(f.gradient,f.gradient_positions,n,f.palette.y>0.5,t,1.0); }
    let x=select(t*f32(n-1u),fract(t)*f32(n),f.palette.y>0.5);
    let i=min(u32(x),n-1u);
    return mix(f.gradient[i],f.gradient[(i+1u)%n],fract(x));
}
fn tone(light:vec3f, alpha:f32)->vec4f {
    let c=vec3f(1)-exp(-light*max(f.light.x,0.0));
    let a=clamp(alpha,0.0,1.0)*f.light.w;
    return vec4f(c*a,a);
}
@fragment fn fragment(v:V)->@location(0) vec4f {
    let p=(v.uv*2.0-1.0)*vec2f(f.view.x,-1.);
    if f.clock.y<3.5 { return fly(p); }
    return hologram(p);
}
