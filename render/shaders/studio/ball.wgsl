struct Ball {
    @builtin(position) position: vec4f,
    @location(0) world: vec3f,
    @location(1) @interpolate(flat) center: vec3f,
    @location(2) @interpolate(flat) radius: f32,
    @location(3) @interpolate(flat) color: vec4f,
}

// A square that covers the outline of the ball in the picture.
@vertex
fn vs_ball(
    @builtin(vertex_index) index: u32,
    @location(0) center: vec3f,
    @location(1) radius: f32,
    @location(2) color: vec4f,
) -> Ball {
    let corner = vec2f(f32((0x32u >> index) & 1u), f32((0x2Cu >> index) & 1u)) * 2.0 - 1.0;
    let away = away_from_eye(center);
    let side = normalize(cross(away, view.up.xyz));
    let top = cross(side, away);
    var reach = radius;
    var pixel = 2.0 * view.lens.y * view.size.w;
    if !is_flat_view() {
        let far = distance(center, view.eye.xyz);
        reach = radius * far / sqrt(max(far * far - radius * radius, 1e-12));
        pixel *= far;
        if far <= radius * 1.001 {
            reach = 0.0;
            pixel = 0.0;
        }
    }
    let world = center + (side * corner.x + top * corner.y) * (reach + pixel);
    return Ball(view.view_projection * vec4f(world, 1.0), world, center, radius, color);
}

struct Hit {
    world: vec3f,
    normal: vec3f,
    // Distance of the ray to the center, where 1 is the outline.
    off: f32,
}

fn hit_ball(b: Ball) -> Hit {
    let ray = away_from_eye(b.world);
    let start = b.world - b.center;
    let nearest = start - ray * dot(start, ray);
    let square = dot(nearest, nearest);
    let offset = nearest - ray * sqrt(max(b.radius * b.radius - square, 0.0));
    return Hit(b.center + offset, normalize(offset), sqrt(square) / b.radius);
}

fn depth_of(world: vec3f) -> f32 {
    let clip = view.view_projection * vec4f(world, 1.0);
    return clip.z / clip.w;
}

struct GeometryAndDepth {
    @location(0) geometry: vec4f,
    @builtin(frag_depth) depth: f32,
}

@fragment
fn fs_ball_geometry(b: Ball) -> GeometryAndDepth {
    let hit = hit_ball(b);
    if hit.off > 1.0 {
        discard;
    }
    return GeometryAndDepth(pack_geometry(hit.world, hit.normal, view.up.w), depth_of(hit.world));
}

@fragment
fn fs_ball_depth(b: Ball) -> @builtin(frag_depth) f32 {
    let hit = hit_ball(b);
    if hit.off > 1.0 {
        discard;
    }
    return depth_of(hit.world);
}
