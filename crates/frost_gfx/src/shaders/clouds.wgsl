// Per-pixel cloud shells and night sky. CPU twin: lit/clouds.rs.
fn weather_noise(p:vec2<f32>,layer:u32)->f32 {
    return sky_sample(vec4<u32>(352u,64u+layer*64u,64u,64u),p-floor(p)).r;
}
fn weather_smooth(a:f32,b:f32,x:f32)->f32 {
    let t=clamp((x-a)/(b-a),0.0,1.0); return t*t*(3.0-2.0*t);
}
fn cloud_amount(at:vec2<f32>,layer:u32)->f32 {
    let w=view.weather[1u+layer];
    if w.x<=0.0 {return 0.0;}
    var p=(at-view.weather[3].xy)/4800.0;
    if layer==1u {p=vec2<f32>(p.x*0.3+p.y*0.08,p.y*1.2);}
    let warp=vec2<f32>(weather_noise(p*0.7+vec2<f32>(0.13,0.61),layer),weather_noise(p*0.7+vec2<f32>(0.73,0.29),layer));
    p+=(warp-0.5)*0.08;
    var n=0.0; var weight=0.57;
    for(var i=0;i<6;i++) {
        n+=weather_noise(p,layer)*weight;
        p=vec2<f32>(p.x*1.6+p.y*1.2+0.17,-p.x*1.2+p.y*1.6+0.31);
        weight*=0.5;
    }
    let threshold=0.76-w.x*0.50;
    return weather_smooth(threshold,threshold+0.17,n)*w.y;
}
// Finite 600 m cumulus slab. These constants and all quadrature match lit/clouds.rs.
fn volume_density(p:vec2<f32>,height:f32)->f32 {
    if height<0.0 || height>=1.0 {return 0.0;}
    let column=cloud_amount(p+vec2<f32>(height*40.0,-height*30.0),0u);
    let body=column/max(view.weather[1].y,0.0001);
    let top=0.25+body*0.75;
    let shape=weather_smooth(0.0,0.12,height)*(1.0-weather_smooth(top*0.55,top,height));
    let erosion=weather_noise((p-view.weather[3].xy)/600.0+vec2<f32>(height*0.7,-height*0.9),0u);
    return max(body*shape-erosion*0.22*(1.0-body*0.5),0.0)*view.weather[1].y;
}
fn cloud_pass(tau:f32)->f32 {
    return 1.0/(1.0+tau+tau*tau*(0.5+tau*(0.16666667+0.041666667*tau)));
}
fn volume_light(p:vec2<f32>,height:f32,light:vec3<f32>)->f32 {
    let edge=select(height,1.0-height,light.y>=0.0);
    let along=min(edge/max(abs(light.y),0.08),3.0);
    var depth=0.0;
    for(var j=0;j<2;j++) {
        let t=(f32(j)+0.5)*along*0.5;
        depth+=volume_density(p+light.xz*t*600.0,height+light.y*t);
    }
    return cloud_pass(depth*along*2.0);
}
fn weather_cumulus(dir:vec3<f32>,distance:f32,rgb:vec3<f32>)->vec3<f32> {
    let light=select(view.moon.xyz,view.sky[6].xyz,view.sky[6].y > -0.06);
    let mu=clamp(dot(dir,light),-1.0,1.0);
    let den=1.0+0.76*0.76-2.0*0.76*mu;
    let phase=(1.0-0.76*0.76)/(den*sqrt(den));
    let path=1.0/max(dir.y,0.15);
    var transmitted=1.0;var scatter=vec3<f32>(0.0);
    // Analytic column/slant depth: four heights, two light samples each (12 densities).
    let p=view.weather[4].xz+dir.xz*distance;
    for(var i=0;i<4;i++) {
        let height=(f32(i)+0.5)*0.25;
        let density=volume_density(p,height);
        if density<=0.0 {continue;}
        let alpha=1.0-cloud_pass(density*path);
        let lit=volume_light(p,height,light);
        let powder=1.0-cloud_pass(density*2.0);
        let direct=lit*(0.85+powder*0.35+phase*0.12);
        let source=(view.weather[5].rgb+view.moon_color.rgb*1.6)*direct
            +view.weather[6].rgb*(0.45+height*0.55);
        scatter+=transmitted*alpha*source;
        transmitted*=1.0-alpha;
    }
    let fade=weather_smooth(0.04,0.22,dir.y);
    return rgb*(1.0-fade+transmitted*fade)+scatter*fade;
}
fn weather_clouds(dir:vec3<f32>,base:vec3<f32>)->vec3<f32> {
    var rgb=base;
    if view.weather[0].w<0.5 || dir.y<=0.0 {return rgb;}
    for(var index=0u;index<2u;index++) {
        let layer=1u-index;let w=view.weather[1u+layer];
        if w.x<=0.0 {continue;}
        let h=max(w.z-view.weather[4].y,1.0);let b=6360000.0*dir.y;
        let distance=12720000.0*h/(sqrt(b*b+12720000.0*h)+b);
        if layer==0u {rgb=weather_cumulus(dir,distance,rgb);continue;}
        let p=view.weather[4].xz+dir.xz*distance;
        let amount=cloud_amount(p,layer);
        let alpha=(1.0-1.0/(1.0+amount*5.0))*weather_smooth(0.08,0.45,dir.y)*0.25;
        if alpha<=0.0 {continue;}
        let light_dir=select(view.moon.xyz,view.sky[6].xyz,view.sky[6].y > -0.06);
        let tap1=cloud_amount(p+light_dir.xz*420.0,layer);
        let tap2=cloud_amount(p+light_dir.xz*1100.0,layer);
        let transmission=1.0/(1.0+(tap1+tap2)*2.4+amount*0.7);
        let mu=clamp(dot(dir,light_dir),-1.0,1.0);
        let den=1.0+0.76*0.76-2.0*0.76*mu;
        let phase=(1.0-0.76*0.76)/(den*sqrt(den));
        let powder=1.0-1.0/(1.0+amount*3.0);
        let silver=phase*0.10/(1.0+amount*amount*8.0);
        let direct=transmission*(0.6+0.4*powder)+silver;
        let light=view.weather[5].rgb+view.moon_color.rgb*1.6;
        let cloud=light*direct+view.weather[6].rgb*(0.36+0.24/(1.0+amount*2.0));
        rgb=rgb*(1.0-alpha)+cloud*alpha;
    }
    return rgb;
}
fn weather_night(d:vec3<f32>)->vec3<f32> {
    let dark=view.weather[0].x;
    let band=max(1.0-abs(dot(d,vec3<f32>(0.421,0.316,0.843)))/0.24,0.0);
    let dust=weather_noise(d.xz*0.9+vec2<f32>(0.4,0.5),1u);
    let milky=band*band*(0.3+dust*0.7);
    let horizon=max(1.0-abs(d.y),0.0);
    let anti=clamp(1.0-dot(d.xz,view.sky[6].xz),0.0,2.0)*0.5;
    let twilight=max(1.0-abs(view.sky[6].y+0.055)/0.12,0.0);
    let belt=weather_smooth(0.0,0.10,d.y)*(1.0-weather_smooth(0.12,0.32,d.y))*anti*twilight;
    let lingering=weather_smooth(-0.30,-0.04,view.sky[6].y)*(1.0-weather_smooth(0.0,0.25,view.sky[6].y));
    let warm=lingering*(0.45+0.55*horizon)*(1.0-0.45*anti);
    let bounce=(1.0-weather_smooth(0.0,0.09,abs(d.y)))*view.weather[0].z;
    return (dark*view.weather[5].w*(vec3<f32>(0.024,0.042,0.078)*(0.55+0.45*horizon)+vec3<f32>(0.012,0.015,0.025)*milky)
        +vec3<f32>(0.16,0.075,0.03)*warm+vec3<f32>(0.13,0.043,0.070)*belt+vec3<f32>(0.09,0.065,0.035)*bounce*(1.0-dark))*vec3<f32>(view.weather[1].w,view.weather[2].w,view.weather[3].w);
}
