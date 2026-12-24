// Aurelia. Intersect a stretched, tilted hemisphere analytically, retaining
// both crossings so the open lip and the inner surface are visible from below.
fn hash(p: vec2f) -> f32 {
    var q = fract(vec3f(p.xyx) * vec3f(0.1031, 0.1030, 0.0973));
    q += dot(q, q.yzx + 33.33);
    return fract((q.x + q.y) * q.z);
}

fn flare(p: vec2f, px: f32) -> f32 {
    let d = length(p);
    let spike = exp(-abs(p.x) / (0.002 + px) - abs(p.y)*9.)
              + exp(-abs(p.y) / (0.002 + px) - abs(p.x)*6.);
    return 4.*exp(-d*42.) + 0.7*exp(-d*9.) + 1.04*spike;
}
fn shell(p: vec2f, h: f32, z: f32, root: f32, phase: f32, grain: f32, px: f32) -> vec4f {
    let height = clamp(h,0.,1.);
    // Mirror bass to treble on either side of the mouth. The wrap and
    // the back of the bell meet without a high-to-low band discontinuity.
    let u = atan2(z, p.x + 1e-6);
    let x = abs(u) / PI * 95.;
    let a = spectrum(x, height) * f.motion.x;
    let fold = cos(u*6. + height*2. + phase*0.62);
    let fresnel = pow(1. - root, 1.6);
    let body = pow(1. - height, 2.6);
    let highlight = pow(max(0.,0.5 + 0.5*cos(u*2. - phase*0.42)), 6.);
    let cool = colorAt(0.035 + 0.27 * root);
    let gold = colorAt(0.48 + 0.20 * body + 0.06 * highlight);
    let crown = smoothstep(0.25, 1., height);
    let scatter = (0.046 + 0.42 * fresnel + 0.62 * crown) * (0.6 + 0.4 * crown);
    let heat = body*(0.61 + 1.16*highlight + 0.34*f.audio.x) +
               (1. - crown)*(0.038 + 0.61*fresnel + 0.043*fold*fold);
    // Spectrum mode grows luminous, tapered flutes up the glass. History
    // mode follows the measured energy on both axes of the surface.
    let flute = 0.71 + 0.29*cos(x*TAU);
    let mask = 1. - smoothstep(0.82,1.,height);
    let reach = 1. - smoothstep(0.04 + 0.59*a,0.12 + 0.59*a,height);
    let relief = f.motion.y*mask*a*select(0.065 + reach*flute, 0.97, f.motion.z>0.5);
    let hot = colorAt(0.60 + 0.21*min(a,1.));
    var light = cool.rgb * cool.a * scatter + gold.rgb * gold.a * heat;
    light += hot.rgb * hot.a * relief * (0.72 + 0.54*f.audio.y);
    // A second focus rolls across the membrane like light through a lens.
    let lens = vec2f(p.x - 0.25*sin(phase*0.45), p.y - 0.31);
    let edge = length(vec2f(lens.x + lens.y*0.19, lens.y*0.64)) - 0.46;
    let line = exp(-abs(edge)*select(70.,7.,edge<0.));
    let caustic = line*(0.18 + 0.82*smoothstep(-0.25,0.36,lens.x))*(1.-crown*0.72);
    let internal = colorAt(0.74 + 0.11*highlight);
    light += f.shape.y*internal.rgb*internal.a*caustic*(1.65 + f.audio.y);
    light *= max(0.,1. + grain*f.light.y*0.69);
    let alpha = (0.16 + 0.26*fresnel + 0.16*body) * mix(gold.a,cool.a,crown);
    let lip = smoothstep(-px,px,h);
    return vec4f(light,alpha)*lip;
}

