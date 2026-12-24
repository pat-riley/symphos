@fragment fn fragment(v:V)->@location(0) vec4f {
    let p=(v.uv*2.0-1.0)*vec2f(f.view.x,-1.);
    if f.clock.y<3.5 { return fly(p); }
    return hologram(p);
}
