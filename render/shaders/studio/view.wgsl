const PI: f32 = 3.14159265359;
const FAR_AWAY: f32 = 60000.0;

struct View {
    view_projection: mat4x4f,
    to_view: mat4x4f,
    // Place of the eye, and 1 without perspective.
    eye: vec4f,
    // Direction of view, and the distance to the target.
    forward: vec4f,
    // The other two directions, with the pixels of the screen per CSS pixel, and the borders of things
    // that have no shading of their own.
    right: vec4f,
    up: vec4f,
    // Width, height, 1 / width, 1 / height.
    size: vec4f,
    // Half width and half height at distance 1, nearest and farthest distance.
    lens: vec4f,
}

@group(0) @binding(0) var<uniform> view: View;

fn is_flat_view() -> bool {
    return view.eye.w > 0.5;
}

fn away_from_eye(world: vec3f) -> vec3f {
    if is_flat_view() {
        return view.forward.xyz;
    }
    return normalize(world - view.eye.xyz);
}

fn distance_along_view(world: vec3f) -> f32 {
    return dot(world - view.eye.xyz, view.forward.xyz);
}

// Moves a point towards the eye without a change of its place in the picture.
fn pulled(world: vec3f, share: f32) -> vec3f {
    if is_flat_view() {
        return world - view.forward.xyz * share * view.lens.y * 2.0;
    }
    return mix(world, view.eye.xyz, share);
}

// Place in the space of the eye, from the distance along the view.
fn place_in_view(pixel: vec2f, depth: f32) -> vec3f {
    let screen = (pixel * view.size.zw * 2.0 - 1.0) * vec2f(1.0, -1.0) * view.lens.xy;
    if is_flat_view() {
        return vec3f(screen, -depth);
    }
    return vec3f(screen * depth, -depth);
}

// Octahedral normals: Cigolle et al., "Survey of Efficient Representations for Unit Vectors".
fn encode_normal(n: vec3f) -> vec2f {
    let p = n.xy / (abs(n.x) + abs(n.y) + abs(n.z));
    if n.z >= 0.0 {
        return p;
    }
    return (1.0 - abs(p.yx)) * select(vec2f(-1.0), vec2f(1.0), p >= vec2f(0.0));
}

// The first number of a normal in the map also says which border the surface gets: 0 none, 1 dark,
// 2 white.
fn border_of(e: vec2f) -> f32 {
    return round(e.x * 0.25);
}

fn decode_normal(packed: vec2f) -> vec3f {
    let e = vec2f(packed.x - 4.0 * border_of(packed), packed.y);
    let z = 1.0 - abs(e.x) - abs(e.y);
    let fold = max(-z, 0.0);
    return normalize(vec3f(e + select(vec2f(fold), vec2f(-fold), e >= vec2f(0.0)), z));
}

// A distance in two half floats, because one is too coarse.
fn split_depth(depth: f32) -> vec2f {
    let coarse = unpack2x16float(pack2x16float(vec2f(depth, 0.0))).x;
    return vec2f(coarse, depth - coarse);
}

// Normal and distance in four half floats.
fn pack_geometry(world: vec3f, normal: vec3f, border: f32) -> vec4f {
    let depth = split_depth(min(distance_along_view(world), FAR_AWAY));
    let n = normalize((view.to_view * vec4f(normal, 0.0)).xyz);
    return vec4f(encode_normal(n) + vec2f(4.0 * border, 0.0), depth);
}

// Toon, the technical one, hatching, ink and halftone get dark borders, and the blueprint white ones.
fn border_for(shading: u32) -> f32 {
    if shading == 19u {
        return 2.0;
    }
    return select(0.0, 1.0, shading == 3u || (shading >= 14u && shading <= 17u));
}

// Jimenez, "Next Generation Post Processing in Call of Duty: Advanced Warfare".
fn gradient_noise(pixel: vec2f) -> f32 {
    return fract(52.9829189 * fract(dot(floor(pixel), vec2f(0.06711056, 0.00583715))));
}

fn to_srgb(c: vec3f) -> vec3f {
    let v = clamp(c, vec3f(0.0), vec3f(1.0));
    return select(1.055 * pow(v, vec3f(1.0 / 2.4)) - 0.055, v * 12.92, v <= vec3f(0.0031308));
}

fn to_linear(c: vec3f) -> vec3f {
    return select(pow((c + 0.055) / 1.055, vec3f(2.4)), c / 12.92, c <= vec3f(0.04045));
}

struct Screen {
    @builtin(position) position: vec4f,
    @location(0) uv: vec2f,
}

@vertex
fn vs_screen(@builtin(vertex_index) index: u32) -> Screen {
    let uv = vec2f(f32((index << 1u) & 2u), f32(index & 2u));
    return Screen(vec4f(uv * vec2f(2.0, -2.0) + vec2f(-1.0, 1.0), 0.0, 1.0), uv);
}
