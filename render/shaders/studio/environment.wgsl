// Passes that prepare the sky once. Used with view.wgsl, whose uniform they do not read.

struct Face {
    // Number of the side, roughness, size of the source, number of samples.
    settings: vec4f,
}

@group(0) @binding(1) var<uniform> face: Face;
@group(0) @binding(2) var panorama: texture_2d<f32>;
@group(0) @binding(3) var source: texture_cube<f32>;
@group(0) @binding(4) var source_sampler: sampler;

fn face_direction(uv: vec2f) -> vec3f {
    let p = uv * 2.0 - 1.0;
    switch u32(face.settings.x + 0.5) {
        case 0u: {
            return normalize(vec3f(1.0, -p.y, -p.x));
        }
        case 1u: {
            return normalize(vec3f(-1.0, -p.y, p.x));
        }
        case 2u: {
            return normalize(vec3f(p.x, 1.0, p.y));
        }
        case 3u: {
            return normalize(vec3f(p.x, -1.0, -p.y));
        }
        case 4u: {
            return normalize(vec3f(p.x, -p.y, 1.0));
        }
        default: {
            return normalize(vec3f(-p.x, -p.y, -1.0));
        }
    }
}

@fragment
fn fs_panorama(in: Screen) -> @location(0) vec4f {
    let d = face_direction(in.uv);
    let texel = 1.0 / face.settings.z;
    let side = normalize(cross(d, select(vec3f(0.0, 1.0, 0.0), vec3f(1.0, 0.0, 0.0), abs(d.y) > 0.9)));
    let top = cross(side, d);
    var sum = vec3f(0.0);
    for (var i = 0u; i < 16u; i++) {
        let offset = (vec2f(f32(i & 3u), f32(i >> 2u)) - 1.5) * 0.5 * texel;
        let ray = normalize(d + side * offset.x + top * offset.y);
        let uv = vec2f(0.5 + atan2(ray.x, -ray.z) / (2.0 * PI), acos(clamp(ray.y, -1.0, 1.0)) / PI);
        sum += textureSampleLevel(panorama, source_sampler, uv, 0.0).rgb;
    }
    return vec4f(sum / 16.0, 1.0);
}

@fragment
fn fs_copy_cube(in: Screen) -> @location(0) vec4f {
    return textureSampleLevel(source, source_sampler, face_direction(in.uv), 0.0);
}

fn hammersley(index: u32, count: f32) -> vec2f {
    var bits = index;
    bits = (bits << 16u) | (bits >> 16u);
    bits = ((bits & 0x55555555u) << 1u) | ((bits & 0xAAAAAAAAu) >> 1u);
    bits = ((bits & 0x33333333u) << 2u) | ((bits & 0xCCCCCCCCu) >> 2u);
    bits = ((bits & 0x0F0F0F0Fu) << 4u) | ((bits & 0xF0F0F0F0u) >> 4u);
    bits = ((bits & 0x00FF00FFu) << 8u) | ((bits & 0xFF00FF00u) >> 8u);
    return vec2f((f32(index) + 0.5) / count, f32(bits) * 2.3283064365386963e-10);
}

fn facet(sample_point: vec2f, alpha: f32) -> vec3f {
    let around = 2.0 * PI * sample_point.x;
    let cosine = sqrt((1.0 - sample_point.y) / (1.0 + (alpha * alpha - 1.0) * sample_point.y));
    let sine = sqrt(max(1.0 - cosine * cosine, 0.0));
    return vec3f(sine * cos(around), sine * sin(around), cosine);
}

// Karis, "Real Shading in Unreal Engine 4", with coarser levels for unlikely samples: Křivánek and
// Colbert, "Real-time Shading with Filtered Importance Sampling".
@fragment
fn fs_reflections(in: Screen) -> @location(0) vec4f {
    let n = face_direction(in.uv);
    let side = normalize(cross(select(vec3f(0.0, 0.0, 1.0), vec3f(1.0, 0.0, 0.0), abs(n.z) > 0.9), n));
    let top = cross(n, side);
    let alpha = face.settings.y * face.settings.y;
    let count = face.settings.w;
    let texel = 4.0 * PI / (6.0 * face.settings.z * face.settings.z);
    var sum = vec3f(0.0);
    var weights = 0.0;
    for (var i = 0u; i < u32(count); i++) {
        let h = facet(hammersley(i, count), alpha);
        let n_l = 2.0 * h.z * h.z - 1.0;
        if n_l <= 0.0 {
            continue;
        }
        let l = vec3f(2.0 * h.z * h.xy, n_l);
        let d = (h.z * alpha * alpha - h.z) * h.z + 1.0;
        let likely = alpha * alpha / (PI * d * d) * 0.25;
        let level = max(0.5 * log2(1.0 / (count * likely * texel)) + 1.0, 0.0);
        let ray = side * l.x + top * l.y + n * l.z;
        sum += textureSampleLevel(source, source_sampler, ray, level).rgb * n_l;
        weights += n_l;
    }
    return vec4f(sum / max(weights, 1e-6), 1.0);
}

// Share of the light that a surface sends back: scale and offset for its color at normal incidence.
@fragment
fn fs_brdf_table(in: Screen) -> @location(0) vec4f {
    let n_v = max(in.uv.x, 1e-3);
    let alpha = max(in.uv.y * in.uv.y, 1e-4);
    let a2 = alpha * alpha;
    let v = vec3f(sqrt(1.0 - n_v * n_v), 0.0, n_v);
    var sum = vec2f(0.0);
    for (var i = 0u; i < 256u; i++) {
        let h = facet(hammersley(i, 256.0), alpha);
        let v_h = max(dot(v, h), 0.0);
        let n_l = 2.0 * v_h * h.z - v.z;
        if n_l <= 0.0 {
            continue;
        }
        let masking = n_l * sqrt(n_v * n_v * (1.0 - a2) + a2) + n_v * sqrt(n_l * n_l * (1.0 - a2) + a2);
        let weight = 2.0 * n_l * v_h / (h.z * masking);
        let edge = pow(1.0 - v_h, 5.0);
        sum += vec2f(1.0 - edge, edge) * weight;
    }
    return vec4f(sum / 256.0, 0.0, 1.0);
}

// Halves a texture for its next level.
@fragment
fn fs_halve(in: Screen) -> @location(0) vec4f {
    return textureSampleLevel(panorama, source_sampler, in.uv, 0.0);
}
