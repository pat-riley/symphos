// Caldera. Ray intersections with transparent flared glass and two
// reflecting planes. All radiance comes from the selected gradient.
fn ink(t:f32) -> vec3f {
    let c = colorAt(t);
    return c.rgb*c.rgb*c.a;
}

fn caustic(d:f32, width:f32) -> f32 {
    let t = d / width;
    return 1. / (1. + t*t);
}

// Fold the two axes of a patch into successively smaller mirror cells.
// The closest approach to an arc at each scale deposits a filament.
// Fade subpixel cells instead of letting them shimmer at the throat.
fn lace(coord:vec2f, pixel:f32, time:f32, relief:f32) -> vec3f {
    var q = coord;
    var weight = 1.;
    var pitch = pixel;
    let ratio = f.bands[1].y;
    var lines = vec3f(0.);
    for(var i=0u;i<u32(f.clock.w);i++){
        let n = f32(i);
        q = abs(fract(q*0.5+0.5)*2.-1.);
        let d = length(q*vec2f(0.74,1.)) - 0.64 - 0.08*cos(time+n);
        let w = 0.026*f.shape.w;
        let width = w+pitch;
        let visible = weight*(1.-smoothstep(0.08,0.67,pitch));
        let split = 0.046*f.light.z;
        lines += visible*(vec3f(caustic(d-split,width),caustic(d,width),
                     caustic(d+split,width))*w/width + vec3f(0.14*f.light.y*caustic(d,0.17)));
        q = rotate(q-vec2f(0.48,0.42),0.59 + 0.21*sin(time+0.7*n)+0.34*relief)*ratio + vec2f(0.22,0.7);
        weight *= 0.78;
        pitch *= ratio;
    }
    return lines;
}

