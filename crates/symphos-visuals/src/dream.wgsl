// Original fields: resonant arches, folded crystal growth, tidal membranes.
struct Frame {clock:vec4f,shape:vec4f,motion:vec4f,audio:vec4f,view:vec4f,axis_x:vec4f,axis_y:vec4f,axis_z:vec4f,light:vec4f,color:vec4f,gradient:array<vec4f,8>,palette:vec4f,bands:array<vec4f,24>,history:array<array<vec4u,6>,24>,gradient_positions:array<vec4f,2>}
@group(0) @binding(0) var<uniform> f:Frame;
const PI:f32=3.14159265;
const TAU:f32=6.2831853;
fn rot(p:vec2f,a:f32)->vec2f {let c=cos(a);let s=sin(a);return vec2f(c*p.x-s*p.y,s*p.x+c*p.y);}
fn box(p:vec3f,b:vec3f)->f32 {let q=abs(p)-b;return length(max(q,vec3f(0)))+min(max(q.x,max(q.y,q.z)),0.0);}
fn torus(p:vec3f,r:f32,w:f32)->f32 {return length(vec2f(length(p.xz)-r,p.y))-w;}
fn band(t:f32)->f32 {
 let x=clamp(t,0.0,1.0)*95.0;
 let i=min(u32(x),94u);let j=i+1u;
 return mix(f.bands[i/4u][i%4u],f.bands[j/4u][j%4u],smoothstep(0.0,1.0,x-f32(i)));
}
fn palette(t:f32)->vec4f {
 let n=u32(clamp(f.palette.x,2.0,8.0));let u=clamp(t*f.color.y+f.color.x,0.0,1.0);
 let x=select(u*f32(n-1u),fract(u)*f32(n),f.palette.y>0.5);let i=min(u32(x),n-1u);
 var c=mix(f.gradient[i],f.gradient[select(min(i+1u,n-1u),(i+1u)%n,f.palette.y>0.5)],fract(x));
 if f.palette.w>0.5 { c=positioned_gradient(f.gradient,f.gradient_positions,n,f.palette.y>0.5,u,1.0); }
 return vec4f(pow(max(c.rgb,vec3f(0)),vec3f(2.2)),c.a);
}
fn cathedral(p:vec3f)->vec2f {
 let count=clamp(f.shape.x,3.0,9.0);let spacing=3.7/count;
 let frequency=band(clamp((p.z+1.8)/3.6,0.0,1.0));
 var q=p;q.x+=sin(p.z*1.7+f.clock.x*f.motion.x)*f.shape.w*0.12;
 let z=(fract(q.z/spacing+0.5)-0.5)*spacing;
 let arch_radius=1.08+frequency*f.motion.y*0.22;
 let width=f.shape.z*(1.0+f.audio.x*f.motion.y*0.35);
 var arch_distance=length(vec2f(q.x,q.y+0.35))-arch_radius;
 if f.clock.z>0.5 {arch_distance=max(length(vec2f(q.x-0.38,q.y+0.35)),length(vec2f(q.x+0.38,q.y+0.35)))-(arch_radius+0.38);}
 let arch=length(vec2f(arch_distance,z))-width;
 let top=max(arch,-q.y-0.35);
 let columns=box(vec3f(abs(q.x)-arch_radius,q.y+0.9,z),vec3f(width,0.55,width));
 var d=min(top,columns);
 // A choir of floating rose windows, each frequency band lights its own rib.
 if f.clock.z>0.5 && f.clock.z<1.5 {
   let center=vec2f(p.x,p.y-0.08);let angle=atan2(center.y,center.x);
   let radius=0.46+0.09*cos(angle*8.0+f.clock.x*f.motion.x*0.1);
   let rose=length(vec2f(length(center)-radius,z))-width*0.5;
   d=min(d,rose);
 }
 if f.clock.z>1.5 {
   let a=atan2(p.z,p.x);let teeth=abs(cos(a*count));
   let crown=torus(vec3f(p.x,p.y-0.78-f.audio.y*0.14,p.z),0.85+teeth*0.14,width*0.7);
   d=min(d,crown);
 }
 return vec2f(max(d,abs(p.z)-1.85),0.1+0.75*clamp((p.z+1.85)/3.7,0.0,1.0)+0.15*frequency);
}
fn asterion(p:vec3f)->vec2f {
 var q=p;var scale=1.0;var d=length(p)-0.22;var material=0.5;
 let turns=u32(clamp(f.shape.x,3.0,6.0));
 for(var i=0u;i<6u;i++) {
   if i>=turns {break;}
   let level=band(f32(i)/6.0);
   q=abs(q)-vec3f(0.49,0.31,0.41)*(1.0+level*f.motion.y*0.25);
   let xy=rot(q.xy,0.62+f.shape.w*0.18+sin(f.clock.x*f.motion.x*0.22)*0.06);q=vec3f(xy,q.z);
   let xz=rot(q.xz,0.48+f32(i)*0.11);q=vec3f(xz.x,q.y,xz.y);
   q*=1.62;scale*=1.62;
   q.x+=sin(q.y*2.2+f.clock.x*f.motion.x*0.18)*0.08;
   var branch=length(vec3f(q.x,max(abs(q.y)-0.64,0.0),q.z))-f.shape.z*2.4;
   if f.clock.z>0.5 && f.clock.z<1.5 {branch=(abs(q.x)+abs(q.y)+abs(q.z)-0.95)*0.57735;}
   if f.clock.z>1.5 {branch=torus(q,0.57,f.shape.z*1.8);}
   let candidate=branch/scale;
   if candidate<d {d=candidate;material=fract(f32(i)*0.23+length(p)*0.32+level*0.25);}
 }
 return vec2f(max(d,length(p)-2.15),material);
}
fn undertow(p:vec3f)->vec2f {
 // The host integrates Internal flow into phase. Long swells cross the
 // whole membrane, including the reef's outer shell and both vortex rings.
 let phase = f.clock.x;
 let swell = sin(1.7*p.x + 0.85*p.z - 1.9*phase);
 let cross_sea = sin(1.6*p.z - 0.55*p.x + 1.27*phase);
 let lift = (0.32 + 0.10*f.audio.x*f.motion.y)*swell + 0.16*cross_sea;
 var q = vec3f(p.x + 0.14*cos(1.45*p.y - 1.2*phase), p.y - lift, p.z);
 let xz = rot(q.xz, q.y*f.shape.w*0.45 + 0.28*sin(0.93*phase + q.y));
 q = vec3f(xz.x, q.y, xz.y);
 let a=atan2(q.z,q.x);let spectrum=band(fract(a/TAU+0.5));
 let ripple=sin(a*clamp(f.shape.x,3.0,9.0)+phase+q.y*2.0)*0.11;
 let radius=0.95+ripple+spectrum*f.motion.y*0.3;
 let wave=sin(a*3.0-phase*1.22)*0.26;
 var d=torus(vec3f(q.x,q.y+wave,q.z),radius,f.shape.z*1.2);
 let g=q*(2.7+f.shape.x*0.15);
 let gyroid=(sin(g.x)*cos(g.y)+sin(g.y)*cos(g.z)+sin(g.z)*cos(g.x))/4.5;
 if f.clock.z>0.5 && f.clock.z<1.5 {
   d=max(abs(gyroid)-f.shape.z*0.6,length(q)-1.52-f.audio.x*f.motion.y*0.1);
 } else if f.clock.z>1.5 {
   let second=torus(vec3f(q.x,q.z+0.15,q.y),0.92,f.shape.z);
   d=min(d,second);
 } else {
   // A perforated inner membrane flows through the tidal aperture.
   let membrane=max(abs(gyroid)-f.shape.z*0.35,length(q)-0.96);
   d=min(d,membrane);
 }
 return vec2f(d,0.5+wave*0.8+spectrum*0.35+q.y*0.18);
}
fn scene(p:vec3f)->vec2f {
 let breath=1.0+f.audio.x*f.motion.y*0.25;var q=p/(f.shape.y*breath);
 if f.clock.y<0.5 {q.y-=0.25;}
 var result:vec2f;
 if f.clock.y<0.5 {result=cathedral(q);} else if f.clock.y<1.5 {result=asterion(q);} else {result=undertow(q);}
 return vec2f(result.x*f.shape.y*breath,result.y);
}
fn normal(p:vec3f)->vec3f {
 let e=vec2f(0.0015,-0.0015);
 return normalize(e.xyy*scene(p+e.xyy).x+e.yyx*scene(p+e.yyx).x+e.yxy*scene(p+e.yxy).x+e.xxx*scene(p+e.xxx).x);
}
struct V {@builtin(position) p:vec4f,@location(0) uv:vec2f}
@vertex fn vertex(@builtin(vertex_index) i:u32)->V {let p=array<vec2f,3>(vec2f(-1,-1),vec2f(3,-1),vec2f(-1,3))[i];var o:V;o.p=vec4f(p,0,1);o.uv=p*vec2f(0.5,-0.5)+0.5;return o;}
@fragment fn fragment(v:V)->@location(0) vec4f {
 let uv=(v.uv*2.0-1.0)*vec2f(f.view.x,-1.0)-f.view.zw;
 let right=vec3f(f.axis_x.x,f.axis_y.x,f.axis_z.x);
 let up=-vec3f(f.axis_x.y,f.axis_y.y,f.axis_z.y);
 let forward=vec3f(f.axis_x.z,f.axis_y.z,f.axis_z.z);
 let offset=(right*uv.x+up*uv.y)/f.view.y;
 let ro=forward*6.4+select(vec3f(0),offset*2.13,f.motion.z>0.5);
 let rd=select(normalize(offset-forward*3.0),-forward,f.motion.z>0.5);
 // Analytic bounding sphere skips empty pixels and caps ray work.
 let bound=2.6*f.shape.y*(1.0+f.audio.x*f.motion.y*0.25);
 let b=dot(ro,rd);let c=dot(ro,ro)-bound*bound;let disc=b*b-c;
 if disc<0.0 {return vec4f(0);}
 var t=max(0.0,-b-sqrt(disc));let end=min(12.0,-b+sqrt(disc));
 var radiance=vec3f(0);var halo=0.0;var hit=false;var data=vec2f(0);
 for(var i=0u;i<112u;i++) {
   if i>=u32(f.clock.w) || t>end {break;}
   let p=ro+rd*t;data=scene(p);
   let step=clamp(abs(data.x)*0.62,0.003,0.3);
   let near=exp(-abs(data.x)*22.0)*step;
   let stop=palette(data.y);
   radiance+=stop.rgb*stop.a*near*f.light.z*0.85;halo+=near*f.light.z*0.2*stop.a;
   if abs(data.x)<0.0025 {hit=true;break;}
   t+=step;
 }
 var alpha=clamp(halo,0.0,0.8);
 if hit {
   let p=ro+rd*t;let n=normal(p);let light=normalize(vec3f(-0.6,0.85,0.75));
   let lambert=max(dot(n,light),0.0);let rim=pow(1.0-max(dot(n,-rd),0.0),2.6);
   let half_vector=normalize(light-rd);let spec=pow(max(dot(n,half_vector),0.0),mix(90.0,5.0,f.light.y));
   let base=palette(data.y);
   // A short normal probe darkens the creases where the sculpture folds back on itself.
   let clearance=smoothstep(0.0,0.085,abs(scene(p+n*0.09).x));
   let shade=(0.14+0.88*lambert)*mix(0.46,1.0,clearance);
   let reflected=reflect(rd,n);
   let strip=smoothstep(0.76,0.98,reflected.y)*smoothstep(-0.85,0.42,reflected.x);
   let reverse=pow(max(dot(n,normalize(vec3f(0.75,-0.3,-0.6))),0.0),3.0);
   let glint=clamp(f.audio.z*f.motion.y,0.0,1.0);
   let pearl=palette(0.72+0.25*reflected.y).rgb;
   // A moving caustic follows the object in world space as the camera turns.
   let phase=dot(p,vec3f(6.0,10.0,-4.0))+3.4*data.y-f.clock.x*f.motion.x*1.4;
   let caustic=pow(max(cos(phase),0.0),12.0);
   let bounce=palette(0.22+0.26*data.y).rgb*reverse;
   radiance+=base.rgb*shade + bounce*0.42
      + pearl*rim*f.color.z*(0.65+glint+caustic*0.65)
      + (vec3f(spec)+strip*pearl*(1.0-f.light.y)*0.65)*f.color.w
      + base.rgb*caustic*(0.08+glint*0.48)*f.color.z;
   alpha=max(alpha,base.a);
 }
 let color=(vec3f(1)-exp(-radiance*f.light.x));
 alpha*=f.light.w;
 return vec4f(color*alpha,alpha);
}
