// Floraison. Instances share a 12 x 16 grid. The root, open whorls, folded
// bud scales and three lateral blossoms share the same curved spine.
struct Blossom {
    @builtin(position) clip: vec4f,
    @location(0) normal: vec3f,
    @location(1) pigment: vec4f,
    @location(2) uv: vec2f,
    @location(3) finish: vec3f,
}

fn camera(p:vec3f)->vec3f {
    return f.axis_x.xyz*p.x+f.axis_y.xyz*p.y+f.axis_z.xyz*p.z;
}
fn vertexOut(p:vec3f, n:vec3f, uv:vec2f, dye:f32, ao:f32, energy:f32, leaf:f32)->Blossom {
    let q=camera(p);
    let lens=1.0-0.13*q.z;
    let scale=min(1.,f.view.x/0.86)*f.view.y;
    let xy=q.xy*vec2f(1./f.view.x,1.)*scale+f.view.zw*lens;
    let clip=vec4f(xy,0.5*lens-0.16*q.z,lens);
    let ink=colorAt(dye);
    return Blossom(clip,camera(n),ink,uv,vec3f(ao,energy,leaf));
}

fn bandPower(k:u32,row:u32)->f32 {
    return bitcast<f32>(f.history[row][k/4u][k%4u]);
}
fn response(k:u32,h:f32)->f32 {
    let age=clamp((0.89-h)*25.,0.,22.);
    let y=max(0.,age-f.clock.z)+min(1.,age/max(f.clock.z,0.001));
    let row=u32(y);
    let past=mix(bandPower(k,row),bandPower(k,min(row+1u,23u)),fract(y));
    return min(1.6,mix(bandPower(k,0u),past,f.motion.w)*f.motion.z);
}

// x, depth, height and relative radius of each growing tip.
const TIPS=array<vec4f,8>(
    vec4f(-0.19,-0.12,1.59,1.0),vec4f(0.34,-0.19,1.43,0.92),
    vec4f(-0.41,0.15,1.04,0.77),vec4f(0.045,0.31,1.21,0.92),
    vec4f(0.45,0.16,0.93,0.76),vec4f(-0.53,-0.31,1.29,0.7),
    vec4f(0.04,-0.46,1.37,0.68),vec4f(0.6,-0.24,1.16,0.67)
);
fn path(h:f32,i:f32,tip:vec4f)->vec3f {
    let t=f.clock.x;
    let phase=6.8*h-t*0.92+i*2.41;
    let fan=smoothstep(0.,0.85,h)*(0.30+0.81*f.shape.x)*f.shape.y;
    let wave=vec2f(sin(phase),cos(phase*1.17));
    let swing=vec2f(sin(4.5*h-t*0.6),cos(5.*h-t*0.5));
    let pulse=0.5+0.5*sin(phase-1.2);
    let xy=tip.xy*fan+f.motion.y*h*(0.13*wave+0.099*swing)*(1.+0.35*f.audio.y);
    return vec3f(xy.x,-0.914+h*(tip.z+0.064*pulse+0.035*f.audio.x),xy.y);
}
fn ring(a:f32)->vec2f {return vec2f(cos(a),sin(a));}
fn roundBox(x:f32)->f32 {return sign(x)*pow(abs(x),0.40);}
fn safeUnit(p:vec3f)->vec3f {return p*inverseSqrt(max(dot(p,p),1e-15));}

// Local longitudinal, lateral and vertical coordinates of a folded corolla.
// The lip curls back while its fluted sides lift and the central rib stays low.
fn blade(x:f32,v:f32,open:f32,phase:f32,flex:f32,wide:f32)->vec3f {
    let a=(1.-open)*1.31-0.25;
    let curl=f.motion.x*(0.46+0.29*open);
    let bell=pow(max(0.00001,sin(PI*v)),0.60);
    let w=wide*(0.035+bell*(0.52+0.69*v));
    let fold=sin(PI*x*2.5+0.4*sin(phase))*0.015+0.154*x*x;
    let arch=0.08*sin(PI*v)+curl*v*v*(v-0.51)+bell*fold;
    let ripple=flex*v*v*(0.148*sin(phase+4.*v+x)+0.045*x*cos(phase*1.4));
    let bend=rotate(vec2f(v-0.20*curl*v*v*v,arch+ripple),a);
    return vec3f(bend.x,x*w+0.09*flex*sin(phase+2.*v)*v*v,bend.y);
}