// Signed log radius makes constant-speed phase changes look like an
// endless inward zoom. Mirror frequency about each half turn to join
// the bass and treble ends without a seam on the back of the vessel.
fn glass(p:vec3f, surface:f32, pixel:f32) -> vec3f {
    let t = f.clock.x;
    let r = max(0.001,length(p.xz));
    let bowl = surface>0.;
    let h = p.y;
    let radial = r / max(0.05,f.shape.x);
    // Start the history at the visible lip. Older notes fall down the
    // outer glass and converge on the iris across the inner surface.
    let age = clamp(select(abs(h-0.15)*0.83,1.-radial/0.472,bowl),0.,1.);
    let a = atan2(p.x,p.z+0.00001)-f.clock.y;
    let logR = log2(0.033+radial);
    let twist = f.bands[1].z;
    let angle = a + twist*select(0.92*h,logR*0.38,bowl);
    let u = angle*f.clock.z;
    let k = 95.*abs(fract(0.5+a/TAU)*2.-1.);
    let live = band(0u,k);
    let trail = spectrum(k,age);
    let echo = spectrum(95.*abs(cos(u*0.5)),age);
    let hit = f.bands[2].xyz;
    let crest = min(1.5,live*live*f.motion.x*f.bands[2].w);
    let power = min(2.,(trail*trail + echo*echo*0.54)*f.motion.x*f.motion.y);
    let fold = f.bands[1].x*(1.+0.31*f.audio.y+0.35*hit.y);
    let ripple = f.bands[1].w;
    let path = select(h*6.2,logR*1.65,bowl);
    // 100 turns of t advance the surface by 75 turns, exactly 600
    // mirror cells. Keep the phase periodic across long sessions.
    let phase = path + 0.75*t;
    let lobe = cos(u + 0.55*sin(phase)) + 0.33*cos(u*2.+phase*1.6);
    let tide = 0.44*sin(2.*a+0.63*t+path)+0.32*cos(3.*a-0.52*t-2.*path);
    let wave = phase + 0.17*fold*lobe + 0.22*ripple*tide + 0.21*power;
    let width = pixel*max(5.,f.clock.z/r);
    let motif = vec2f(0.77*cos(u+0.52*wave)+0.16*cos(3.*a-t),wave*(4./PI)) +
        vec2f(0.24*power,0.21*fold*cos(u*2.+wave));
    let arcs = lace(motif, width, t, power);
    let ridge = sin(4.6*wave+0.62*cos(2.*u+wave));
    let beam = caustic(ridge,0.09*f.shape.w + 0.5*width);
    let shimmer = 0.5+0.5*sin(3.2*wave+cos(u)+0.7*tide);
    let rays = caustic(sin(2.*u+0.49*sin(3.*u)+0.28*wave),0.18);
    let gold = ink(0.715+0.14*shimmer);
    let violet = ink(0.14+0.145*shimmer);
    let ruby = ink(0.46+0.13*shimmer);
    let core = ink(0.97);
    let hot = 0.5+0.5*cos(u+0.43*sin(2.*wave)+0.4*t);
    let split = (arcs.x*ruby*(1.-shimmer) + arcs.y*gold*shimmer + arcs.z*violet*hot);
    let echoLine = caustic(sin(8.*wave + 1.28*cos(2.*u+phase) + 0.75*fold*lobe),0.105*f.shape.w);
    let gem = mix(violet, gold, smoothstep(0.14,0.86,shimmer));
    let faceted = 0.5+0.5*cos(2.*u+0.6*sin(wave));
    let spectral = power*(0.42 + 1.12*arcs.y + 0.62*rays);
    // Open up headroom between notes. With drive off retain the ambient glass.
    let activity = max(f.audio.x,max(f.audio.y,f.audio.z));
    let base = 1.-0.68*min(1.,f.motion.x)+0.55*min(1.2,activity);
    let accent = 0.35*hit.x+0.16*hit.y;
    let spark = hit.z*(0.44*beam+0.7*arcs.z);
    let trace = mix(gold, violet, smoothstep(26.,82.,k));
    if bowl {
        let rim = 0.472 + 0.019*fold*lobe + 0.02*ripple*tide;
        let d = radial-rim+0.096*crest;
        let flower = sin(wave*2.8 + 0.32*sin(u+wave) + 0.55*fold*lobe);
        let bandLight = caustic(flower,0.21*f.shape.w);
        let reflect = caustic(d,0.012*f.shape.w)+0.45*caustic(d-0.038,0.009);
        let glow = f.light.y*caustic(d+0.05,0.12);
        let petal = (0.4+0.6*hot)*smoothstep(0.02,0.2,radial);
        let edge = (1.-smoothstep(0.475,0.555,radial))*smoothstep(0.,0.06,radial);
        var light = (violet*(0.18+0.68*bandLight)+0.29*split)*(0.37+0.74*petal);
        light += (0.45*core+gold)*(0.47*reflect+0.18*glow+0.19*spectral);
        light += ruby*(0.07+0.18*shimmer) + violet*(0.71*spectral+0.16*beam);
        let reflected = caustic(radial-0.15-0.047*lobe,0.014);
        light += violet*(reflected + 0.32*caustic(radial-0.14,0.12))*petal;
        let iris = caustic(radial-0.096-0.038*lobe,0.015*f.shape.w);
        light += (0.21*core+1.3*violet)*iris + gem*echoLine*0.44;
        light += (0.66*violet + 0.34*core)*arcs.z*caustic(radial-0.43,0.07);
        // Repeated contracting rings expose the dark throat between flashes.
        let flow = cos(logR*9. + 3.*t + fold*lobe + 0.8*power);
        let sink = smoothstep(0.06,0.43,radial);
        let loopLight = caustic(1.-flow,0.045*f.shape.w);
        light *= 0.32+0.38*sink+0.16*flow;
        light += (0.84*violet+0.18*core)*loopLight*(0.27+0.82*petal);
        light *= base+accent;
        light += (0.66*core+trace)*crest*(2.1*reflect+0.38*glow);
        light += core*spark*petal;
        return light*edge*surface*0.86;
    }
    let edge = (1.-smoothstep(0.54,0.79,h))*smoothstep(-1.48,-0.86,h);
    let neck = h-0.148+0.036*fold*lobe-0.15*crest+0.019*ripple*tide;
    let furnace = caustic(neck,0.103);
    let foot = caustic(h+0.43+0.027*lobe,0.035);
    let gather = furnace*(0.21+0.95*hot+0.36*rays);
    let strands = caustic(sin(u*4.+sin(2.*u)+wave*0.24),0.13);
    let curtain = 0.42*hot+0.38*rays+0.43*strands;
    let reflection = 0.14+0.42*shimmer+0.27*hot;
    let upper = smoothstep(0.17,0.58,h);
    let ring = sin(42.*h+0.9*t+0.67*tide+0.27*lobe);
    let rims = caustic(ring,0.14*f.shape.w);
    var light = split*(0.105+0.58*reflection+foot*0.49)*(1.-upper*0.8);
    light += ruby*(0.08*curtain+0.52*gather+0.92*foot+0.06*beam);
    light += gold*(gather*(1.43*f.light.y+1.56*curtain)+beam*0.09+foot*0.4);
    light += violet*(0.03*curtain+0.04*shimmer+0.15*arcs.z*faceted+0.36*spectral);
    light += core*(0.14+f.audio.z*0.21)*(rays*arcs.y+0.24*beam)*hot;
    light += (gold*0.65+ruby*0.34)*spectral;
    light += (gold*0.55+core*0.45)*(0.15+1.15*rims)*upper*reflection;
    // Short copies of the current land in the flared base. A second
    // frequency scale picks out the tiny repeating scallops below it.
    let scallops = wave + 0.094*fold*sin(4.*u+0.35*sin(3.*wave));
    let fringe = caustic(sin(4.*scallops+1.4*cos(u+0.4*wave)),0.14*f.shape.w);
    let lower = 1.-smoothstep(-0.53,-0.15,h);
    let bandGlow = caustic(h+0.46+0.04*ripple*tide,0.096);
    light += (gem*0.55+0.11*core)*fringe*lower;
    light += (gold*1.3+core*0.31)*bandGlow*(arcs.y+0.64*echoLine);
    light += (ruby+violet*0.34)*lower*(0.16+0.22*strands+0.3*arcs.x);
    light += (violet*0.86+gold*0.57)*arcs.y*caustic(h-0.37,0.11);
    light += gem*(0.22*echoLine+0.26*fringe)*reflection;
    light *= base+accent*furnace;
    light += (0.66*core+trace)*crest*(2.*caustic(neck,0.014*f.shape.w)+0.44*furnace);
    light += core*spark*(0.24+upper+0.55*furnace);
    return light*edge;
}

