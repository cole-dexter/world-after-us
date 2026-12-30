@if(!PREPASS_PIPELINE && VIEW_TRANSMISSION_TEXTURE && DEPTH_PREPASS && !MULTISAMPLED)
import bevy_pbr::render::mesh_view_bindings::{depth_prepass_texture, view_transmission_texture, view_transmission_sampler};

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
@group(constants::MATERIAL_BIND_GROUP) @binding(104) var<uniform> sun: vec4<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(105) var<uniform> winds: vec4<f32>;

@group(constants::MATERIAL_BIND_GROUP) @binding(106) var clouds: texture_2d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(107) var cloud_sampler: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(108) var radiance_grid: texture_3d<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(109) var volume_filter: sampler;
@group(constants::MATERIAL_BIND_GROUP) @binding(110) var<uniform> grid_origin: vec4<f32>;
@group(constants::MATERIAL_BIND_GROUP) @binding(111) var<uniform> waves: array<vec4<f32>,10>;

@group(constants::MATERIAL_BIND_GROUP) @binding(112) var<uniform> berths: array<vec4<f32>,4>;
@group(constants::MATERIAL_BIND_GROUP) @binding(113) var<uniform> tide: vec4<f32>;

// Project the optical footprint onto each bent wave vector. Carry the
// filtered-out mean-square slope into roughness, preserving crosswise
// ripples at glancing angles. See swell/optics.rs for the CPU path.
fn harbour(at: vec2<f32>, width: f32, sight: vec2<f32>, n: vec3<f32>, t: f32) -> vec3<f32> {
    let a = vec2<f32>(0.87,1.08);
    let b = vec2<f32>(1.39,-0.62);
    let phi = dot(a,at)+t*0.392699082;
    let psi = dot(b,at)-t*0.261799388;
    let p = at + vec2<f32>(sin(phi),cos(psi))*0.21;
    let du = vec2<f32>(1.0,0.0) + 0.21*cos(phi)*a;
    let dv = vec2<f32>(0.0,1.0) - 0.21*sin(psi)*b;
    var offset = vec2<f32>(0.0);
    var variance = 0.0;
    for(var i=0; i<10; i++){
        let v = waves[i];
        let k = du*v.x + dv*v.y;
        let projected = vec3<f32>(k.x,0.0,k.y) - n*dot(k,sight);
        let blur = dot(projected,projected)*width*width;
        let response = 1.0 / (1.0+0.137*blur+0.014*blur*blur);
        offset += k * (v.w*cos(dot(p,v.xy)+v.z)*response);
        variance += 0.5*v.w*v.w*dot(k,k)*(1.0-response*response);
    }
    // District bounds in metres (HALF_X and HALF_Z).
    let shore = abs(at)-vec2<f32>(120.0,150.0);
    let reach = 0.13+0.87*smoothstep(-10.0,0.0,max(shore.x,shore.y));
    return vec3<f32>(offset*reach,variance*reach*reach);
}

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

// Sky, heights, albedo, four diffuse and four directional bands, then moisture.
const ROW: f32 = 1.0/12.0;
fn site_uv(p: vec3<f32>) -> vec2<f32> {
    let size = vec2<f32>(textureDimensions(visibility));
    return vec2<f32>(0.5,0.5*ROW)+p.xz/(size*4.0);
}
fn sky_access(p: vec3<f32>) -> f32 {
    let uv = site_uv(p);
    let f = textureSampleLevel(visibility,sky_filter,clamp(uv,vec2<f32>(0.0,0.001),vec2<f32>(1.0,ROW-0.001)),0.0);
    let t = clamp((vec4<f32>(p.y) - vec4<f32>(0.2,4.0,10.0,18.0))
        / vec4<f32>(3.8,6.0,8.0,12.0),vec4<f32>(0.0),vec4<f32>(1.0));
    let access = f.x + dot(t,vec4<f32>(f.yzw,1.0)-f);
    let edge = abs(uv*vec2<f32>(1.0,12.0)-0.5);
    return mix(access,1.0,smoothstep(0.49,0.53,max(edge.x,edge.y)));
}

