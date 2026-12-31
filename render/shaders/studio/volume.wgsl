// Clouds and fog in a box, by walking along the ray through noise: Schneider and Vos, "The Real-time
// Volumetric Cloudscapes of Horizon Zero Dawn", 2015.

struct Volume {
    // Middle, and 1 for a cloud with a shape or 0 for fog that fills the box.
    center: vec4f,
    // Directions of the box, each with half of its length.
    x: vec4f,
    y: vec4f,
    z: vec4f,
    // Color, and the light that is lost per meter.
    color: vec4f,
    // Repeats of the noise per meter, share of the box that is filled, softness of the border, steps.
    noise: vec4f,
    // How far the wind has moved the noise, and how much more light goes on than back.
    drift: vec4f,
}

@group(1) @binding(0) var<uniform> volume: Volume;
@group(1) @binding(1) var cloud_noise: texture_3d<f32>;
@group(1) @binding(2) var cloud_sampler: sampler;

struct Side {
    @builtin(position) position: vec4f,
    @location(0) world: vec3f,
}

@vertex
fn vs_volume(@builtin(vertex_index) index: u32) -> Side {
    // Two triangles per side of the box, counterclockwise from outside.
    let side = index / 6u;
    let corner = vec2f(f32((0x1Au >> (index % 6u)) & 1u), f32((0x34u >> (index % 6u)) & 1u)) * 2.0 - 1.0;
    let sign = select(-1.0, 1.0, (side & 1u) == 1u);
    var p = vec3f(sign, corner.x, corner.y * sign);
    if side >= 4u {
        p = p.yzx;
    } else if side >= 2u {
        p = p.zxy;
    }
    let world = volume.center.xyz + volume.x.xyz * (volume.x.w * p.x)
        + volume.y.xyz * (volume.y.w * p.y) + volume.z.xyz * (volume.z.w * p.z);
    return Side(view.view_projection * vec4f(world, 1.0), world);
}

// From -1 to 1 inside of the box.
fn in_box(world: vec3f) -> vec3f {
    let d = world - volume.center.xyz;
    return vec3f(dot(d, volume.x.xyz) / volume.x.w, dot(d, volume.y.xyz) / volume.y.w,
        dot(d, volume.z.xyz) / volume.z.w);
}

fn noise_at(p: vec3f) -> f32 {
    return textureSampleLevel(cloud_noise, cloud_sampler, p, 0.0).r;
}

fn density_at(world: vec3f, fine: bool) -> f32 {
    let p = in_box(world);
    let a = abs(p);
    if max(a.x, max(a.y, a.z)) >= 1.0 {
        return 0.0;
    }
    let place = (world - volume.center.xyz) * volume.noise.x + volume.drift.xyz;
    let large = noise_at(place);
    let cover = volume.noise.y;
    let soft = max(volume.noise.z, 0.02);
    if volume.center.w > 0.5 {
        // A heap with a flat base.
        let round = 1.0 - length(vec3f(p.x, max(p.y * 0.62 + 0.38, -p.y * 1.6 - 0.3), p.z));
        let shape = clamp(round / (0.25 + 0.75 * soft), 0.0, 1.0);
        var value = clamp((large - 1.0 + 1.25 * cover * shape * (1.0 + shape)) * 3.0, 0.0, 1.0);
        if fine && value > 0.0 {
            let small = noise_at(place.zxy * 3.7 + volume.drift.yzx);
            value = clamp(value - 0.55 * (1.0 - small) * (1.0 - 0.75 * value), 0.0, 1.0);
        }
        return value;
    }
    let borders = smoothstep(vec3f(0.0), vec3f(soft), 1.0 - a);
    var value = clamp((large - 1.0 + cover) / max(cover, 0.05) * 1.6, 0.0, 1.0);
    value = mix(value, 1.0, smoothstep(0.7, 1.0, cover));
    if fine {
        value *= 0.7 + 0.6 * noise_at(place * 2.9 + 0.31);
    }
    return value * borders.x * borders.y * borders.z;
}

// Whether something of the scene is between a place and a lamp with shadows, with a single look.
fn open_to(tile: i32, world: vec3f) -> f32 {
    if scene.shadow_sources[tile].w < 0.5 {
        return 1.0;
    }
    let clip = scene.shadow_matrices[tile] * vec4f(world, 1.0);
    let place = clip.xyz / max(clip.w, 1e-6);
    if clip.w <= 0.0 || max(abs(place.x), abs(place.y)) >= 0.99 {
        return 1.0;
    }
    let area = scene.shadow_tiles[tile];
    let uv = area.xy + (place.xy * vec2f(0.5, -0.5) + 0.5) * area.zw;
    return textureSampleCompareLevel(
        shadow_atlas, shadow_sampler, uv, clamp(place.z + 1e-4, 0.0, 1.0));
}

