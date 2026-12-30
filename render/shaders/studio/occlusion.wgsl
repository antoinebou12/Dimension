// Ambient occlusion from the horizon: Jimenez et al., "Practical Realtime Strategies for Accurate
// Indirect Occlusion", with the falloff of Intel's XeGTAO.

@group(0) @binding(1) var geometry_map: texture_2d<f32>;
@group(0) @binding(2) var open_map: texture_2d<f32>;

const SLICES: i32 = 3;
const STEPS: i32 = 4;

struct Spot {
    place: vec3f,
    normal: vec3f,
    depth: f32,
}

fn spot_at(pixel: vec2i) -> Spot {
    let last = vec2i(textureDimensions(geometry_map)) - 1;
    let at = clamp(pixel, vec2i(0), last);
    let texel = textureLoad(geometry_map, at, 0);
    let depth = texel.z + texel.w;
    return Spot(place_in_view(vec2f(at) + 0.5, depth), decode_normal(texel.xy), depth);
}

fn reach_in_world() -> f32 {
    return clamp(0.12 * view.forward.w, 0.01, 2.0);
}

fn horizon(origin: vec3f, to_eye: vec3f, pixel: vec2i, low: f32, reach: f32) -> f32 {
    let there = spot_at(pixel);
    let gap = there.place - origin;
    let size = max(length(gap), 1e-6);
    let weight = clamp((reach - size) / (0.6 * reach), 0.0, 1.0);
    return mix(low, dot(gap / size, to_eye), weight);
}

@fragment
fn fs_occlusion(in: Screen) -> @location(0) vec4f {
    let pixel = vec2i(in.position.xy) * 2;
    let here = spot_at(pixel);
    if here.depth > 0.9 * FAR_AWAY {
        return vec4f(1.0);
    }
    var to_eye = vec3f(0.0, 0.0, 1.0);
    var pixels = view.size.y / (2.0 * view.lens.y);
    if !is_flat_view() {
        to_eye = normalize(-here.place);
        pixels /= here.depth;
    }
    let reach = reach_in_world();
    let reach_pixels = min(reach * pixels, 0.2 * view.size.y);
    if reach_pixels < 2.0 {
        return vec4f(1.0);
    }
    let turn = gradient_noise(in.position.xy);
    let shift = fract(turn * 7.31 + 0.37);
    var open = 0.0;
    for (var i = 0; i < SLICES; i++) {
        let angle = (f32(i) + turn) * PI / f32(SLICES);
        let along = vec2f(cos(angle), sin(angle));
        let ray = vec3f(along, 0.0);
        let flat_ray = ray - to_eye * dot(ray, to_eye);
        let axis = normalize(cross(flat_ray, to_eye));
        let bent = here.normal - axis * dot(here.normal, axis);
        let size = max(length(bent), 1e-5);
        let tilt = sign(dot(flat_ray, bent)) * acos(clamp(dot(bent, to_eye) / size, 0.0, 1.0));
        let low_ahead = cos(tilt + 0.5 * PI);
        let low_behind = cos(tilt - 0.5 * PI);
        var ahead = low_ahead;
        var behind = low_behind;
        for (var j = 0; j < STEPS; j++) {
            let part = (f32(j) + shift) / f32(STEPS);
            let offset = along * vec2f(1.0, -1.0) * (part * part * reach_pixels + 1.5);
            let whole = vec2i(round(offset));
            ahead = max(ahead, horizon(here.place, to_eye, pixel + whole, low_ahead, reach));
            behind = max(behind, horizon(here.place, to_eye, pixel - whole, low_behind, reach));
        }
        let a = -acos(clamp(behind, -1.0, 1.0));
        let b = acos(clamp(ahead, -1.0, 1.0));
        let base = cos(tilt);
        let slope = sin(tilt);
        open += size * 0.25
            * (2.0 * base + 2.0 * (a + b) * slope - cos(2.0 * a - tilt) - cos(2.0 * b - tilt));
    }
    return vec4f(clamp(open / f32(SLICES), 0.0, 1.0));
}

// Blur that stays on the same plane.
fn blurred(in: Screen, step: vec2i) -> vec4f {
    let pixel = vec2i(in.position.xy);
    let here = spot_at(pixel * 2);
    if here.depth > 0.9 * FAR_AWAY {
        return vec4f(1.0);
    }
    let last = vec2i(textureDimensions(open_map)) - 1;
    var sum = 0.0;
    var weights = 0.0;
    for (var i = -3; i <= 3; i++) {
        let at = clamp(pixel + step * i, vec2i(0), last);
        let there = spot_at(at * 2);
        let off = abs(dot(there.place - here.place, here.normal)) / (0.05 * reach_in_world());
        let weight = exp(-0.12 * f32(i * i) - off * off);
        sum += textureLoad(open_map, at, 0).r * weight;
        weights += weight;
    }
    return vec4f(sum / weights);
}

@fragment
fn fs_blur_across(in: Screen) -> @location(0) vec4f {
    return blurred(in, vec2i(1, 0));
}

@fragment
fn fs_blur_down(in: Screen) -> @location(0) vec4f {
    return blurred(in, vec2i(0, 1));
}