@vertex fn surface(@builtin(vertex_index) index:u32,@builtin(instance_index) instance:u32)->Blossom {
    let uv=vec2f(f32(index%13u)/12.,f32(index/13u)/16.);
    let x=2.*uv.x-1.;
    let v=uv.y;
    let circle=ring(TAU*uv.x);
    let cfg=f.bands[0];
    let style=f.bands[1];
    let dye=f.bands[2];
    let petals=u32(cfg.y);
    let stem=instance/u32(cfg.w);
    let id=instance%u32(cfg.w);
    let i=f32(stem);
    var tip=TIPS[stem];
    if cfg.x==1. { tip=vec4f(0.,0.,1.56,1.47); }
    let t=f.clock.x;
    let bloom=f.shape.x;
    let twist=style.y;
    let leafEnd=1u+2u*petals*u32(cfg.z);
    let budEnd=leafEnd+4u*petals;
    let bud=id>=leafEnd && id<budEnd;
    let flower=id>=budEnd;
    let sideIndex=(max(id,budEnd)-budEnd)/(2u*petals+2u);
    let sidePart=(max(id,budEnd)-budEnd)%(2u*petals+2u);
    let part=max(id,1u)-1u;
    var k=(part/2u)%petals;
    var h=(f32(part/(2u*petals))+f.clock.y)/cfg.z;
    var filament=part%2u==1u;
    if id==0u { h=v; }
    if bud {
        k=(id-leafEnd)%petals;
        h=0.835+0.050*f32((id-leafEnd)/petals);
    }
    if flower {
        h=0.27+0.195*f32(sideIndex)+0.056*sin(4.*i+f32(sideIndex));
        k=min((max(1u,sidePart)-1u)/2u,petals-1u);
        filament=sidePart%2u==0u;
    }
    let power=response(k,h);
    let breath=sin(11.7*h-2.68*t+2.7*i);
    let wave=sin(6.2*h-1.42*t+2.7*i);
    let open=clamp(bloom*(0.79+0.23*breath+0.16*wave+0.60*power+0.16*f.audio.x),0.,1.28);
    let angle=TAU*f32(k)/cfg.y+2.4*i+twist*h*12.+0.46*sin(h*5.+i-t*0.77);
    var origin=path(h,i,tip);
    var up=safeUnit(path(h+0.002,i,tip)-path(h-0.002,i,tip));
    var east=safeUnit(cross(up,vec3f(0.,0.,1.)));
    var north=cross(east,up);
    let radius=tip.w*(0.015+0.017*sin(h*PI))*(1.+0.12*f.audio.x);
    if id==0u {
        let n=east*circle.x+north*circle.y;
        return vertexOut(origin+n*radius,n,uv,dye.x-0.105*dye.w,0.67,0.,0.);
    }
    if flower {
        let direction=1.36+2.24*f32(sideIndex)+i*2.44+0.42*wave;
        let outward=east*cos(direction)+north*sin(direction);
        let branch=tip.w*style.w*(0.08+0.135*bloom)*(0.86+0.14*wave);
        let foot=origin;
        east=normalize(cross(up,outward));
        up=normalize(outward+up*(0.4+0.18*breath));
        north=cross(east,up);
        if sidePart==2u*petals+1u {
            let n=east*circle.x+north*circle.y;
            return vertexOut(foot+up*branch*v+n*0.012*style.w*(1.-0.52*v),n,uv,dye.x,0.64,0.,0.);
        }
        origin=foot+up*branch;
    }
    let ray=east*cos(angle)+north*sin(angle);
    let tangent=north*cos(angle)-east*sin(angle);
    let phase=2.7*t-10.*h+i+TAU*f32(k)/cfg.y;
    let flex=style.x*(0.42+power+0.22*f.audio.y);
    if bud {
        // Rounded rectangular scales peel away in opposing ranks.
        let rank=f32((id-leafEnd)/petals);
        let size=style.z*tip.w*(0.86+0.14*bloom);
        let center=origin+ray*size*(0.061-0.013*rank);
        let peel=0.22+(0.68-0.19*rank)*open+0.14*power;
        let axis=up*cos(peel)-ray*sin(peel);
        let across=ray*cos(peel)+up*sin(peel);
        let z=2.*v-1.;
        let cap=pow(max(0.,1.-pow(abs(z),6.)),0.22);
        let block=across*roundBox(circle.x)*0.022+tangent*roundBox(circle.y)*((0.191-0.019*rank)/cfg.y);
        let p=center+size*(axis*(z*0.092+0.012)*(1.+0.43*power)+block*cap);
        let n=safeUnit((across*circle.x*abs(circle.x)+tangent*circle.y*abs(circle.y))*cap+axis*z*z*z*z*z);
        return vertexOut(p,n,uv,dye.y+dye.w*(0.038*rank-0.095+0.052*power),0.77+0.23*v,power,0.);
    }
    let fade=smoothstep(0.,0.13,h)*(1.-smoothstep(0.82,1.,h));
    let span=tip.w*select(0.158*fade,0.098*style.w,flower);
    let reach=span*f.shape.z*(0.47+0.68*open+0.60*power*bloom);
    if flower && sidePart==0u {
        let n=(east*circle.x+north*circle.y)*sin(PI*v)+up*cos(PI*v);
        return vertexOut(origin+span*(0.244*n+up*0.119),n,uv,dye.y,1.,power,0.);
    }
    let center=origin+ray*select(radius*0.73,0.,flower);
    if filament {
        // A bent thread ending in a small drop of pollen.
        let u=min(1.,v*1.333333);
        let theta=(1.-open)*1.17+0.11;
        let shaft=rotate(vec2f(u*0.95,0.46*u*u+0.12*flex*sin(phase)*u*u),theta);
        let head=max(0.,v-0.75)*4.;
        let n=ray*circle.x+tangent*circle.y;
        let thick=select(0.012,0.059*sin(PI*head),v>0.75);
        let p=center+reach*(ray*shaft.x+up*(shaft.y+head*0.10)+n*thick);
        let normal=select(n,n*sin(PI*head)-up*cos(PI*head),v>0.75);
        return vertexOut(p,normal,uv,dye.z,0.8+0.24*u,power,0.);
    }
    let width=f.shape.w*select(2.48,3.22,flower)/cfg.y;
    let basis=mat3x3f(ray,tangent,up);
    let unfurl=select(open,0.56+0.64*open,flower);
    let p=blade(x,v,unfurl,phase,flex,width);
    let dx=blade(x+0.005,v,unfurl,phase,flex,width)-p;
    let dv=blade(x,v+0.003,unfurl,phase,flex,width)-p;
    let n=basis*safeUnit(cross(dx,dv));
    let color=dye.x+dye.w*(-0.108+0.212*v+0.06*power+0.032*wave);
    return vertexOut(center+reach*(basis*p),n,uv,color,0.43+0.56*smoothstep(0.,0.87,v),power,1.);
}

