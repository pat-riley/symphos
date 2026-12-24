// A three-dimensional, persistent charged flock. One grid reduction per step,
// independent of how many particles converge on the same magnetic pole.
struct Particle { position: vec4f, velocity: vec4f }
struct Cell {
    count: atomic<i32>, px: atomic<i32>, py: atomic<i32>, pz: atomic<i32>,
    vx: atomic<i32>, vy: atomic<i32>, vz: atomic<i32>, pad: i32
}
@group(0) @binding(0) var<uniform> f: Frame;
@group(0) @binding(1) var<storage, read> particles: array<Particle>;
@group(0) @binding(2) var<storage, read_write> next: array<Particle>;
@group(0) @binding(3) var<storage, read_write> grid: array<Cell>;
@group(0) @binding(4) var<storage, read_write> path_history: array<vec4f>;

fn cell(p:vec3f) -> vec3i {
    // Advect the sampling grid so the flock never locks to its boundaries.
    let offset = 0.45*sin(vec3f(17,23,31)*f.clock.y);
    return clamp(vec3i(floor(p*10.0+offset+24.0)), vec3i(0), vec3i(47));
}
fn address(c:vec3i)->u32 {return u32(c.x + 48*c.y + 2304*c.z);}
@compute @workgroup_size(128)
fn clear_grid(@builtin(global_invocation_id) gid:vec3u) {
    let i=gid.x;
    atomicStore(&grid[i].count,0);
    atomicStore(&grid[i].px,0); atomicStore(&grid[i].py,0); atomicStore(&grid[i].pz,0);
    atomicStore(&grid[i].vx,0); atomicStore(&grid[i].vy,0); atomicStore(&grid[i].vz,0);
}
@compute @workgroup_size(128)
fn bin_particles(@builtin(global_invocation_id) gid:vec3u) {
    if gid.x>=u32(f.clock.z) || f.clock.w>0.5 || f.flock.x==0.0 {return;}
    let p=particles[gid.x];
    let k=address(cell(p.position.xyz));
    // Even two million particles in one cell fit in signed 32-bit sums.
    let pos=vec3i(round(256.0*clamp(p.position.xyz,vec3f(-3.9),vec3f(3.9))));
    let vel=vec3i(round(128.0*clamp(p.velocity.xyz,vec3f(-7.9),vec3f(7.9))));
    atomicAdd(&grid[k].count,1);
    atomicAdd(&grid[k].px,pos.x); atomicAdd(&grid[k].py,pos.y); atomicAdd(&grid[k].pz,pos.z);
    atomicAdd(&grid[k].vx,vel.x); atomicAdd(&grid[k].vy,vel.y); atomicAdd(&grid[k].vz,vel.z);
}

