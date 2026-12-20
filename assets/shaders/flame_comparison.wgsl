// Blender由来のフリップブック、RGBパックドテクスチャ、密度ボリュームを比較する。
// params = (time, method[0=flipbook,1=packed,2=volume], columns, rows)

#import bevy_pbr::{
    mesh_functions,
    forward_io::{Vertex, VertexOutput, FragmentOutput},
    view_transformations::position_world_to_clip,
}

@group(#{MATERIAL_BIND_GROUP}) @binding(0) var<uniform> flame_params: vec4<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(1) var flame_tex: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(2) var flame_sampler: sampler;

const FLIPBOOK_FRAMES: f32 = 64.0;
const FLIPBOOK_FPS: f32 = 18.0;
const VOLUME_SIZE: f32 = 32.0;
const VOLUME_COLUMNS: f32 = 8.0;
const VOLUME_ROWS: f32 = 4.0;

@vertex
fn vertex(in: Vertex) -> VertexOutput {
    var out: VertexOutput;
    let world_from_local = mesh_functions::get_world_from_local(in.instance_index);
    out.world_position = mesh_functions::mesh_position_local_to_world(
        world_from_local, vec4<f32>(in.position, 1.0));
    out.position = position_world_to_clip(out.world_position.xyz);
    out.uv = in.uv;
    return out;
}

fn flame_ramp(temperature: f32) -> vec3<f32> {
    let dark = vec3<f32>(0.30, 0.008, 0.001);
    let orange = vec3<f32>(1.0, 0.12, 0.008);
    let hot = vec3<f32>(1.2, 0.75, 0.25);
    if temperature < 0.58 {
        return mix(dark, orange, smoothstep(0.0, 0.58, temperature));
    }
    return mix(orange, hot, smoothstep(0.58, 1.0, temperature));
}

fn sample_volume(uv: vec2<f32>, depth: f32) -> vec2<f32> {
    let slice = min(VOLUME_SIZE - 1.0, floor(depth * VOLUME_SIZE));
    let tile = vec2<f32>(
        slice - floor(slice / VOLUME_COLUMNS) * VOLUME_COLUMNS,
        floor(slice / VOLUME_COLUMNS),
    );
    let cell_uv = clamp(uv, vec2<f32>(0.5 / VOLUME_SIZE), vec2<f32>(1.0 - 0.5 / VOLUME_SIZE));
    let atlas_uv = (tile + vec2<f32>(cell_uv.x, 1.0 - cell_uv.y))
        / vec2<f32>(VOLUME_COLUMNS, VOLUME_ROWS);
    let sample = textureSampleLevel(flame_tex, flame_sampler, atlas_uv, 0.0);
    return sample.rg;
}

@fragment
fn fragment(in: VertexOutput) -> FragmentOutput {
    var color = vec3<f32>(0.0);
    var alpha = 0.0;
    let uv = in.uv;

    if flame_params.y < 0.5 {
        let raw_frame = floor(flame_params.x * FLIPBOOK_FPS);
        let frame = raw_frame - floor(raw_frame / FLIPBOOK_FRAMES) * FLIPBOOK_FRAMES;
        let columns = max(flame_params.z, 1.0);
        let rows = max(flame_params.w, 1.0);
        let tile = vec2<f32>(
            frame - floor(frame / columns) * columns,
            floor(frame / columns),
        );
        let local_uv = clamp(uv, vec2<f32>(1.0 / 128.0), vec2<f32>(127.0 / 128.0));
        let atlas_uv = (tile + vec2<f32>(local_uv.x, 1.0 - local_uv.y)) / vec2<f32>(columns, rows);
        let sample = textureSampleLevel(flame_tex, flame_sampler, atlas_uv, 0.0);
        alpha = clamp(sample.a * 2.2, 0.0, 0.92);
        color = sample.rgb * vec3<f32>(2.0, 1.8, 1.6);
    } else if flame_params.y < 1.5 {
        let drift = vec2<f32>(sin(flame_params.x * 0.9), -flame_params.x * 0.22);
        let packed_uv = clamp(uv * vec2<f32>(1.0, 1.15) + drift, vec2<f32>(0.01), vec2<f32>(0.99));
        let sample = textureSampleLevel(flame_tex, flame_sampler, packed_uv, 0.0);
        let density = clamp(sample.r * 1.5, 0.0, 1.0);
        let temperature = clamp(sample.g * 1.4 + density * 0.16, 0.0, 1.0);
        let smoke = clamp(sample.b, 0.0, 1.0);
        color = flame_ramp(temperature) * (0.65 + temperature * 1.2);
        alpha = clamp(density * 0.82 + smoke * 0.18, 0.0, 0.9);
    } else {
        let drift = vec2<f32>(sin(flame_params.x * 0.5), cos(flame_params.x * 0.4)) * 0.025;
        let ray_uv = clamp(uv + drift, vec2<f32>(0.015), vec2<f32>(0.985));
        var transmittance = 1.0;
        for (var step = 0.0; step < VOLUME_SIZE; step += 1.0) {
            let depth = (step + 0.5) / VOLUME_SIZE;
            let sample = sample_volume(ray_uv, depth);
            let density = clamp(sample.x * 0.12, 0.0, 0.28);
            let contribution = transmittance * density;
            color += flame_ramp(clamp(sample.y * 1.3, 0.0, 1.0)) * contribution * 3.0;
            transmittance *= 1.0 - density;
        }
        alpha = 1.0 - transmittance;
    }

    var out: FragmentOutput;
    out.color = vec4<f32>(color, alpha);
    return out;
}
