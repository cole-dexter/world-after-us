import bevy_pbr::render::{forward_io::{Vertex, decompress_vertex}, mesh_view_bindings::view};

struct Conditions {
    fall: vec4<f32>,
    map: vec4<f32>,
    light: vec4<f32>,
}
@group(constants::MATERIAL_BIND_GROUP) @binding(0) var<uniform> air: Conditions;
@group(constants::MATERIAL_BIND_GROUP) @binding(1) var heights: texture_2d<f32>;

struct Particle {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) opacity: f32,
}

@vertex
fn vertex(input: Vertex) -> Particle {
    let v = decompress_vertex(input, input.instance_index);
    var out: Particle;
    out.uv = v.uv;
    out.opacity = 0.0;
    out.clip = vec4<f32>(-3.0, -3.0, 0.0, 1.0);
    let u = v.position;
    let n = fract(dot(u, vec3<f32>(415.11, 345.29, 227.97)));
    if n > air.fall.z {
        return out;
    }
    let snow = air.fall.w;
    let t = air.fall.x;
    let wind = air.fall.y * 0.36;
    let velocity = vec3<f32>(wind, -mix(8.5,1.16,snow)*(0.81+n*0.47), 0.63*wind);
    let size = vec3<f32>(24.0,12.0,24.0);
    var delta = velocity*t - view.world_position;
    delta.x += snow * sin(t*2.6+u.x*31.0)*0.34;
    let rel = (fract(u + delta / size)-0.5)*size;
    let p = view.world_position + rel;
    let cell = vec2<i32>(round((p.xz+air.map.xy)/air.map.z));
    let roof = textureLoad(heights,cell,0).r * air.map.w;
    if p.y < roof || length(rel) < 0.67 { return out; }
    let right = view.world_from_view[0].xyz;
    let axis = mix(-velocity*0.018,view.world_from_view[1].xyz*0.028,snow);
    let width = mix(0.0075,0.025,snow);
    let offset = (right*width*v.uv.x + axis*v.uv.y)*(0.76+0.53*n);
    out.clip = view.clip_from_world*vec4<f32>(p+offset,1.0);
    out.opacity = (1.0-smoothstep(7.0,12.0,length(rel)))*(1.0-smoothstep(5.0,6.0,abs(rel.y)));
    return out;
}

@fragment
fn fragment(input: Particle) -> @location(0) vec4<f32> {
    let radial = 1.0-smoothstep(0.32,1.0,dot(input.uv,input.uv));
    return vec4<f32>(air.light.rgb,air.light.a*radial*input.opacity);
}