// A divergence-free field at two spatial scales folds sheets into finer eddies.
fn curl(p:vec3f,t:f32)->vec3f {
    return sin(p.yzx+vec3f(t,-t,0.7*t)) + cos(p.zxy-vec3f(0.8*t,t,-t));
}
@compute @workgroup_size(128)
fn simulate(@builtin(global_invocation_id) gid:vec3u) {
    let i=gid.x;
    if i>=u32(f.clock.z) {return;}
    let dt=min(f.clock.x,0.042);
    let t=f.clock.y;
    let seed=optical_hash(i*7u+1u);
    let charge=optical_hash(i*7u+2u);
    let count=u32(f.orbs.x);
    var p=particles[i].position.xyz;
    var v=particles[i].velocity.xyz;
    var heat=particles[i].velocity.w;
    if f.clock.w>0.5 {
        let j=i%count;
        let a=seed*6.2831853;
        let h=2.0*optical_hash(i*7u+3u)-1.0;
        let r=sqrt(max(1.0-h*h,0.0));
        let n=vec3f(cos(a)*r,h,sin(a)*r);
        let shell=f.orb_poses[j].w+0.08+0.46*charge*charge+0.1*sin(3.0*a+h*4.0);
        p=f.orb_poses[j].xyz+n*shell;
        p+=0.082*curl(p*4.0,t);
        v=cross(f.orb_motion[j].xyz,n)*0.85;
        heat=0.18;
    }
    var force=-p*(1.55+6.0*smoothstep(1.0,2.15,length(p)));
    if f.clock.w<0.5 && f.flock.x>0.0 {
        let k=address(cell(p));
        let n=f32(atomicLoad(&grid[k].count));
        if n>1.0 {
            let center=vec3f(vec3i(atomicLoad(&grid[k].px),atomicLoad(&grid[k].py),atomicLoad(&grid[k].pz)))/(256.0*n);
            let mean=vec3f(vec3i(atomicLoad(&grid[k].vx),atomicLoad(&grid[k].vy),atomicLoad(&grid[k].vz)))/(128.0*n);
            let delta=center-p;
            let crowd=smoothstep(30.0,165.0,n*262144.0/f.clock.z);
            force+=f.flock.x*((mean-v)*5.0+delta*(10.0-36.0*crowd));
        }
    }
    let drift=curl(p*3.8,t*1.1)+0.41*curl(p*10.3,t*1.8)+0.17*curl(p*22.0,t*2.8);
    force+=drift*f.forces.w*(1.05+f.audio.y);
    var illumination=0.0;
    var nearest=10.0;
    var tint=0.0;
    for(var j=0u;j<count;j++) {
        let core=f.orb_poses[j];
        let spin=f.orb_motion[j];
        let delta=p-core.xyz;
        let d=max(length(delta),0.0001);
        let n=delta/d;
        let gap=d-core.w;
        let w=1.0/(1.0+gap*gap*6.5);
        let tangent=cross(spin.xyz,n);
        let pulse=f.orb_colors[j].w;
        let pole=dot(spin.xyz,n);
        let push=(1.0-smoothstep(0.0,0.19,gap))*(8.5+charge*3.0);
        // Impulse falls off at the surface. Remote dust can keep
        // orbiting while one pole flares, even on a broadband attack.
        let kick=pulse*(3.0+18.0*charge*charge)*exp(-3.2*max(gap,0.0))*f.forces.z;
        force+=w*(n*(push+kick-f.forces.x*(2.55+gap*1.45))
                 +tangent*f.forces.y*(4.2+2.7*spin.w)
                 -spin.xyz*pole*1.75);
        if gap<0.0 {
            p-=n*gap;
            v-=1.34*min(0.0,dot(v,n))*n;
        }
        if gap<nearest {
            nearest=gap;
            tint=f.orb_colors[j].x;
        }
        illumination=max(illumination,w*(0.21+spin.w+0.92*pulse*f.orb_corona.z)*(1.0-0.72*abs(pole)));
    }
    // A small population of fast tracers escapes the plume and falls back.
    let scout=select(0.0,1.0,i%u32(f.path_clock.w)==0u);
    v=(v+force*dt*(0.83+0.34*seed+scout*0.38))*exp(-dt*(1.95-0.44*scout));
    v*=min(1.0,6.5/max(length(v),0.0001));
    p+=v*dt;
    heat=mix(heat,illumination,1.0-exp(-dt*10.0));
    let local=clamp(tint+0.18*(seed-0.5)+0.11*heat-0.39*nearest,0.0,1.0);
    let pigment=select(mix(particles[i].position.w,local,1.0-exp(-dt*8.0)),local,f.clock.w>0.5);
    next[i]=Particle(vec4f(p,pigment),vec4f(v,heat));
    if f.path_clock.z>0.5 && scout>0.5 {
        let tracer=i/u32(f.path_clock.w);
        if tracer<512u {path_history[u32(f.path_clock.x)*512u+tracer]=vec4f(p,t);}
    }
}

struct Vertex { @builtin(position) clip:vec4f, @location(0) uv:vec2f, @location(1) light:vec3f }
fn camera(p:vec3f)->vec3f {return f.axis_x.xyz*p.x+f.axis_y.xyz*p.y+f.axis_z.xyz*p.z;}
@vertex fn vertex(@builtin(vertex_index) vi:u32,@builtin(instance_index) i:u32)->Vertex {
    let particle=particles[i];
    let p=camera(particle.position.xyz);
    let v=camera(particle.velocity.xyz);
    let seed=optical_hash(i);
    let energy=particle.velocity.w;
    let paint=shared_particle_color(particle.position.w+f.look.w);
    let center=optical_projection(p);
    let tangent=v.xy-p.xy*v.z/max(0.3,f.camera.x+p.z);
    let speed=length(tangent);
    let dir=select(vec2f(1,0),tangent/max(0.001,speed),speed>0.001);
    let corners=array<vec2f,6>(vec2f(-1,-1),vec2f(1,-1),vec2f(-1,1),vec2f(-1,1),vec2f(1,-1),vec2f(1,1));
    let uv=corners[vi];
    let short=min(f.output.x,f.output.y);
    let width=max(0.85,f.look.x*(0.74+0.58*seed)*short/720.0);
    let stretch=1.0+min(speed*speed*0.75,6.0)*f.look.y;
    let offset=(dir*stretch*uv.x+vec2f(-dir.y,dir.x)*uv.y)*width;
    let footprint=short*short/(f.clock.z*width*width*stretch);
    let sparkle=0.6+seed*seed+pow(seed,35.0)*(1.0+f.audio.z*4.0);
    let power=(0.023+energy*energy*0.53)*(0.5+0.5*smoothstep(-1.1,0.85,-p.z));
    var out:Vertex;
    out.clip=vec4f(center+2.0*offset/f.output.xy,0.5,1.0);
    let visibility=optical_visibility(p,99u);
    out.light=paint.rgb*(paint.a*visibility*footprint*power*sparkle*f.look.z);
    out.uv=uv;
    return out;
}
@fragment fn fragment(in:Vertex)->@location(0) vec4f {
    let a=max(0.0,1.0-dot(in.uv,in.uv));
    return vec4f(in.light*a*a,0.0);
}
