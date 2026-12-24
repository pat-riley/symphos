fn gateLevel(row:u32, k:u32, axial:bool, detail:f32)->f32 {
    let past=level(row,k);
    if axial { return mix(f.bands[row].x,past,detail); }
    return mix(past,f.bands[k/4u][k%4u],0.58);
}

// The spaces between gates shrink in perspective. Successive gates carry
// measured spectra, so an individual drum hit moves past the viewer.
fn fly(screen:vec2f)->vec4f {
    let ray=orient(vec3f((screen-f.view.zw)/f.view.y,1.14));
    let slope=ray.xy/max(abs(ray.z),0.0001);
    let t=f.clock.x;
    let speed=f.palette.z;
    let axial=f.motion.w>0.5;

    let spacing=3.45/f.shape.x;
    let radius=f.shape.y;
    let bend=select(vec2f(sin(t*0.81),cos(t*0.57)),vec2f(0),f.motion.z>0.5);
    let steer=bend*0.16;
    let path=slope-steer;
    let drift=select(1.,-1.,ray.z<0.);
    let nearest=select(1.-speed,speed,ray.z<0.);
    let distance=length(path);
    let angle=atan2(path.x,path.y+0.000001);
    let mode=u32(f.clock.z);
    let reflection=mode==1u && path.y<0.;
    let floorDepth=radius/max(0.002,-path.y);
    let ripple=sin(floorDepth*46.+sin(path.x*27.)*2.+t*13.)*sin(floorDepth*70.-t*9.);
    let ceiling=mode==1u;
    let sides=mode==2u;
    let lane=select(distance,abs(path.x),sides);
    let wallDepth=radius/max(select(lane,abs(path.y),ceiling),0.001);
    let depthFade=exp(-wallDepth*0.18);
    // Longitudinal rails bend with the direction of flight.
    let railAngle=select(angle*12.+f.shape.w*min(12.,wallDepth)*drift,path.x*wallDepth*8.,ceiling);
    let rails=pow(max(0.,cos(railAngle)),mix(64.,12.,f.axis_x.w));
    let railColor=colorAt(0.55+0.25*cos(angle*2.));
    let dash=pow(0.5+0.5*cos(wallDepth*3.*drift+t*4.*spacing*3.),8.);
    // Keep the guide lights independent of live treble as the wave passes.
    let treble=select(f.audio.z,0.,axial);
    let base=(0.065+rails*(0.32+0.59*f.axis_x.w+dash*(1.+treble*f.motion.y)))*depthFade*f.color.z*select(1.,0.55,reflection);
    var rgb=base*railColor.rgb*railColor.rgb*railColor.a;
    var coverage=base*railColor.a;
    for(var j=0u;j<24u;j++) {
        // Visit the closest wave first. Row 0 is pinned to the source and
        // row 1 starts there at launch. A nonlinear depth curve separates
        // the distant crests so the first part of each wave stays legible.
        let source=j==23u;
        let age=select((22.-f32(j)+speed)/23.,0.,source);
        let z=select(spacing*(f32(j)+nearest),spacing*10.*(1.-age)/(1.+1.25*age),axial);
        if z<0.005 {continue;}
        let spiral=f.shape.w*drift*z*0.17;
        let pos=path*z/radius;
        var radiusAt=length(pos);
        var u=abs(fract((angle+spiral)/TAU+0.5)*2.-1.);
        if ceiling {
            radiusAt=abs(pos.y)+select(0.,ripple*0.018,reflection);
            u=0.5+0.5*pos.x/1.85+0.024*sin(spiral);
        }
        if sides {
            radiusAt=abs(pos.x);
            u=0.5+0.5*pos.y/1.35+0.024*sin(spiral);
        }
        if mode==3u {
            let phase=angle+spiral*4.+t*0.52;
            radiusAt+=0.18*cos(phase*2.);
            u=abs(fract(phase/PI+0.5)*2.-1.);
        }
        let silk=f.axis_x.w;
        let fluting=f.axis_y.w;
        let row=select(23u-j,j,ray.z<0. && !axial);
        let wave=f.bands[row].xy;
        let detail=select(f.audio.w,1.,source);
        if fluting>0. {
            let coordinate=select(angle*6.,u*TAU*3.,ceiling||sides);
            let timbre=select(f.audio.y,wave.x,axial)*f.motion.y;
            let fold=coordinate+spiral*3.+sin(t*0.87+z*0.72)*0.65;
            radiusAt*=1.+fluting*((0.15+0.048*timbre)*cos(fold)+0.052*sin(2.*fold+t));
        }
        // Folding can bring a more distant gate back into view.
        if radiusAt>1.19 {
            if fluting==0. || length(pos)>2.4 && !ceiling && !sides {break;}
            continue;
        }
        if radiusAt<0.22 || u<0. || u>=1. {continue;}
        let x=u*96.;
        let k=min(95u,u32(x));
        var strength=gateLevel(row,k,axial,detail);
        if silk>0. {
            // Quadratic B-spline across the three nearest bands. Preserve
            // narrow peaks while joining adjacent bars without corners.
            let prev=gateLevel(row,max(1u,k)-1u,axial,detail);
            let next=gateLevel(row,min(95u,k+1u),axial,detail);
            let w=fract(x);
            let curve=strength+0.5*((prev-strength)*(1.-w)*(1.-w)+(next-strength)*w*w);
            strength=mix(strength,curve,silk);
        }
        let amp=clamp(strength*f.motion.y,0.,1.45);
        let height=select(0.055+min(0.68,amp*0.50),0.016+amp*0.26,axial && !source);
        let v=1.-radiusAt;
        let soft=0.003+0.016*f.light.y+0.002*z+select(0.,0.09,reflection);
        let width=min(0.49,0.14+f.shape.z*2.45);
        let edge=abs(fract(x)-0.5);
        let bars=1.-smoothstep(width-0.08,width+0.03,edge);
        let mask=mix(select(bars,mix(1.,bars,detail),axial),1.,silk);
        let bar=smoothstep(-soft,soft,v)*(1.-smoothstep(height-soft,height+soft,v))*mask;
        let tip=exp(-abs(v-height)*100.)*mask*f.color.w;
        let rim=exp(-abs(v)*90.);
        let halo=(exp(-abs(v-height)*23.)*amp+exp(-abs(v)*18.)*0.32)*f.light.z;
        var depth=exp(-z*0.17)*smoothstep(0.,0.25,z)*(1.-smoothstep(19.,24.,f32(j)+nearest));
        var tintAt=0.06+u*0.78+0.09*sin(z*0.8+t*1.5)+amp*0.08;
        if axial {
            // Carry the timbre and strength of this sound all the way to
            // the camera. Silent intervals only leave the guide lights.
            let launch=smoothstep(0.,0.04,age);
            depth=select(launch*smoothstep(0.,0.5,z)*min(1.,amp*1.6),1.35,source);
            tintAt=mix(0.04+wave.y*0.92,0.06+u*0.86,detail)+amp*0.06;
        }
        let tint=colorAt(tintAt);
        let crest=clamp(v/max(0.001,height),0.,1.);
        let sheen=pow(0.5+0.5*cos(crest*19.-u*14.+spiral*3.),6.);
        let fabric=mix(1.,0.09+0.45*crest*crest+0.28*sheen,silk);
        let emission=bar*(0.44+amp*0.88)*fabric+rim*(0.6-0.29*silk)+halo*0.29;
        let contribution=depth*tint.a*select(1.,0.45+0.17*ripple,reflection);
        rgb+=contribution*(tint.rgb*tint.rgb*emission+tip*(tint.rgb+vec3f(0.3)));
        coverage+=contribution*(bar+rim+halo+tip);
    }
    return tone(rgb,coverage*2.4);
}
