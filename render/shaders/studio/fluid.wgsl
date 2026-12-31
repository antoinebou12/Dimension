// The surface of a liquid made of particles, in the space of the picture: van der Laan, Green and
// Sainz, "Screen Space Fluid Rendering with Curvature Flow", 2009.

// Distance along the view in two half floats, foam, and the radius of a particle, or 0 for nothing.
@group(0) @binding(1) var front_map: texture_2d<f32>;

struct Front {
    @location(0) surface: vec4f,
    @builtin(frag_depth) depth: f32,
}

@fragment
fn fs_fluid_front(b: Ball) -> Front {
    let hit = hit_ball(b);
    if hit.off > 1.0 {
        discard;
    }
    let depth = split_depth(distance_along_view(hit.world));
    return Front(vec4f(depth, b.color.a, b.radius), depth_of(hit.world));
}

// What the way of a ray through the liquid takes from red, green and blue, and its length. The sum
// over all particles is the way through all of them.
@fragment
fn fs_fluid_inside(b: Ball) -> @location(0) vec4f {
    let hit = hit_ball(b);
    // Neighbors overlap, so each particle counts for less.
    let way = 1.1 * b.radius * sqrt(max(1.0 - hit.off * hit.off, 0.0));
    return vec4f(-log(clamp(b.color.rgb, vec3f(1e-4), vec3f(1.0))), 1.0) * way;
}

const WIDEST: i32 = 28;

// Averages the distance along a line. What is much nearer belongs to something else, and what is much
// farther counts as only a bit farther, so that drops in front keep their outline: Truong and Yuksel,
// "A Narrow-Range Filter for Screen-Space Fluid Rendering", 2018.
fn smoothed(at: vec2i, way: vec2i) -> vec4f {
    let here = textureLoad(front_map, at, 0);
    if here.w <= 0.0 {
        return here;
    }
    let size = vec2i(textureDimensions(front_map));
    let depth = here.x + here.y;
    let radius = here.w;
    let pixel = 2.0 * view.lens.y / f32(size.y) * select(depth, 1.0, is_flat_view());
    let reach = clamp(3.4 * radius / max(pixel, 1e-6), 1.0, f32(WIDEST));
    let narrow = -2.0 / (reach * reach);
    var sum = vec2f(depth, here.z);
    var weights = 1.0;
    for (var i = 1; i <= i32(reach); i++) {
        let a = at + way * i;
        let b = at - way * i;
        if any(min(a, b) < vec2i(0)) || any(max(a, b) >= size) {
            break;
        }
        let one = textureLoad(front_map, a, 0);
        let two = textureLoad(front_map, b, 0);
        let depths = vec2f(one.x + one.y, two.x + two.y);
        // Only pairs count, because half of a slope would move the border.
        if min(one.w, two.w) <= 0.0 || min(depths.x, depths.y) < depth - 5.0 * radius {
            continue;
        }
        let weight = exp(narrow * f32(i * i));
        let near = min(depths, vec2f(depth + 1.2 * radius));
        sum += vec2f(near.x + near.y, one.z + two.z) * weight;
        weights += 2.0 * weight;
    }
    sum /= weights;
    return vec4f(split_depth(sum.x), sum.y, radius);
}

@fragment
fn fs_fluid_across(in: Screen) -> @location(0) vec4f {
    return smoothed(vec2i(in.position.xy), vec2i(1, 0));
}

@fragment
fn fs_fluid_down(in: Screen) -> @location(0) vec4f {
    return smoothed(vec2i(in.position.xy), vec2i(0, 1));
}
