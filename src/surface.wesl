// Bellwater surface response. Both rendering paths use the same inputs.
import bevy_pbr::render::{
    pbr_functions::alpha_discard,
    pbr_fragment::pbr_input_from_standard_material,
    pbr_types::{PbrInput, STANDARD_MATERIAL_FLAGS_UNLIT_BIT},
    mesh_view_bindings::view,
};
@if(PREPASS_PIPELINE)
import bevy_pbr::{
    prepass::io::{VertexOutput, FragmentOutput},
    deferred::functions::deferred_output,
};
@else
import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
};

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> optics: vec4<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(101) var visibility: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(102) var sky_filter: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(103) var<uniform> incident: vec4<f32>;

// World metres, never screen UVs. Adjacent blocks share the same pattern.
fn hash(p: vec2<f32>) -> f32 {
    var v = fract(p.xyx * vec3<f32>(0.1031, 0.11369, 0.13787));
    v += vec3<f32>(dot(v, v.yzx + vec3<f32>(19.19)));
    return fract((v.x + v.y) * v.z);
}

fn grain(p: vec2<f32>) -> f32 {
    let cell = floor(p);
    let x = fract(p);
    let t = x*x*(3.0-2.0*x);
    return mix(mix(hash(cell),hash(cell+vec2<f32>(1.0,0.0)),t.x),
               mix(hash(cell+vec2<f32>(0.0,1.0)),hash(cell+1.0),t.x),t.y);
}

// Upper half contains four sky visibility samples. Lower half
// contains district heights in eighths of a metre and pond depth.
fn site_uv(p: vec3<f32>) -> vec2<f32> {
    let size = vec2<f32>(textureDimensions(visibility));
    return vec2<f32>(0.5,0.25)+p.xz/(size*4.0);
}
fn sky_access(p: vec3<f32>) -> f32 {
    let uv = site_uv(p);
    let f = textureSampleLevel(visibility,sky_filter,min(uv,vec2<f32>(1.0,0.495)),0.0);
    let t = clamp((vec4<f32>(p.y) - vec4<f32>(0.2,4.0,10.0,18.0))
        / vec4<f32>(3.8,6.0,8.0,12.0),vec4<f32>(0.0),vec4<f32>(1.0));
    let access = f.x + dot(t,vec4<f32>(f.yzw,1.0)-f);
    let edge = abs(uv*vec2<f32>(1.0,2.0)-0.5);
    return mix(access,1.0,smoothstep(0.49,0.53,max(edge.x,edge.y)));
}

// A short walk across the height field supplies local reflections even
// for buildings and trees outside the window. Rough surfaces retain the
// prefiltered cubemap. The high-quality pass adds actual visible geometry.
fn local_reflection(p: vec3<f32>, ray: vec3<f32>) -> vec3<f32> {
    let dims = vec2<i32>(textureDimensions(visibility));
    var result = incident.rgb * (0.67 + 0.18*max(0.0,ray.y));
    var travel = 3.3;
    for (var i=0; i<13; i++) {
        let hit = p + ray * travel;
        if hit.y < 0.0 {
            result *= vec3<f32>(0.135,0.112,0.085);
            break;
        }
        let texel = vec2<i32>(floor(site_uv(hit)*vec2<f32>(dims)));
        if any(texel<vec2<i32>(0)) || texel.x>=dims.x || texel.y>=dims.y/2 || hit.y>=32.0 { break; }
        let s = textureLoad(visibility,texel+vec2<i32>(0,dims.y/2),0);
        if hit.y < s.r*31.875 {
            let course = fract(hit.y/3.45);
            let across = fract((hit.x+hit.z)/2.8+s.a);
            let pane = abs(course-0.5)<0.24 && abs(across-0.5)<0.265;
            let stone = mix(vec3<f32>(0.35,0.20,0.14),vec3<f32>(0.51,0.46,0.39),s.a);
            result *= select(stone,vec3<f32>(0.075,0.104,0.14),pane)*(0.51+0.034*hit.y);
            break;
        }
        if hit.y < s.g*31.875 && hit.y > s.g*7.0 {
            result *= vec3<f32>(0.138,0.226,0.088)*(0.55+grain(hit.xz*1.47));
            break;
        }
        travel += 2.9;
    }
    return result;
}

