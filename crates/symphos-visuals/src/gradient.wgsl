// Nonuniform palette stops. Positions are packed in vec4 rows for the uniform ABI.
fn positioned_gradient(colors: array<vec4f,8>, positions: array<vec4f,2>, n: u32, cyclic: bool, value: f32, blend: f32) -> vec4f {
    let t = select(clamp(value,0.0,1.0),fract(value),cyclic);
    let first = positions[0][0];
    let last = positions[(n-1u)/4u][(n-1u)%4u];
    for (var i=0u; i+1u<n; i+=1u) {
        let a = positions[i/4u][i%4u];
        let b = positions[(i+1u)/4u][(i+1u)%4u];
        if t>=a && t<b {
            let fraction = (t-a)/(b-a);
            let weight = mix(select(0.0,1.0,fraction>=0.5),fraction,blend);
            return mix(colors[i],colors[i+1u],weight);
        }
    }
    let span = 1.0+first-last;
    if cyclic && span>0.0 {
        let fraction = (select(t,t+1.0,t<first)-last)/span;
        let weight = mix(select(0.0,1.0,fraction>=0.5),fraction,blend);
        return mix(colors[n-1u],colors[0],weight);
    }
    return select(colors[n-1u],colors[0],t<first);
}
