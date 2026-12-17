// Positive and negative pressure use opposite sides of the gradient. The
// sectional views evaluate this same function on two orthogonal planes.
fn pressure(point:vec3f, phase:f32, k:f32, drive:vec3f)->f32 {
    let q=rotate(point.xy,point.z*f.shape.w+0.16*sin(phase));
    let p=vec3f(q,point.z);
    let r=length(q);
    let a=atan2(q.y,q.x+0.000001);
    let mode=u32(f.clock.z);
    let azimuth=3.*a+phase*0.74;
    let axisFade=smoothstep(0.,0.19,r);
    let layer=k*p.z+phase*0.48;
    let radial=k*length(p);
    let bass=drive.x;
    let mid=drive.y;
    let high=drive.z;
    if mode==0u {
        // The torus winds three times in longitude and twice in latitude.
        let meridian=atan2(p.z,r-0.48+0.000001);
        let torus=length(vec2f(r-0.48,p.z));
        let braid=cos(azimuth-2.*meridian+phase)*axisFade;
        let carrier=cos(k*torus+1.3*braid-0.7*phase);
        let nodal=cos(radial+sin(azimuth)*(1.4+mid)*axisFade+phase*0.55);
        let core=sin(azimuth+layer*0.48)*sin(9.*r-1.5*bass);
        let lock=cos(azimuth-2.*meridian+phase)*smoothstep(0.,0.16,torus)*axisFade;
        return mix(nodal,carrier,0.32*smoothstep(0.,0.16,torus))+0.52*core*axisFade
            +0.28*cos(layer+q.y*5.)+0.28*lock;
    }
    if mode==1u {
        let u=p*k*0.59;
        let v=p*(k*0.34+mid);
        return cos(u.x+phase)*cos(v.y)-cos(u.y-phase)*cos(v.x)
             + 0.48*sin(layer+phase)*cos(5.*r);
    }
    if mode==2u {
        let petals=cos(azimuth*2.+r*4.-phase)*axisFade;
        return cos(k*r+petals*(1.6+high)+p.z*3.)*cos(0.55*layer)
             +0.55*sin(azimuth-1.6*phase)*sin(radial)*axisFade;
    }
    if mode==3u {
        let center=vec3f(0.33+0.08*bass,0.16*sin(phase),0.18*cos(phase));
        return 0.68*(sin(k*length(p-center)-phase)+sin(k*length(p+center)+phase))
             +0.36*cos(layer+2.*mid);
    }
    if mode==4u {
        let u=p*k*0.85;
        return 0.63*(cos(u.x+phase)+cos(dot(u.xy,vec2f(-0.5,0.866))-phase*0.6)
             +cos(dot(u.xy,vec2f(-0.5,-0.866))+u.z*0.75))+0.3*sin(layer);
    }
    let orbit=length(vec2f(r-0.54,p.z*1.6));
    return sin(k*orbit-1.8*phase)*cos(azimuth+2.*p.z)*axisFade
         +0.62*sin(radial+3.*cos(2.*a)*r+phase);
}

fn hologram(screen:vec2f)->vec4f {
    let time=f.clock.x;
    let drive=f.audio.xyz*f.motion.y;
    let zoom=f.view.y*f.shape.y*(0.88+0.065*drive.x);
    var p=(screen-f.view.zw)/(zoom*min(1.,f.view.x));
    var view=u32(f.motion.w);
    if view==3u {
        // Reflow the two sections below the field on portrait canvases.
        let wide=f.view.x>=1.;
        let canvas=select(screen.yx,screen,wide);
        let span=select(1.,f.view.x,wide);
        let side=select(f.view.x,1.,wide);
        let size=min(span/1.5,side);
        let center=canvas.x*select(-1.,1.,wide);
        if center>0.5*size {
            view=select(2u,1u,canvas.y>0.);
            let offset=vec2f(size*select(-1.,1.,wide),select(-0.5,0.5,canvas.y>0.)*size);
            let local=canvas-offset;
            p=select(local.yx,local,wide)/(size*0.46);
        } else {
            view=0u;
            let local=canvas+vec2f(0.5*size*select(-1.,1.,wide),0.);
            p=(select(local.yx,local,wide)/size-f.view.zw)/zoom;
        }
    }
    let r=length(p);
    if r>1.04 {return vec4f(0);}
    let phase=time*1.25+0.75*drive.y;
    let k=f.shape.x*4.55+1.5*drive.x;
    let width=f.shape.z*4.5;
    let softness=0.04+f.light.y*0.34;
    let full=view==0u;
    let section=f.audio.w;
    let chord=sqrt(max(0.,1.-r*r));
    let count=select(1u,u32(f.clock.w*0.65),full);
    let step=2.*chord/f32(count);
    let right=orient(vec3f(1,0,0));
    let up=orient(vec3f(0,1,0));
    let forward=orient(vec3f(0,0,1));
    let ray=normalize(forward-select(0.18,0.,f.motion.z>0.5)*(right*p.x+up*p.y));
    let origin=(right*p.x+up*p.y);
    let offset=origin-ray*dot(ray,origin);
    var rgb=vec3f(0.);
    var coverage=0.;
    let outline=select(sqrt(1.-section*section),1.,full);
    let guide=exp(-abs(r-outline)*250.)*f.color.z*0.7;
    let rim=colorAt(0.27);
    for(var i=0u;i<count;i++){
        let depth=chord-(f32(i)+0.5)*step;
        var pos=offset+ray*depth;
        if !full {pos=select(vec3f(p.x,section,p.y),vec3f(p,section),view==1u);}
        let distance=length(pos);
        let freq=clamp(distance*95.,0.,95.);
        let band=u32(freq);
        let next=min(95u,band+1u);
        let signal=mix(f.bands[band/4u][band%4u],f.bands[next/4u][next%4u],fract(freq))*f.motion.y;
        let value=pressure(pos,phase+signal*0.38,k,drive);
        let magnitude=abs(value);
        let body=1.-smoothstep(select(0.74,0.65,full),1.,distance);
        let threshold=select(0.38,1.1,full)-width*0.65;
        let density=smoothstep(threshold-softness,threshold+0.49,magnitude);
        let tint=colorAt(0.5+sign(value)*clamp(0.43-magnitude*0.155,0.11,0.45));
        let hot=pow(max(0.,magnitude-0.64),3.)*f.color.w;
        let radiance=tint.rgb*tint.rgb*(0.36+0.5*magnitude+signal*0.52)+vec3f(hot*0.7);
        let glow=f.light.z*0.065*magnitude;
        let fog=select(1.15,step*3.55,full)*(density+glow)*body*tint.a;
        let weight=fog*(1.-coverage*0.8);
        rgb+=radiance*weight;
        coverage=clamp(coverage+weight*0.78,0.,1.);
    }
    return tone(rgb+rim.rgb*guide*rim.a,coverage*1.8+guide*rim.a);
}