// Damped circular wavelets where rain strikes the liquid film. Keep each
// event inside its cell and bring the slope back to zero before recycling.
fn ring(p: vec2<f32>, t: f32) -> vec2<f32> {
    let cell = floor(p);
    let seed = hash(cell);
    let phase = fract(t + seed);
    let delta = fract(p) - vec2<f32>(0.34 + 0.32*seed,0.34+0.32*hash(cell+7.1));
    let r = length(delta);
    let front = r - phase * 0.32;
    let slope = sin(103.0*front) * (1.0-smoothstep(0.0,0.078,abs(front)));
    return delta / max(0.02, r) * slope * (1.0-phase) * smoothstep(0.0,0.2,phase);
}

fn respond(pbr: ptr<function, PbrInput>) {
    let family = optics.x;
    let film = optics.y;
    let rain = optics.z;
    let t = optics.w;
    let p = (*pbr).world_position.xyz;
    let n = (*pbr).world_normal;
    let openness = sky_access(p + n*1.15);
    // Warm bounce at the foot of a wall, cooler skylight on the roof.
    let ambient = mix(vec3<f32>(0.51,0.45,0.40), vec3<f32>(1.02,1.03,1.05), openness);
    (*pbr).diffuse_occlusion *= ambient;
    (*pbr).specular_occlusion *= 0.62 + 0.38*openness;
    if family <= 0.0 {return;}
    var tint = (*pbr).material.base_color.rgb;
    var mirror = 0.0;
    let dist = distance(view.world_position, p);
    let detail = 1.0-smoothstep(12.0,55.0,dist);
    let wall = p.xz + vec2<f32>(p.y*0.679,p.y*0.837);
    let across = vec2<f32>(p.x+p.z,p.y);
    if family == 1.0 {
        let fleck = grain(wall*0.72) * 0.58 + grain(wall*2.17) * 0.27 + grain(wall*9.57)*0.15;
        let dust = (1.0-smoothstep(0.02,1.03+fleck, p.y))*(1.0-abs(n.y));
        let stain = grain(across*vec2<f32>(6.4,0.43))*0.6
                    + grain(across*vec2<f32>(24.1,1.44))*0.4;
        let streaks = smoothstep(0.53,0.86,stain)*(1.0-abs(n.y));
        let damp = clamp(0.57*dust + 0.39*streaks + film*0.51,0.0,1.0);
        tint *= mix(vec3<f32>(1.0),vec3<f32>(0.53,0.49,0.41),damp) * (0.79+0.42*fleck);
        (*pbr).material.perceptual_roughness *= 1.0-film*(0.18+0.41*max(n.y,0.0))*fleck;
    } else if family == 2.0 {
        let q = mat2x2<f32>(0.8,0.6,-0.6,0.8) * p.xz;
        let wear = grain(q*0.72)*0.42 + grain(q*2.6)*0.29 + grain(q*7.5)*0.19 + grain(q*26.0)*0.10;
        let grit = grain(q*84.4);
        let pond = textureSampleLevel(visibility,sky_filter,site_uv(p)+vec2<f32>(0.0,0.5),0.0).b;
        let wet = max(film,pond*0.87);
        let film_depth = smoothstep(0.18,0.86,wear + 0.41*wet - 0.3 + pond*0.1) * wet;
        mirror = film_depth * film_depth;
        tint *= (0.61 + 0.79*wear) * (1.0 + (grit-0.5)*detail*0.36);
        tint *= mix(vec3<f32>(1.0),vec3<f32>(0.34,0.40,0.47),film_depth);
        (*pbr).material.perceptual_roughness = mix(
            clamp(0.16+0.9*(*pbr).material.perceptual_roughness,0.64,0.99),
            0.105,film_depth);
        (*pbr).N = normalize(mix((*pbr).N,n,0.84*film_depth));
        if rain > 0.0 && detail>0.0 {
            let ripple = ring(p.xz*2.4, t*1.5) * (0.075*rain*film_depth*detail);
            (*pbr).N = normalize((*pbr).N + vec3<f32>(ripple.x,0.0,ripple.y));
        }
    } else if family == 3.0 {
        // Long-wavelength waviness on old glazing and uneven rain trails.
        let bend = vec2<f32>(grain(wall*1.28),grain(wall*1.68 + 9.7)) - 0.5;
        let clean = grain(across * vec2<f32>(59.2,1.9));
        let drops = smoothstep(0.47,0.91,clean)*film;
        let warp = (bend*0.037 + vec2<f32>(drops*0.054,0.0))*detail;
        (*pbr).N = normalize((*pbr).N+vec3<f32>(warp.x,warp.y,-warp.x));
        (*pbr).material.perceptual_roughness += (0.094*clean+0.10*drops)*detail;
        tint *= (0.82+0.29*clean);
        mirror = 0.83;
    } else if family == 4.0 || family == 5.0 {
        let sea = family==4.0;
        mirror = select(0.91,0.0,sea);
        let wind = p.xz * select(6.4,1.0,sea);
        let swell = vec2<f32>(sin(dot(wind,vec2<f32>(1.2,3.5))+t*1.58),
            sin(dot(wind,vec2<f32>(-2.5,6.9))-t*2.4));
        let micro = vec2<f32>(grain(wind*vec2<f32>(1.62,5.5) + vec2<f32>(0.0,t*0.57)),
                              grain(wind*vec2<f32>(2.15,8.4) - vec2<f32>(0.0,t*0.81)))-0.5;
        var offset = (swell*0.38+micro)*select(0.013,0.126,sea);
        if rain>0.0 && detail>0.0 {
            offset += (ring(p.xz*1.8,t*1.8)+ring(p.xz*2.47+0.3,t*1.41))*(0.14*rain*detail);
        }
        (*pbr).N = normalize(mix((*pbr).N,n,0.54)+vec3<f32>(offset.x,0.0,offset.y));
        (*pbr).material.perceptual_roughness = select(0.078,0.12,sea) + 0.046*rain;
    } else if family == 6.0 {
        let variation = grain(wall*1.73);
        let cluster = grain(wall*13.1);
        tint *= 1.0+(cluster-0.50)*1.16*detail;
        tint *= mix(vec3<f32>(0.72,0.81,0.92),vec3<f32>(1.36,1.12,0.84),variation);
    } else if family == 7.0 {
        let patina = grain(wall*3.3)*0.7 + grain(wall*18.7)*0.3;
        (*pbr).material.perceptual_roughness += (patina-0.57)*0.35;
        tint *= 0.82 + patina * 0.35;
    } else if family == 8.0 {
        // Road grime dulls the skirt. StandardMaterial supplies the clear coat.
        let grime = (1.0-smoothstep(0.12,0.74,p.y)) * grain(wall*12.4);
        tint *= mix(vec3<f32>(1.0),vec3<f32>(0.62,0.52,0.44),grime);
        (*pbr).material.perceptual_roughness += grime*0.31 - film*0.08;
        mirror = (0.39+film*0.23)*(1.0-grime);
    } else if family == 9.0 {
        tint *= 1.0-film*0.28;
        (*pbr).material.perceptual_roughness *= 1.0-film*0.27;
    }
    if mirror>0.055 && detail>0.0 {
        let dir = reflect(-(*pbr).V, (*pbr).N);
        let fresnel = 0.075+0.77*pow(1.0-clamp(dot((*pbr).V,(*pbr).N),0.0,1.0),5.0);
        let weight = detail * mirror * incident.a;
        (*pbr).specular_occlusion *= 1.0-0.66*weight;
        (*pbr).material.emissive = vec4<f32>(local_reflection(p,dir)*(weight*fresnel),0.0);
    }
    (*pbr).material.base_color = vec4<f32>(tint,(*pbr).material.base_color.a);
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) front: bool) -> FragmentOutput {
    var surface = pbr_input_from_standard_material(in, front);
    surface.material.base_color = alpha_discard(surface.material.flags, surface.material.alpha_cutoff, surface.material.base_color);
    let lit = (surface.material.flags & STANDARD_MATERIAL_FLAGS_UNLIT_BIT) == 0u;
    if lit { respond(&surface); }
@if(PREPASS_PIPELINE)
    let out = deferred_output(in, surface);
@if(!PREPASS_PIPELINE)
    var out: FragmentOutput;
@if(!PREPASS_PIPELINE)
    if lit {
        out.color = apply_pbr_lighting(surface);
    } else {
        out.color = surface.material.base_color;
    }
@if(!PREPASS_PIPELINE)
    out.color = main_pass_post_lighting_processing(surface, out.color);
    return out;
}