fn bell(screen: vec2f, info: vec4f, pose: vec4f, grain: f32, pixel: f32) -> vec4f {
    let radius = max(0.001,info.z);
    let q = (screen-info.xy)/radius;
    let px = pixel/radius;
    var p = rotate(q, pose.x);
    if abs(p.x)>1.27 || p.y < -abs(pose.y)-0.6 || p.y>max(1.,pose.z)+0.3 { return vec4f(0.); }
    let warp = 0.012*sin(pose.w + p.x*4.2) + 0.023*f.audio.y*cos(p.x*7.-pose.w);
    p.y -= warp * (1.-min(abs(p.y),1.));
    p.x *= 1.+0.067*sin(pose.w-2.8*p.y)*smoothstep(0.,0.8,p.y);
    let tilt = pose.y;
    let c = sqrt(max(0.,1.-tilt*tilt));
    let stretch = pose.z*c;
    let span2 = stretch*stretch + tilt*tilt;
    let span = sqrt(span2);
    if abs(p.x)>1.19 || p.y > span + 0.22 || p.y < -abs(tilt)-0.50 { return vec4f(0.); }
    let ellipse = vec2f(p.x,p.y/span);
    let d = dot(ellipse,ellipse);
    let root = sqrt(max(0.,1.-d));
    let middle = vec2f(stretch,tilt)*p.y/span2;
    let step = vec2f(-tilt,stretch)*root/span;
    let front = middle + step;
    let back = middle - step;
    let phase = pose.w;
    var layer = vec4f(0.);
    if d<1.+2.*px {
        let aa = 1.-smoothstep(1.-2.*px,1.+2.*px,d);
        if back.x > -px {
            layer = shell(p,back.x,back.y,root,phase,grain,px)*0.65;
        }
        if front.x > -px {
            let skin = shell(p,front.x,front.y,root,phase,grain,px);
            layer = skin + layer*(1.-skin.a);
        }
        layer *= aa;
    }
    let lip = max(0.008,abs(tilt));
    let r = vec2f(p.x,p.y/lip);
    // First-order ellipse distance, normalized by the gradient direction.
    // A raw gradient makes the whole quad glow for near-edge-on views.
    let border = abs(length(r)-1.)*lip*max(1.,length(r)) / max(0.001,length(vec2f(r.x*lip,r.y)));
    let edge = 1.-smoothstep(0.,px*1.4 + 0.002,border);
    let focus = 0.31*sin(phase*0.45+0.5);
    let lamp = colorAt(0.8);
    let line = (edge + 0.32*exp(-border*36.))*(0.35 + 0.95*exp(-abs(p.x-focus)*3.));
    layer = vec4f(layer.rgb + lamp.rgb*lamp.a*line*f.shape.x*(1.+f.audio.z), layer.a);
    let local = p-vec2f(focus,-0.73*lip);
    let star = flare(local,px)*f.shape.z*(1.-smoothstep(0.27,0.48,length(local)));
    let sparkle = colorAt(0.98);
    layer = vec4f(layer.rgb + sparkle.rgb*sparkle.a*star*(1.+1.35*f.audio.z), layer.a);
    if f.clock.y>0.5 && radius>0.36*min(1.,f.view.x) {
        let dy = abs(p.y);
        let tick = max(abs(p.x)-0.031,abs(dy-0.24*round(dy/0.24)));
        let axis = min(abs(p.x),tick);
        let marks = smoothstep(0.36,0.45,radius/min(1.,f.view.x))*(1.-smoothstep(0.,1.15*px,axis))*(1.-smoothstep(span,span+0.14,p.y))*smoothstep(-lip-0.36,-lip-0.27,p.y);
        layer = vec4f(layer.rgb + lamp.rgb*lamp.a*marks*0.55,layer.a);
    }
    return layer*info.w;
}
@fragment fn fragment(v:V)->@location(0) vec4f {
    let pixel = 2.*length(dpdy(v.uv))/f.view.y;
    let screen = ((v.uv*2.-1.-vec2f(f.view.z,-f.view.w))*vec2f(f.view.x,-1.))/f.view.y;
    let grain = hash(v.pos.xy)+hash(floor(v.pos.xy*0.49))-1.;
    var light = vec3f(0.);
    var alpha = 0.;
    // A sparse layer of motes counterflows past the ascending bells.
    if f.shape.w>0. {
        let cell = screen*12.+vec2f(0.,f.clock.w*27.);
        let id = floor(cell);
        let point = vec2f(hash(id),hash(id+39.));
        let r = length(fract(cell)-mix(vec2f(0.1),vec2f(0.9),point));
        let speck = exp(-r*r/max(0.00022,144.*pixel*pixel))*pow(hash(id+7.),5.);
        let hue = colorAt(point.x);
        light += hue.rgb*hue.a*speck*f.shape.w*(1.+f.audio.z);
    }
    for(var i=0u;i<u32(f.clock.z);i++){
        let layer = bell(screen,f.bands[2u*i],f.bands[2u*i+1u],grain,pixel);
        light += (1.-alpha)*layer.rgb;
        alpha += (1.-alpha)*layer.a;
    }
    let blue = colorAt(0.27);
    let fog = f.light.z * (0.57 + grain*0.103) * blue.a;
    light += blue.rgb * fog*(1.-alpha);
    let rgb = 1.-exp(-light*f.light.x);
    let coverage = max(alpha+(1.-alpha)*fog,max(rgb.r,max(rgb.g,rgb.b)));
    return vec4f(rgb,coverage)*f.light.w;
}
