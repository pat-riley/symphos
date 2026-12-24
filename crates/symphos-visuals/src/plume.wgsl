// Each brush mark is a bent, round-capped distance field. Defocus widens
// coverage while reducing density so distant crests stay soft.
override SRGB: bool = false;
struct Ink {
    @builtin(position) clip: vec4f,
    @location(0) local: vec2f,
    @location(1) shape: vec4f,
    @location(2) color: vec4f,
    @location(3) finish: vec4f,
}
@vertex fn vertex(@builtin(vertex_index) index:u32,
                  @location(0) pose:vec4f, @location(1) shape:vec4f,
                  @location(2) color:vec4f, @location(3) finish:vec4f)->Ink {
    let corner=array<vec2f,6>(vec2f(-1,-1),vec2f(1,-1),vec2f(-1,1),
                               vec2f(-1,1),vec2f(1,-1),vec2f(1,1))[index];
    if shape.y==0. { return Ink(vec4f(corner,0,1),corner,shape,color,finish); }
    let pad=shape.y+1.5*shape.z+0.003;
    let uv=corner*vec2f(pad+abs(finish.z),shape.x+pad);
    let c=cos(pose.w);
    let s=sin(pose.w);
    let delta=vec2f(c*uv.x+s*uv.y,c*uv.y-s*uv.x);
    let p=(pose.xy+delta)/vec2f(finish.w,1.);
    return Ink(vec4f(p,0,1),uv,shape,color,finish);
}
fn noise(p:vec2f)->f32 {
    return fract(dot(fract(vec2f(p.xy)*vec2f(0.1031,0.11369)),fract(vec2f(p.yx)*vec2f(0.13787,0.11317)))*113.57);
}
fn composite(rgb:vec3f,a:f32)->vec4f {
    let c=clamp(rgb,vec3f(0),vec3f(1));
    if SRGB { return vec4f(pow(c,vec3f(2.2))*a,a); }
    return vec4f(c*a,a);
}
@fragment fn fragment(ink:Ink)->@location(0) vec4f {
    let grain=(noise(ink.clip.xy)+noise(ink.clip.yx+13.73)-1.)*ink.finish.y;
    let halfLen=ink.shape.x;
    let r=ink.shape.y;
    let blur=ink.shape.z;
    let t=clamp(ink.local.y/max(0.0001,halfLen),-1.,1.);
    let offset=vec2f(ink.local.x-ink.finish.z*t*t,ink.local.y-halfLen*t);
    let dist=length(offset);
    let aa=0.61*max(fwidth(ink.local.x),fwidth(ink.local.y));
    if r==0. {
        let vignette=1.-0.12*dot(ink.local,ink.local);
        return composite(ink.color.rgb*vignette+grain*0.060,ink.color.a);
    }
    let softness=max(aa,blur);
    let cover=(1.-smoothstep(r-softness,r+softness,dist))*min(1.,1.3*r/softness);
    let light=ink.finish.x;
    let nx=offset.x/r;
    let rim=1.-smoothstep(0.,max(aa,0.24*r+0.5*blur),abs(dist-r+0.10*r));
    let thread=max(0.,1.-light)*ink.shape.w*rim*min(1.,r/softness);
    let sheen=0.92+0.22*t-0.18*min(abs(nx),1.)+0.1*max(0.,1.-abs(nx+0.44)*3.);
    let dye=ink.color.rgb*(light*sheen+thread)+grain*(0.037+0.06*light);
    return composite(dye,cover*ink.color.a);
}