// Recover lit facades, trams and tree silhouettes in transparent water.
// Infinite reverse-Z projection, clip.w in metres. Only the forward
// transmission pass may read the opaque scene copy.
@if(!PREPASS_PIPELINE && VIEW_TRANSMISSION_TEXTURE && DEPTH_PREPASS && !MULTISAMPLED)
fn reflected_scene(p: vec3<f32>, ray: vec3<f32>, fallback: vec3<f32>) -> vec3<f32> {
    if ray.y < 0.015 { return fallback; }
    let origin = view.clip_from_world*vec4<f32>(p + vec3<f32>(0.0,0.024,0.0),1.0);
    let slope = view.clip_from_world*vec4<f32>(ray,0.0);
    let dims = vec2<f32>(textureDimensions(depth_prepass_texture));
    var prev = 0.04;
    var dist = 0.125;
    var hit = false;
    var limit = 0.0;
    let steps = select(21,36,winds.z>2.0);
    var at = vec2<f32>(0.0);
    var depth_error = 100.0;
    for (var i=0; i<steps+5; i++) {
        let q = origin + dist*slope;
        if q.w<=0.0 { break; }
        let uv = q.xy/q.w * vec2<f32>(0.5,-0.5)+0.5;
        if min(uv.x,uv.y)<=0.0 || max(uv.x,uv.y)>=1.0 { break; }
        let z = textureLoad(depth_prepass_texture,vec2<i32>(uv*dims),0);
        let delta = q.w - q.z/max(0.000001,z);
        if delta >= 0.0 {
            limit = dist;
            hit = true;
            at = uv;
            depth_error = delta;
        } else {
            prev = dist;
        }
        if hit {
            dist = (limit+prev)*0.5;
            if limit-prev < 0.025 { break; }
        } else {
            dist += select(0.22,0.12,winds.z>2.0) + dist*select(0.247,0.146,winds.z>2.0);
            if dist>55.0 || i>=steps { break; }
        }
    }
    if !hit {return fallback;}
    let inset = min(at,1.0-at);
    let edge = smoothstep(0.005,0.075,min(inset.x,inset.y));
    let trust = edge*(1.0-smoothstep(0.1,0.6+0.027*limit,depth_error))*smoothstep(0.15,0.6,limit);
    let reflected = textureSampleLevel(view_transmission_texture,view_transmission_sampler,at,0.0).rgb;
    return mix(fallback,min(reflected,vec3<f32>(6.0)),trust);
}