@fragment fn fragment(v:V)->@location(0) vec4f {
    let pixel = 2.*length(dpdy(v.uv))/f.view.y;
    var screen = ((v.uv*2.-1.-vec2f(f.view.z,-f.view.w))*vec2f(f.view.x,-1.))/f.view.y;
    let t = f.clock.x;
    // Low frequency refraction shared by all intersections.
    let w = sin(rotate(screen,0.66)*10.+vec2f(t,-t))+0.42*sin(screen.yx*21.-0.61*t);
    screen += f.bands[1].w*(0.01+0.004*f.audio.y)*w;
    let m = mat3x3f(f.axis_x.xyz,f.axis_y.xyz,f.axis_z.xyz);
    var o = transpose(m)*vec3f(screen,0.);
    var d = transpose(m)*vec3f(0.,0.,1.);
    o.y /= f.shape.y;
    d.y /= f.shape.y;
    let pull = 0.14*f.audio.x + 0.24*f.bands[2].x;
    let throat = f.shape.x*(1.-min(0.43,pull*f.audio.w));
    let radius = 0.51*throat;
    let flare = f.shape.z*0.75;
    // x² + z² = radius² + flare² (y - neck)²
    let origin = o - vec3f(0.,0.15,0.);
    let metric = vec3f(1.,-flare*flare,1.);
    let a = dot(d*metric,d);
    let b = dot(origin*metric,d);
    let c = dot(origin*metric,origin)-radius*radius;
    let disc = b*b-a*c;
    var light = vec3f(0.);
    if disc>0. {
        let root = sqrt(disc);
        let q = -b-select(-root,root,b>=0.);
        let hit = vec2f(q/select(a,1e-6,abs(a)<1e-6),c/q);
        let focus = min(1.8,0.40+0.095/(root+0.06))*smoothstep(0.,0.024,disc);
        for(var i=0;i<2;i++){
            let p = o+d*hit[i];
            if abs(p.y)<1.48 {
                let farWall = smoothstep(-0.2,0.2,-dot(p,d));
                light += glass(p,0.,pixel)*focus*(1.-0.43*farWall);
            }
        }
    }
    if abs(d.y)>0.001 {
        for(var i=0;i<2;i++){
            let y = select(0.185,-0.595,i==1);
            let p = (o + d*((y-o.y)/d.y)) * vec3f(f.shape.x/throat,1.,f.shape.x/throat);
            if length(p.xz)<0.74*f.shape.x {
                light += glass(p,select(1.,0.51,i==1),pixel)*smoothstep(0.,0.15,abs(d.y));
            }
        }
    }
    let hdr = max(light,vec3f(0.))*f.light.x;
    // Increase color separation in the overlapping caustics while
    // keeping neutral gradients neutral and preserving transparent shadows.
    let peak = max(0.001,max(hdr.r,max(hdr.g,hdr.b)));
    let rgb = 1.-exp(-1.53*hdr*pow(hdr/peak,vec3f(0.46)));
    let bg = f.bands[0];
    let alpha = max(rgb.r,max(rgb.g,rgb.b));
    return vec4f(rgb+bg.rgb*bg.a*(1.-alpha),alpha+bg.a*(1.-alpha))*f.light.w;
}
