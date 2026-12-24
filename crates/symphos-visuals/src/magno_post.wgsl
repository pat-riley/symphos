// Refract the projected flock around each core before accumulating a broad
// atmospheric halo. Rays sample the plume itself, so dark regions cast shadows.
@fragment fn magno_composite(i:Vertex)->@location(0) vec4f {
    var warped=i.uv;
    var dispersion=vec2f(0);
    var radiance=vec3f(0);
    var cover=0.0;
    for(var j=0u;j<u32(f.orbs.x);j++) {
        let center=optical_center(j);
        let origin=optical_projection(center)*vec2f(0.5,-0.5)+0.5;
        let extent=optical_radius(j)*f.view.y*min(f.view.x,1.0)*0.5*f.camera.y/(f.camera.x+center.z);
        let radii=vec2f(extent/f.view.x,extent);
        let q=(i.uv-origin)/radii;
        let r=length(q);
        if r>4.0 {continue;}
        let tint=shared_particle_color(f.orb_colors[j].x+f.look.w);
        let opacity=tint.a;
        cover=max(cover,opacity*(1.0-smoothstep(0.97,1.01,r)));
        let rim=r-1.0;
        let delta=q*radii*f.orb_optics.y*opacity*0.48*exp(-abs(rim)*2.5);
        warped+=delta;
        dispersion+=delta*0.075;
        let spin=f.orb_motion[j];
        let light=f.axis_x.xyz*spin.x+f.axis_y.xyz*spin.y+f.axis_z.xyz*spin.z;
        let n=q/max(r,0.001);
        let crescent=pow(clamp(0.5+0.5*dot(n,vec2f(light.x,-light.y)),0.0,1.0),2.0);
        let pulse=f.orb_colors[j].w;
        let edge=exp(-abs(rim)*35.0)+0.2*exp(-abs(rim)*6.0);
        let corona=edge*(0.013+crescent)*(0.25+spin.w*0.9+pulse*4.0*f.orb_corona.z);
        // Occlude the actual projected emission point, so a foreground
        // pole does not cut a wedge through its neighbor's entire halo.
        let visible=optical_visibility(center+vec3f(q.x,-q.y,0)*optical_radius(j),j);
        let angle=atan2(n.y,n.x+0.000001);
        let spokes=angle+0.034*sin(11.0*angle+f.clock.y*0.45);
        let rays=0.55+0.18*sin(91.0*spokes+f.clock.y)+0.12*sin(173.0*angle)+0.15*cos(37.0*spokes);
        let fade=smoothstep(0.66,1.04,r)*(1.0-smoothstep(2.2,4.0,r));
        let flare=pulse*pulse*exp(-max(0.0,rim)*2.5)*rays*(0.035+crescent*1.8)*fade;
        radiance+=tint.rgb*tint.a*visible*(corona*f.orb_corona.x+flare*f.orb_corona.z);
    }
    let detail=vec3f(textureSampleLevel(image,filtering,warped+dispersion,0.0).r,
                     textureSampleLevel(image,filtering,warped,0.0).g,
                     textureSampleLevel(image,filtering,warped-dispersion,0.0).b);
    let uv=mix(i.uv,warped,0.38);
    let fog=textureSampleLevel(glow,filtering,uv,0.0).rgb;
    var shaft=vec3f(0);
    let away=uv-(0.5+f.view.zw*vec2f(0.5,-0.5));
    let jitter=fract(52.982*fract(dot(i.position.xy,vec2f(0.06711,0.00584))));
    for(var k=0;k<12;k++) {
        let u=(f32(k)+jitter)/12.0;
        let sample_uv=uv-away*(0.42*u*u);
        shaft+=textureSampleLevel(glow,filtering,sample_uv,0.0).rgb*(1.0-u);
    }
    let veil=fog*0.42+shaft*(0.085+0.21*f.orb_flare.z);
    let hdr=(detail+f.light.y*veil+radiance)*f.light.z;
    var color=1.0-exp(-hdr);
    if f.output.z<0.5 {color=pow(color,vec3f(0.49));}
    return vec4f(color,max(cover,max(color.r,max(color.g,color.b))));
}