@fragment fn fragment(in:Blossom)->@location(0) vec4f {
    var n=safeUnit(in.normal);
    if n.z<0. { n=-n; }
    let key=normalize(vec3f(-0.54,0.86,0.36));
    let facing=dot(n,key);
    let diffuse=0.37+0.65*smoothstep(-0.34,1.,facing);
    let rim=pow(1.-clamp(n.z,0.,1.),3.);
    let halfAngle=normalize(key+vec3f(0.,0.,1.));
    let specular=pow(max(0.,dot(n,halfAngle)),19.);
    let u=abs(2.*in.uv.x-1.);
    let veins=sin(33.*u+in.uv.y*3.)*0.053+0.14*exp(-u*29.)+0.12*pow(u,8.);
    let micro=fract(52.982*fract(dot(in.clip.xy,vec2f(0.06711,0.005837))));
    let grain=(micro-0.5)*0.046;
    let pigment=in.pigment.rgb;
    let energy=in.finish.y;
    let shine=f.light.y*(specular*0.40+rim*(0.22+f.audio.z*0.18));
    let lighting=diffuse+veins*in.finish.z*f.light.z+0.19*energy+grain;
    let rgb=(pigment*lighting+shine*sqrt(pigment))*f.light.x*in.finish.x;
    let alpha=in.pigment.a*f.light.w;
    if alpha<0.001 { discard; }
    return vec4f(rgb*alpha,alpha);
}
