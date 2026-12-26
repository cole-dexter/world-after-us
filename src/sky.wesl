import bevy_pbr::render::{forward_io::VertexOutput, mesh_view_bindings::view};

struct Skies {
    sun: vec4<f32>,
    weather: vec4<f32>,
    horizon: vec4<f32>,
    zenith: vec4<f32>,
}
@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> sky: Skies;

fn jitter(p: vec2<f32>) -> f32 {
    var p3 = fract(vec3<f32>(p.xyx) * 0.1031);
    p3 += vec3<f32>(dot(p3, p3.yzx + vec3<f32>(33.33)));
    return fract((p3.x + p3.y) * p3.z);
}

fn soft(p: vec2<f32>) -> f32 {
    let base = floor(p);
    let w = fract(p);
    let u = w*w*(3.0 - 2.0*w);
    return mix(mix(jitter(base), jitter(base+vec2<f32>(1.0,0.0)), u.x),
               mix(jitter(base+vec2<f32>(0.0,1.0)),jitter(base+vec2<f32>(1.0,1.0)),u.x), u.y);
}

fn banks(p: vec2<f32>) -> f32 {
    var uv = p;
    var sum = 0.0;
    var scale = 0.52;
    for (var oct = 0; oct < 5; oct++) {
        sum += soft(uv) * scale;
        uv = mat2x2<f32>(1.77, -1.13, 1.13, 1.77) * uv + vec2<f32>(9.78,4.25);
        scale *= 0.49;
    }
    return sum;
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let d = normalize(in.world_position.xyz - view.world_position);
    let cos_sun = max(dot(d, sky.sun.xyz), 0.0);
    let day = sky.sun.w;
    let y = max(d.y,0.0);
    let overcast = sky.weather.x;
    let az = d.xz / (y + 0.11);
    var c = mix(sky.horizon.rgb,sky.zenith.rgb,1.0 - exp(-y*3.2));
    let peach = vec3<f32>(1.0,0.63,0.32);
    let dawn = sky.weather.w;
    let halo = mix(vec3<f32>(1.0,0.91,0.71), peach, dawn);
    c += (pow(cos_sun,6.0)*0.48+pow(cos_sun,255.0)*1.84) * halo * day;
    c += halo*smoothstep(0.99981,0.99994,cos_sun)*12.0*day;
    let star_uv = 310.0*d.xz/(y+0.26);
    let sparks = smoothstep(0.995,1.0,jitter(floor(star_uv))) *
        (1.0-smoothstep(0.05,0.36,length(fract(star_uv)-0.5)));
    c += vec3<f32>(sparks)*0.72*(1.0-day);
    c += vec3<f32>(1.0,1.25,1.63)*smoothstep(0.99972,0.99982,cos_sun)*(1.0-day);
    let uv = vec2<f32>(az.x*0.92,az.y*1.39)+sky.weather.yz;
    let n = banks(uv);
    let mask = smoothstep(0.595-overcast*0.49,0.755-overcast*0.45,n) * smoothstep(0.0,0.145,y);
    let shade = mix(sky.horizon.rgb*0.76, vec3<f32>(1.0,0.94,0.87)*(day+0.011), clamp(1.64-n*1.67,0.0,1.0));
    c = mix(c,shade+halo*pow(cos_sun,13.0)*day*0.65,mask*0.94);
    return vec4<f32>(c,1.0);
}