// Henyey and Greenstein, 1941.
fn forward_share(g: f32, cosine: f32) -> f32 {
    return (1.0 - g * g) / (4.0 * PI * pow(max(1.0 + g * g - 2.0 * g * cosine, 1e-3), 1.5));
}

fn lobe(g: f32, cosine: f32) -> f32 {
    return 0.75 * forward_share(g, cosine) + 0.25 * forward_share(-0.3 * g, cosine);
}

@fragment
fn fs_volume(side: Side) -> Painted {
    let ray = away_from_eye(side.world);
    var start = view.eye.xyz;
    if is_flat_view() {
        start = side.world - ray * dot(side.world - view.eye.xyz, ray);
    }
    let from_box = in_box(start);
    let along = vec3f(dot(ray, volume.x.xyz) / volume.x.w, dot(ray, volume.y.xyz) / volume.y.w,
        dot(ray, volume.z.xyz) / volume.z.w);
    let slope = 1.0 / select(along, vec3f(1e-6), abs(along) < vec3f(1e-6));
    let one = (-1.0 - from_box) * slope;
    let two = (1.0 - from_box) * slope;
    let enter = max(max(min(one.x, two.x), max(min(one.y, two.y), min(one.z, two.z))), view.lens.z);
    var leave = min(max(one.x, two.x), min(max(one.y, two.y), max(one.z, two.z)));
    let texel = textureLoad(geometry, vec2i(side.position.xy), 0);
    leave = min(leave, (texel.z + texel.w) / max(dot(ray, view.forward.xyz), 1e-3));
    if leave <= enter {
        discard;
    }

    let steps = clamp(volume.noise.w, 8.0, 128.0);
    let size = (leave - enter) / steps;
    let count = min(light_count(), 4);
    let above = sky_light(vec3f(0.0, 1.0, 0.0));
    let below = sky_light(vec3f(0.0, -1.0, 0.0));
    // The strongest lamp of the sky stands in for a missing sun.
    let key = scene.key.rgb * PI * scene.key.w;
    let depth = 0.35 * min(volume.x.w, min(volume.y.w, volume.z.w));
    let g = volume.drift.w;

    var light = vec3f(0.0);
    var left = 1.0;
    var t = enter + size * gradient_noise(side.position.xy);
    for (var i = 0.0; i < steps && left > 0.01; i += 1.0) {
        let p = start + ray * t;
        t += size;
        let density = density_at(p, true) * volume.color.w;
        if density <= 1e-4 {
            continue;
        }
        let height = clamp(in_box(p).y * 0.5 + 0.5, 0.0, 1.0);
        var here = mix(below, above, 0.3 + 0.7 * height) * mix(0.35, 1.0, height);
        let shadows = vec3f(open_to(1, p), open_to(2, p), open_to(3, p));
        for (var k = 0; k <= count; k++) {
            var lamp = Incoming(scene.shadow_sources[1].xyz, key * shadows.x);
            if k < count {
                lamp = incoming(k, p, shadows);
            }
            if strongest(lamp.color) <= 1e-5 {
                continue;
            }
            // How much of the volume is between here and the lamp.
            var inside = 0.0;
            var before = 0.0;
            for (var j = 1.0; j < 4.5; j += 1.0) {
                let away = depth * j * j / 9.0;
                inside += density_at(p + lamp.direction * (0.5 * (away + before)), false)
                    * (away - before);
                before = away;
            }
            inside *= volume.color.w;
            let cosine = dot(ray, lamp.direction);
            here += lamp.color * (lobe(g, cosine) * exp(-inside)
                + 0.6 * lobe(0.5 * g, cosine) * exp(-0.35 * inside)
                + 0.4 * lobe(0.25 * g, cosine) * exp(-0.1 * inside)) * 1.6;
        }
        let through = exp(-density * size);
        light += here * volume.color.rgb * (left * (1.0 - through));
        left *= through;
    }
    let opacity = 1.0 - left;
    return Painted(vec4f(finite(light), opacity), vec4f(opacity, 0.0, 0.0, opacity));
}
