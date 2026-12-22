// Angular discs and stellar points; CPU twin: lit/celestial.rs.
fn sky_disc(ray:vec3<f32>,centre:vec3<f32>,moon:bool)->vec3<f32> {
    if dot(ray,centre)<0.99 {return vec3<f32>(0.0);}
    var right=vec3<f32>(1.0,0.0,0.0);
    if abs(centre.y)<0.99 {right=normalize(cross(centre,vec3<f32>(0.0,1.0,0.0)));}
    let up=cross(right,centre);
    let flatten=select(0.78+0.22*min(max(centre.y,0.0)*20.0,1.0),1.0,moon);
    let u=dot(ray,right)/0.00465;let v=dot(ray,up)/(0.00465*flatten);
    let r=u*u+v*v;
    if r>=1.0 {return vec3<f32>(0.0);}
    let z=sqrt(1.0-r);
    if !moon {return view.weather[7].rgb*(0.4+0.6*z)*24.0;}
    let normal=right*u+up*v-centre*z;
    let lit=max(dot(normal,view.sky[6].xyz),0.0);
    let maria=sky_sample(vec4<u32>(352u,128u,64u,64u),vec2<f32>(u,v)*0.28+0.5).r;
    return vec3<f32>(0.62,0.72,0.95)*(lit*(0.65+0.35*maria)+0.018)*(0.25+0.75*view.weather[0].x);
}
fn sky_celestial(ray:vec3<f32>)->vec3<f32> {
    if ray.y<=0.0 {return vec3<f32>(0.0);}
    let sun=sky_disc(ray,view.sky[6].xyz,false);let moon=sky_disc(ray,view.moon.xyz,true);
    let ds=ray-view.sky[6].xyz;let dm=ray-view.moon.xyz;
    let width=0.00018+view.weather[0].y*0.00012;
    let aureole=0.13/(1.0+dot(ds,ds)/width);
    let halo=view.weather[0].x*0.05/(1.0+dot(dm,dm)/0.00022);
    var rgb=sun+moon+view.weather[7].rgb*aureole+vec3<f32>(0.45,0.63,1.0)*halo*view.weather[7].w;
    if view.moon.w<0.5 || view.weather[0].x<=0.0 {return rgb;}
    let cell=vec2<i32>(floor(sky_uv(ray)*64.0));
    for(var dy = -1; dy<=1;dy++) {for(var dx = -1;dx<=1;dx++) {
        let p=cell+vec2<i32>(dx,dy);
        if any(p<vec2<i32>(0)) || any(p>=vec2<i32>(64)) {continue;}
        let star=textureLoad(frame_floats,p+vec2<i32>(416,0),0);
        let delta=ray-star.xyz;let energy=abs(star.w);
        let radius=0.00065+0.0012*sqrt(energy);
        let shape=clamp(1.0-dot(delta,delta)/(radius*radius),0.0,1.0);
        let cycle=view.weather[3].z*0.013+energy*17.0;
        let twinkle=0.88+0.12*abs((cycle-floor(cycle))*2.0-1.0);
        let colour=select(vec3<f32>(0.76,0.86,1.0),vec3<f32>(1.0,0.78,0.58),star.w<0.0);
        rgb+=colour*energy*shape*shape*twinkle*view.weather[0].x;
    }}
    return rgb;
}
