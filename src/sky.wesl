import bevy_pbr::render::{forward_io::VertexOutput, mesh_view_bindings::view};

struct Skies {
    sun: vec4<f32>,
    weather: vec4<f32>,
    horizon: vec4<f32>,
    zenith: vec4<f32>,
}
@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> sky: Skies;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var clouds: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(2) var cloud_sampler: sampler;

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
    let cos_sun = clamp(dot(d, sky.sun.xyz), 0.0, 1.0);
    let day = sky.sun.w;
    let y = clamp(d.y,0.0,1.0);
    let overcast = sky.weather.x;
    let az = d.xz / (y + 0.11) * (1.0 - view.world_position.y/505.0) + view.world_position.xz/505.0;
    // A shallow marine layer with a much shorter optical path overhead.
    let haze = exp(-y*(6.8-2.7*overcast));
    var c = mix(sky.zenith.rgb,sky.horizon.rgb * 0.78,haze);
    // Single scatter approximation. The Rayleigh phase is symmetric,
    // marine aerosols have a much narrower forward lobe.
    let mu = dot(d,sky.sun.xyz);
    let rayleigh = 0.75*(1.0+mu*mu);
    let g = 0.72;
    let mie = (1.0-g*g)/pow(max(0.001,1.0+g*g-2.0*g*mu),1.5);
    let depth = vec3<f32>(0.118,0.183,0.317)/max(y+0.085,0.085);
    let path = vec3<f32>(1.0)-exp(-depth);
    let scattered = (vec3<f32>(0.10,0.24,0.52)*rayleigh + vec3<f32>(0.072*mie)) * path;
    c += scattered * (1.0-overcast)*day*sky.zenith.w;
    let peach = vec3<f32>(1.0,0.63,0.32);
    let dawn = sky.weather.w;
    let halo = mix(vec3<f32>(1.0,0.91,0.71), peach, dawn);
    // Use the observed sky's chromaticity as cloud coverage, not as
    // emitted light. All lighting and the disk follow the simulated sun.
    let bearing = atan2(d.x, -d.z) * 0.15915494;
    let uv = vec2<f32>(bearing + 0.27 + sky.weather.y / 138.0, 1.0 - asin(y)*0.63661977);
    let photo = textureSampleLevel(clouds, cloud_sampler, uv, 0.0).rgb;
    let vapor = smoothstep(0.26,0.91,photo.r/max(photo.b,0.001));
    let broken = vapor * smoothstep(0.01,0.23,overcast) * (1.0 - smoothstep(0.62,0.99,overcast));
    let bank = banks(az * vec2<f32>(1.46,2.4) + sky.weather.yz);
    let deck = smoothstep(0.38,0.96,overcast);
    let thickness = smoothstep(0.60-overcast*0.46,0.82-overcast*0.42,bank + vapor*0.14);
    let coverage = max(broken,deck*thickness) * smoothstep(0.0,0.095,y);
    // Retain internal contrast from the HDR cloud scan. Heavy weather
    // obscures the sunlit banks with a darker, lower moving layer.
    let backlight = pow(cos_sun,6.0);
    let silver = pow(1.0-vapor,2.0)*backlight;
    let scatter = mix(vec3<f32>(0.85,0.92,1.0),vec3<f32>(1.0,0.976,0.937),smoothstep(0.09,0.44,photo.g));
    let light = mix(scatter,peach,dawn*(0.16+0.79*backlight));
    let strata = 0.47 - bank*0.47 + 0.22*photo.g + 0.067*haze;
    let edge = 0.11 + 1.94*photo.g + 0.34*silver;
    let body = mix(edge,strata,deck*thickness);
    c = mix(c, light * body * (1.47*day+0.017),coverage);
    let transmittance = (1.0-0.92*overcast*overcast)*(1.0-coverage*0.69);
    let aureole = 0.16*backlight + 0.57*pow(cos_sun,83.0) + 4.6*pow(cos_sun,1160.0);
    c += halo * (aureole + smoothstep(0.99998,0.999996,cos_sun)*22.0) * day * transmittance;
    let star_uv = 310.0*d.xz/(y+0.26);
    let sparks = smoothstep(0.995,1.0,jitter(floor(star_uv))) *
        (1.0-smoothstep(0.05,0.36,length(fract(star_uv)-0.5)));
    let clear_night = (1.0-smoothstep(0.01,0.23,day)) * (1.0-coverage) * smoothstep(0.0,0.12,y);
    c += vec3<f32>(sparks)*0.72*clear_night;
    c += vec3<f32>(1.0,1.25,1.63)*smoothstep(0.99972,0.99982,cos_sun)*clear_night;
    return vec4<f32>(c,1.0);
}
