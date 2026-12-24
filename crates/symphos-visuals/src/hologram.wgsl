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
    if mode==5u {
        let orbit=length(vec2f(r-0.54,p.z*1.6));
        return sin(k*orbit-1.8*phase)*cos(azimuth+2.*p.z)*axisFade
             +0.62*sin(radial+3.*cos(2.*a)*r+phase);
    }
    if mode==6u {
        // Three cyclic standing waves form interpenetrating cubic cells.
        let v=p*k*0.54;
        let flux=sin(v.x+phase)*cos(v.y)+sin(v.y+phase*0.7)*cos(v.z)
                +sin(v.z-phase*0.45)*cos(v.x);
        return 0.68*flux+0.32*cos(radial-0.9*phase+mid*2.);
    }
    if mode==7u {
        // A pair of rotating helical pressure sources. Bass moves their radius,
        // while treble expands the secondary ripples traveling down each axis.
        let helix=rotate(vec2f(0.34+0.06*bass,0.),p.z*k*0.25-phase);
        let d0=length(q-helix);
        let d1=length(q+helix);
        return 0.78*(cos(k*d0+phase)+cos(k*d1-phase))
             +0.32*sin(layer+3.*high)*cos(k*r*0.5);
    }
    if mode==9u {
        // Nested logarithmic spirals. Axial torsion rolls the ribs over
        // one another as the pressure front propagates across the shell.
        let coil=4.*a+6.3*log(0.18+r)-phase*1.35+2.1*p.z;
        let whorl=axisFade*sin(coil);
        let shell=cos(radial*0.72+whorl*(2.2+0.45*mid)-phase);
        let rib=cos(2.*coil+layer*0.34)*axisFade;
        return 0.97*shell+0.52*whorl*cos(layer*0.58)+0.28*rib
               +0.24*cos(layer+4.*r+high);
    }
    if mode==10u {
        let axis=vec3f(rotate(vec2f(0.31+0.042*bass,0.),phase*0.46),0.18*sin(phase*0.73));
        let sum=length(p-axis)+length(p+axis);
        let difference=length(p-axis)-length(p+axis);
        let shell=cos(sum*k*0.38-phase*1.6+0.67*cos(layer*0.4));
        return shell*(0.91+0.46*cos(difference*k+phase))+0.56*cos(difference*k*0.52+phase*0.3+mid);
    }
    // Five standing waves at golden-angle spacing never repeat as a square
    // lattice. Alternating depth phases make the sections rotate independently.
    var field=0.;
    for(var n=0u;n<5u;n++) {
        let theta=f32(n)*2.39996323;
        let direction=vec2f(cos(theta),sin(theta));
        field+=cos(dot(q,direction)*k*0.66 + p.z*k*0.35*cos(theta+phase)
                   +phase*sin(theta)+high*0.35);
    }
    return field*0.39+0.25*sin(radial-phase);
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
    // Use a consistent world-space step on shorter edge rays. A fixed sample
    // count would waste close to half the volume work near the silhouette.
    let count=select(1u,max(6u,u32(ceil(f.clock.w*0.65*chord))),full);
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
        if distance>=1. { continue; }
        let freq=clamp(distance*95.,0.,95.);
        let band=u32(freq);
        let next=min(95u,band+1u);
        var signal=mix(f.bands[band/4u][band%4u],f.bands[next/4u][next%4u],fract(freq))*f.motion.y;
        // A frequency lies along a latitude. Sound travels outward in
        // object space so the slices intersect the same moving structure.
        var echo=0.;
        if f.axis_x.w>0. {
            let latitude=clamp(0.5+0.5*pos.y/max(distance,0.15),0.,1.);
            echo=historyAt(latitude*95.,distance,f.palette.z)*f.motion.y*f.axis_x.w;
            signal=signal*(1.-0.48*f.axis_x.w)+echo;
        }
        let value=pressure(pos,phase+signal*0.38+echo*0.22,k+echo*0.65,drive);
        let magnitude=abs(value);
        let shell=f.clock.z>=9.;
        // Thin the far side of the shell so the winding crest stays legible.
        let transmission=select(1.,mix(0.12,1.,smoothstep(-0.08,0.72,depth)),full && shell);
        let body=(1.-smoothstep(select(0.74,0.65,full),1.,distance))*transmission;
        let threshold=select(0.38,1.1,full)-width*0.65;
        let ridge=f.axis_y.w*exp(-abs(magnitude-threshold-0.27)*17.);
        let density=smoothstep(threshold-softness,threshold+0.49,magnitude)+ridge*0.35;
        let glow=f.light.z*0.045*magnitude;
        // Negligible pressure contributes no visible light. Avoid sampling
        // custom gradient stops and evaluating emission for empty regions.
        if (density+glow)*body<0.001 { continue; }
        let hue=select(clamp(0.43-magnitude*0.155,0.11,0.45),clamp(0.395-(magnitude-1.)*0.32,0.085,0.45),shell);
        let tint=colorAt(0.5+sign(value)*hue);
        let hot=pow(max(0.,magnitude-0.64),3.)*f.color.w;
        // Emission and absorption share the same pressure density. Near-side
        // crests naturally occlude the far side, giving the field actual depth.
        let diffuse=0.42+0.55*magnitude+signal*0.70;
        let radiance=tint.rgb*tint.rgb*diffuse+vec3f(hot*0.9)
            +tint.rgb*(ridge*(1.8+echo)+echo*0.36);
        let fog=select(1.8,step*select(4.2,7.4,shell),full)*(density+glow)*body*tint.a;
        let weight=(1.-exp(-fog))*(1.-coverage);
        rgb+=radiance*weight;
        coverage+=weight;
        if coverage>0.995 { break; }
    }
    return tone(rgb*1.45+rim.rgb*guide*rim.a,coverage*1.35+guide*rim.a);
}