// A short walk across the height field supplies local reflections even
// for buildings and trees outside the window. Rough surfaces retain the
// prefiltered cubemap. The high-quality pass adds actual visible geometry.
fn local_reflection(p: vec3<f32>, ray: vec3<f32>) -> vec3<f32> {
    let dims = vec2<i32>(textureDimensions(visibility));
    var result = incident.rgb * (0.67 + 0.18*max(0.0,ray.y));
    let close = winds.z>2.0;
    var travel = select(3.3,2.2,close);
    for (var i=0; i<select(13,29,close); i++) {
        let hit = p + ray * travel;
        if hit.y < 0.0 {
            result *= vec3<f32>(0.135,0.112,0.085);
            break;
        }
        let texel = vec2<i32>(floor(site_uv(hit)*vec2<f32>(dims)));
        if any(texel<vec2<i32>(0)) || texel.x>=dims.x || texel.y>=dims.y/12 || hit.y>=32.0 { break; }
        let s = textureLoad(visibility,texel+vec2<i32>(0,dims.y/12),0);
        if hit.y < s.r*31.875 {
            let course = fract(hit.y/3.45);
            let across = fract((hit.x+hit.z)/2.8+s.a);
            let pane = abs(course-0.5)<0.24 && abs(across-0.5)<0.265;
            let stone = textureLoad(visibility,texel+vec2<i32>(0,2*dims.y/12),0).rgb;
            result *= select(stone,vec3<f32>(0.075,0.104,0.14),pane)*(0.51+0.034*hit.y);
            break;
        }
        if hit.y < s.g*31.875 && hit.y > s.g*7.0 {
            let foliage = textureLoad(visibility,texel+vec2<i32>(0,2*dims.y/12),0);
            let occupancy = grain(hit.xz*1.47);
            if occupancy > 0.17+0.83*foliage.a {
                travel += select(2.9,1.55,close);
                continue;
            }
            result *= mix(vec3<f32>(0.105,0.082,0.055),foliage.rgb,foliage.a)*(0.55+occupancy);
            break;
        }
        travel += select(2.9,1.55,close);
    }
@if(!PREPASS_PIPELINE && VIEW_TRANSMISSION_TEXTURE && DEPTH_PREPASS && !MULTISAMPLED)
    if optics.x == 5.0 && winds.z>=2.0 {
        result = reflected_scene(p,ray,result);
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

// Cross-fade two low fog fields across the high photo's longitude seam.
fn projected_bank(uv: vec2<f32>, phase: f32) -> f32 {
    let opacity = smoothstep(125.0,138.0,-phase);
    let field = banks(uv);
    if opacity<=0.0 {return field;}
    return mix(field,banks(uv+vec2<f32>(138.0,0.0)),opacity);
}

// The same two cloud layers obscure the solar disk and cast the ground
// shadow. High layer at 1,480 m in an angular photograph, lower banks at
// 505 m. Optical path increases towards the horizon.
fn scanned_layer(d: vec3<f32>, p: vec3<f32>, drift: f32) -> vec4<f32> {
    let h = max(0.0,d.y);
    let footprint = vec3<f32>(p.x,0.0,p.z)*h/1480.0;
    let ray = normalize(d*(1.0-p.y/1480.0)+footprint);
    let bearing = atan2(ray.x, -ray.z) * 0.15915494;
    let uv = vec2<f32>(bearing + 0.27 + drift/138.0, 1.0 - asin(clamp(ray.y,0.0,1.0))*0.63661977);
    let photo = textureSampleLevel(clouds, cloud_sampler, uv, 0.0).rgb;
    return vec4<f32>(photo,smoothstep(0.26,0.91,photo.r/max(photo.b,0.001)));
}
fn layer_opacity(bank: f32, vapor: f32, overcast: f32, height: f32) -> vec2<f32> {
    let high = vapor*smoothstep(0.01,0.23,overcast)*(1.0-smoothstep(0.65,0.99,overcast));
    let density = smoothstep(0.61-overcast*0.46,0.83-overcast*0.42,bank+vapor*0.10);
    let tau = density*smoothstep(0.23,0.89,overcast)*2.85/max(0.40,height);
    let low = 1.0-exp(-tau);
    return vec2<f32>(1.0-(1.0-high)*(1.0-low),low)*smoothstep(0.0,0.095,height);
}

// Reconstruct diffuse transfer and beam visibility, with no ambient return
// above the last probe. Match the cloud sheet to the same projection as sky.
fn exchange(p: vec3<f32>, n: vec3<f32>, pbr: ptr<function,PbrInput>) {
    let uv = site_uv(p+n*1.6);
    if uv.x<=0.0 || uv.x>=1.0 || uv.y<0.001 || uv.y>ROW-0.001 {return;}
    let h = clamp((p.y-0.2)/3.8,0.0,1.0)+clamp((p.y-4.0)/6.0,0.0,1.0)
            + clamp((p.y-10.0)/8.0,0.0,1.0);
    let lo = min(floor(h),2.0);
    let start = uv + vec2<f32>(0.0, (3.0+lo)*ROW);
    let a = textureSampleLevel(visibility,sky_filter,start,0.0);
    let b = textureSampleLevel(visibility,sky_filter,start+vec2<f32>(0.0,1.0*ROW),0.0);
    let field = mix(a,b,h-lo);
    let facing = max(dot(n,sun.xyz),0.0);
    var shadow = 0.0;
    if sun.y>0.03 && sun.w>0.06 {
        let slope = sun.xz/(sun.y+0.11);
        let az = slope+(p.xz-slope*p.y)/505.0;
        let site = az*vec2<f32>(1.46,2.4)+winds.xy;
        var bank = projected_bank(site,winds.x);
        if winds.z>=2.0 {
            let penumbra = vec2<f32>(0.009,0.015)/max(0.25,sun.y);
            bank = 0.5*bank + 0.25*(projected_bank(site+penumbra,winds.x)+projected_bank(site-penumbra,winds.x));
        }
        let upper = scanned_layer(sun.xyz,p,winds.x);
        let layers = layer_opacity(bank,upper.w,sun.w,sun.y);
        shadow = (0.37*layers.x+0.35*layers.y)*(1.0-smoothstep(0.75,1.0,sun.w));
        let direct = shadow * facing * field.a;
        (*pbr).material.base_color = vec4<f32>((*pbr).material.base_color.rgb *
            (1.0-vec3<f32>(1.0,0.96,0.88)*direct), (*pbr).material.base_color.a);
        (*pbr).specular_occlusion *= 1.0-0.38*direct;
    }
    let m0 = textureSampleLevel(visibility,sky_filter,start+vec2<f32>(0.0,4.0*ROW),0.0);
    let m1 = textureSampleLevel(visibility,sky_filter,start+vec2<f32>(0.0,5.0*ROW),0.0);
    let direction = mix(m0,m1,h-lo).xyz*2.0-1.0;
    let incidence = clamp(1.0 + 1.15*dot(n,direction),0.18,2.15);
    let gain = incidence*(0.32-0.14*max(n.y,0.0)) * (1.0-smoothstep(18.0,28.0,p.y));
    let diffuse = (*pbr).material.base_color.rgb * (1.0-(*pbr).material.metallic);
    let bounced = diffuse*field.rgb*gain*(1.0-shadow)*winds.w;
    (*pbr).material.emissive += vec4<f32>(bounced,0.0);
}

// The coarsest level represents a 6 m footprint. Stop when the cone
// exits the volume or is opaque, whichever comes first. RGB is already
// premultiplied by coverage. These are world rays, independent of the view.
fn cone(p: vec3<f32>, d: vec3<f32>, diameter: f32) -> vec4<f32> {
    let ext = vec3<f32>(60.0,36.0,60.0);
    var travelled = 0.31;
    var light = vec4<f32>(0.0);
    for (var i=0; i<24; i++) {
        let tap = (p + d*travelled) / ext;
        if any(tap <= vec3<f32>(0.0)) || any(tap >= vec3<f32>(1.0)) { break; }
        // Keep a full resolution core under narrow specular lobes.
        let radius = clamp(travelled * diameter,0.375,6.0);
        let mip = log2(radius*(1.0/0.375));
        let sample = textureSampleLevel(radiance_grid,volume_filter,tap,mip);
        light += (1.0-light.a)*sample;
        if light.a>0.975 || travelled>21.0 { break; }
        travelled += radius*0.865;
    }
    return light;
}

fn return_light(pbr: ptr<function, PbrInput>) {
    let pos = (*pbr).world_position.xyz;
    let p = pos-grid_origin.xyz;
    let margin = min(p,vec3<f32>(60.0,36.0,60.0)-p);
    let fade = smoothstep(0.5,6.0,min(margin.x,margin.z))*smoothstep(0.1,2.1,margin.y);
    if fade<=0.0 {return;}
    let n = normalize((*pbr).world_normal);
    let origin = p+n*0.455;
    // Four cosine-weighted sectors. Construct a continuous basis on
    // vertical walls, retaining a stable frame for horizontal ground.
    let reference = select(vec3<f32>(0.0,1.0,0.0),vec3<f32>(0.0,0.0,1.0),abs(n.y)>0.925);
    let u = normalize(cross(n,reference));
    let v = cross(n,u);
    var hemi = cone(origin,normalize(n+u*0.94),0.887);
    hemi += cone(origin,normalize(n-u*0.94),0.887);
    hemi += cone(origin,normalize(n+v*0.94),0.887);
    hemi += cone(origin,normalize(n-v*0.94),0.887);
    hemi *= 0.25;
    let albedo = (*pbr).material.base_color.rgb;
    let diffuse = albedo*(1.0-(*pbr).material.metallic);
    var bounce = diffuse*hemi.rgb*0.91;
    let rough = (*pbr).material.perceptual_roughness;
    let gloss = 1.0-smoothstep(0.18,0.65,rough);
    if gloss>0.0 {
        let dir = reflect(-(*pbr).V,(*pbr).N);
        if dot(dir,n)>0.0 {
            // GGX slope scale is squared perceptual roughness. Trace a
            // narrower footprint for windows and wet clearcoat than brick.
            let footprint = clamp(0.117+1.72*rough*rough,0.117,0.83);
            let reflected = cone(origin,dir,footprint);
            let water = optics.x==4.0 || optics.x==5.0;
            let f0 = mix(vec3<f32>(select(0.041,0.0204,water)),albedo,(*pbr).material.metallic);
            let f = f0+(1.0-f0)*pow(1.0-clamp(dot((*pbr).V,(*pbr).N),0.0,1.0),5.0);
            // Replace part of the coarse horizon return only where a
            // resolved local reflection actually landed on geometry.
            let replacement = reflected.a * gloss * fade;
            (*pbr).material.emissive = vec4<f32>((*pbr).material.emissive.rgb*(1.0-0.57*replacement),(*pbr).material.emissive.a);
            bounce += reflected.rgb*f*(0.86*gloss);
            (*pbr).specular_occlusion *= 1.0-fade*reflected.a*(gloss*0.52);
        }
    }
    // A high local hit rate replaces some of the outdoor sky probe. Fade
    // the coarse transfer at the same time to avoid counting it twice.
    (*pbr).diffuse_occlusion *= 1.0-fade*hemi.a*0.77;
    let moved = (*pbr).material.emissive.rgb*(1.0-0.68*fade*hemi.a) + fade*bounce;
    (*pbr).material.emissive = vec4<f32>(moved,(*pbr).material.emissive.a);
}

// Integer lattice shared with photo/coatings.rs. Independent of screen
// coordinates and texture repetition, including on negative world axes.
fn wet_seed(cell: vec2<f32>) -> f32 {
    let key = bitcast<vec2<u32>>(vec2<i32>(cell));
    let v = key.x*0x9e3779b1u + key.y*0x86d516e5u;
    let a = (v ^ (v >> 15u))*0x45d9f3bu;
    return f32(a ^ (a >> 16u))*(1.0/4294967296.0);
}
fn froth_grain(p: vec2<f32>, span: f32) -> f32 {
    let cell = floor(p);
    let x = fract(p);
    let t = x*x*(3.0-2.0*x);
    let value = mix(mix(wet_seed(cell),wet_seed(cell+vec2<f32>(1.0,0.0)),t.x),
                    mix(wet_seed(cell+vec2<f32>(0.0,1.0)),wet_seed(cell+1.0),t.x),t.y);
    return mix(value,0.5,smoothstep(0.26,1.1,span));
}
fn liquid_ring(p: vec2<f32>, t: f32) -> vec2<f32> {
    let cell = floor(p);
    let seed = wet_seed(cell);
    let phase = fract(t + seed);
    let delta = fract(p)-vec2<f32>(seed,wet_seed(cell+vec2<f32>(7.0,-3.0)))*0.32-0.34;
    let r = length(delta);
    let front = r - phase * 0.32;
    let slope = sin(103.0*front) * (1.0-smoothstep(0.0,0.078,abs(front)));
    return delta / max(0.02, r) * slope * (1.0-phase) * smoothstep(0.0,0.2,phase);
}

// Wind-aligned collars and paired streaks at standing pile rows only.
fn aerated(p: vec3<f32>, t:f32, span: f32) -> f32 {
    let x = p.x - 119.8;
    if x < -1.6 || x > 87.0 || abs(p.z)>124.0 {return 0.0;}
    let along = tide.zw;
    let across = vec2<f32>(-along.y,along.x);
    let gust = tide.y;
    let frame = vec2<f32>(dot(p.xz,along),dot(p.xz,across));
    let q = frame - vec2<f32>(t*(0.095+0.32*gust),0.0);
    let stream = froth_grain(q*vec2<f32>(0.87,2.98),span*2.98);
    let broken = froth_grain(q*5.1+stream*0.83,span*5.1);
    let bubbles = froth_grain(q*vec2<f32>(10.8,18.2)+vec2<f32>(stream,broken)*1.7,span*18.2);
    let froth = 0.39*stream + 0.32*broken + 0.29*bubbles;
    var contact = 0.0;
    for(var j=0; j<4; j++){
        let h = berths[j];
        if h.w < 0.5 || x>h.w+2.0 || abs(p.z-h.x)>h.y+2.0 {continue;}
        let y = p.z-h.x-h.y*select(-1.0,1.0,p.z>=h.x);
        let row = clamp(round(x/h.z),0.0,floor(h.w/h.z+0.00001));
        let delta = vec2<f32>(x-row*h.z,y);
        let d = vec2<f32>(dot(delta,along),dot(delta,across));
        let fringe = 0.18*(broken-0.5);
        let collar = 1.0-smoothstep(0.24,0.60,length(d)+fringe);
        let side = abs(d.y+fringe)-(0.21+0.18*d.x);
        let eddy = (1.0-smoothstep(0.018,0.19+0.08*max(0.0,d.x),abs(side)))
            * smoothstep(0.0,0.32,d.x)*(1.0-smoothstep(0.33,1.79,d.x));
        contact = max(contact,max(collar,eddy*0.95));
    }
    let crest = p.y-tide.x + (stream-0.5)*0.085;
    let whitecap = smoothstep(0.058,0.159,crest) * smoothstep(0.19,0.88,gust);
    let strength = max(whitecap,contact * (0.39+0.61*gust));
    let lather=smoothstep(0.79,1.135,froth+0.52*strength);
    let holes = smoothstep(0.245,0.53,bubbles+0.23*(broken-0.5));
    return lather * strength * (0.19+0.81*holes) * (0.68+0.32*broken);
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
    if winds.z > 0.0 { exchange(p,n,pbr); }
    if family <= 0.0 {return;}
    var tint = (*pbr).material.base_color.rgb;
    var mirror = 0.0;
    let dist = distance(view.world_position, p);
    let detail = 1.0-smoothstep(12.0,55.0,dist);
    let soil_uv = clamp(site_uv(p-n*1.25),vec2<f32>(0.0,0.001),vec2<f32>(1.0,ROW-0.001));
    let site = textureSampleLevel(visibility,sky_filter,soil_uv+vec2<f32>(0.0,11.0*ROW),0.0);
    let wall = p.xz + vec2<f32>(p.y*0.679,p.y*0.837);
    let across = vec2<f32>(p.x+p.z,p.y);
    if family == 1.0 {
        let fleck = grain(wall*0.72) * 0.58 + grain(wall*2.17) * 0.27 + grain(wall*9.57)*0.15;
        let dust = (1.0-smoothstep(0.02,1.03+fleck, p.y))*(1.0-abs(n.y));
        let stain = grain(across*vec2<f32>(6.4,0.43))*0.6
                    + grain(across*vec2<f32>(24.1,1.44))*0.4;
        let streaks = smoothstep(0.53,0.86,stain)*(1.0-abs(n.y));
        // Capillary wetting just above a flooded footing. A patchy fringe
        // follows mortar pores rather than a horizontal stripe.
        let wicking = (1.0-smoothstep(0.16,0.54+site.g+0.44*stain,p.y))
                      * site.g*(1.0-abs(n.y));
        let damp = clamp(0.42*dust + 0.28*streaks + film*(0.32+0.30*stain)+0.71*wicking,0.0,1.0);
        tint *= mix(vec3<f32>(1.0),vec3<f32>(0.64,0.73,0.64),wicking);
        tint *= mix(vec3<f32>(1.0),vec3<f32>(0.53,0.49,0.41),damp) * (0.79+0.42*fleck);
        (*pbr).material.perceptual_roughness *= 1.0-film*(0.18+0.41*max(n.y,0.0))*fleck;
    } else if family == 2.0 {
        let q = mat2x2<f32>(0.8,0.6,-0.6,0.8) * p.xz;
        let wear = grain(q*0.72)*0.42 + grain(q*2.6)*0.29 + grain(q*7.5)*0.19 + grain(q*26.0)*0.10;
        let grit = grain(q*84.4);
        let pond = textureSampleLevel(visibility,sky_filter,clamp(site_uv(p),vec2<f32>(0.0,0.001),vec2<f32>(1.0,ROW-0.001))+vec2<f32>(0.0,1.0*ROW),0.0).b;
        let wet = max(film*(0.87+0.13*openness), max(pond*0.87,site.r*0.39));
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
        let path = across * vec2<f32>(11.0,1.63);
        let descent = t*(0.22+0.47*hash(vec2<f32>(floor(path.x),1.0)));
        let bead = fract(path + vec2<f32>(0.0,descent))-0.5;
        let bead_size = length(bead*vec2<f32>(1.0,2.4));
        let drops = smoothstep(0.47,0.91,clean)*film
            + (1.0-smoothstep(0.02,0.095,bead_size))*rain;
        let warp = (bend*0.037 + vec2<f32>(drops*0.054,0.0))*detail;
        (*pbr).N = normalize((*pbr).N+vec3<f32>(warp.x,warp.y,-warp.x));
        (*pbr).material.perceptual_roughness += (0.094*clean+0.10*drops)*detail;
        tint *= (0.82+0.29*clean);
        mirror = 0.83;
    } else if family == 4.0 || family == 5.0 {
        let sea = family==4.0;
        mirror = select(0.91,0.43,sea);
        let cosine = max(0.045,dot(n,(*pbr).V));
        let diameter = 2.0*dist/(abs(view.clip_from_view[1][1])*view.viewport.w);
        let span = diameter/sqrt(cosine);
        var swell = vec3<f32>(0.0);
        if sea {
            swell = harbour(p.xz,diameter,(*pbr).V.xz/cosine,n,t);
        }
        var offset = swell.xy;
        if rain>0.0 && span<0.034 {
            let gain = 1.0-smoothstep(0.006,0.034,span);
            offset += (liquid_ring(p.xz*1.8,t*1.8)+liquid_ring(p.xz*2.47+0.3,t*1.41))*(0.14*rain*gain);
        }
        (*pbr).N = normalize(n+vec3<f32>(offset.x,0.0,offset.y));
        let gloss = select(0.074,0.112,sea)+0.05*rain;
        (*pbr).material.perceptual_roughness = sqrt(sqrt(gloss*gloss*gloss*gloss + 0.48*swell.z));
        if sea {
            let foam = aerated(p,t,span);
            tint = mix(tint*vec3<f32>(0.49,0.54,0.55),vec3<f32>(0.63,0.68,0.65),foam);
            (*pbr).material.perceptual_roughness += foam*0.56;
            mirror *= 1.0-foam;
        }
    } else if family == 6.0 {
        let variation = grain(wall*1.73);
        let cluster = grain(wall*13.1);
        // Water and intercepted snow are stores in the underlying site.
        // Cutout opacity still comes from the individual leaf silhouette.
        let loaded = site.a * smoothstep(0.03,0.62,n.y+variation-0.37);
        let crown = smoothstep(0.65,2.8,p.y);
        tint *= 1.0 - 0.23*site.b*crown;
        (*pbr).material.perceptual_roughness *= 1.0 - 0.54*site.b*crown;
        tint *= 1.0+(cluster-0.50)*1.16*detail;
        tint *= mix(vec3<f32>(0.72,0.81,0.92),vec3<f32>(1.36,1.12,0.84),variation);
        tint = mix(tint,vec3<f32>(0.66,0.72,0.78)*(0.81+0.21*variation),loaded*crown);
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
    } else if family == 10.0 {
        let film_depth = textureSampleLevel(visibility,sky_filter,soil_uv+vec2<f32>(0.0,ROW),0.0).b;
        let saturation = clamp(film_depth*0.67+site.r*0.56+film*0.32+0.13*(grain(p.xz*1.34)-0.5),0.0,1.0);
        (*pbr).material.perceptual_roughness = mix((*pbr).material.perceptual_roughness,0.21,saturation);
        (*pbr).N = normalize(mix((*pbr).N,n,0.31*saturation));
        tint *= 1.0-0.34*saturation;
        mirror = 0.19*saturation;
    } else if family == 11.0 {
        let glaze = site.r*grain(wall*1.8);
        tint *= 1.0-0.087*glaze;
        (*pbr).material.perceptual_roughness *= 1.0-0.22*glaze;
    } else if family == 9.0 {
        tint *= 1.0-film*0.28;
        (*pbr).material.perceptual_roughness *= 1.0-film*0.27;
    }
    if mirror>0.055 && detail>0.0 {
        let dir = reflect(-(*pbr).V, (*pbr).N);
        let f0 = select(0.043,0.0204,family==5.0 || family==4.0);
        let fresnel = f0+(1.0-f0)*pow(1.0-clamp(dot((*pbr).V,(*pbr).N),0.0,1.0),5.0);
        let weight = detail * mirror * select(incident.a,0.93,family==3.0 && (*pbr).material.base_color.a<0.999);
        (*pbr).specular_occlusion *= 1.0-0.66*weight;
        (*pbr).material.emissive = (*pbr).material.emissive + vec4<f32>(local_reflection(p,dir)*(weight*fresnel),0.0);
    }
    (*pbr).material.base_color = vec4<f32>(tint,(*pbr).material.base_color.a);
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) front: bool) -> FragmentOutput {
    var surface = pbr_input_from_standard_material(in, front);
    surface.material.base_color = alpha_discard(surface.material.flags, surface.material.alpha_cutoff, surface.material.base_color);
    let lit = (surface.material.flags & STANDARD_MATERIAL_FLAGS_UNLIT_BIT) == 0u;
    if lit {
        respond(&surface);
        if grid_origin.w>0.5 { return_light(&surface); }
    }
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
