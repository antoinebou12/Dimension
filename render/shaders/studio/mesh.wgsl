const MIRRORED: u32 = 1u;
const DECAL: u32 = 2u;

struct Corner {
    @location(0) position: vec3f,
    @location(1) normal: vec3f,
    @location(2) tangent: vec4f,
    @location(3) uv: vec2f,
    @location(4) color: vec4f,
    @location(5) row0: vec4f,
    @location(6) row1: vec4f,
    @location(7) row2: vec4f,
    @location(8) base: vec4f,
    // Metal, roughness, coat, roughness of the coat.
    @location(9) surface: vec4f,
    // Color, and the strength of the normal map.
    @location(10) emissive: vec4f,
    // Repeats of the texture, opacity of the wireframe, and a share of the way to the eye.
    @location(11) uv_scale: vec4f,
    // Color, and the flags.
    @location(12) tint: vec4f,
    // Depth of the relief, the shading, plus 32 for a floor without an end, and the way in meters after
    // which light has taken on the color.
    @location(13) relief: vec3f,
}

struct Point {
    @builtin(position) position: vec4f,
    @location(0) world: vec3f,
    @location(1) normal: vec3f,
    @location(2) tangent: vec4f,
    @location(3) uv: vec2f,
    @location(4) base: vec4f,
    @location(5) @interpolate(flat) surface: vec4f,
    @location(6) emissive: vec4f,
    @location(7) @interpolate(flat) tint: vec4f,
    @location(8) @interpolate(flat) relief: vec3f,
}

fn placed(c: Corner) -> vec3f {
    let p = vec4f(c.position, 1.0);
    return vec3f(dot(c.row0, p), dot(c.row1, p), dot(c.row2, p));
}

// The cofactor matrix keeps normals upright when a body is stretched.
fn turned_normal(c: Corner, n: vec3f) -> vec3f {
    let v = vec3f(
        dot(cross(c.row1.xyz, c.row2.xyz), n),
        dot(cross(c.row2.xyz, c.row0.xyz), n),
        dot(cross(c.row0.xyz, c.row1.xyz), n));
    return v / max(length(v), 1e-20);
}

fn shading_of(relief: vec3f) -> u32 {
    return u32(relief.y + 0.5) & 31u;
}

fn is_endless(relief: vec3f) -> bool {
    return relief.y > 31.5;
}

fn has_flag(tint: vec4f, flag: u32) -> bool {
    return (u32(tint.w + 0.5) & flag) != 0u;
}

// Refractive index, and thickness in meters.
fn glass_of(tint: vec4f) -> vec2f {
    let bits = u32(tint.w + 0.5);
    return vec2f(1.0 + 0.01 * f32((bits >> 2u) & 255u), 0.001 * f32(bits >> 10u));
}

@vertex
fn vs_mesh(c: Corner) -> Point {
    var world = placed(c);
    if has_flag(c.tint, DECAL) {
        world = pulled(world, 0.0008);
    }
    let mirror = select(1.0, -1.0, has_flag(c.tint, MIRRORED));
    let is_solid = c.base.w >= 0.999 && !has_flag(c.tint, DECAL);
    let glow = select(1.0, c.color.w, is_solid);
    let opacity = select(min(c.base.w * c.color.w, 1.0), 1.0, is_solid);
    let t = c.tangent.xyz;
    let tangent = vec3f(dot(c.row0.xyz, t), dot(c.row1.xyz, t), dot(c.row2.xyz, t));
    return Point(
        view.view_projection * vec4f(pulled(world, c.uv_scale.w), 1.0),
        world,
        turned_normal(c, c.normal) * mirror,
        vec4f(tangent / max(length(tangent), 1e-20), c.tangent.w * mirror),
        c.uv * c.uv_scale.xy,
        vec4f(c.base.rgb * c.color.rgb, opacity),
        c.surface,
        vec4f(c.emissive.rgb * glow, c.emissive.w),
        c.tint,
        c.relief);
}

@vertex
fn vs_depth(c: Corner) -> @builtin(position) vec4f {
    return view.view_projection * vec4f(placed(c), 1.0);
}

@vertex
fn vs_shadow(
    @location(0) position: vec3f,
    @location(5) row0: vec4f,
    @location(6) row1: vec4f,
    @location(7) row2: vec4f,
) -> @builtin(position) vec4f {
    let p = vec4f(position, 1.0);
    return view.view_projection * vec4f(dot(row0, p), dot(row1, p), dot(row2, p), 1.0);
}

@vertex
fn vs_wire(c: Corner) -> @builtin(position) vec4f {
    return view.view_projection * vec4f(pulled(placed(c), 0.0012), 1.0);
}

struct Edge {
    @builtin(position) position: vec4f,
    @location(0) @interpolate(flat) opacity: f32,
}

@vertex
fn vs_edge(c: Corner) -> Edge {
    let position = view.view_projection * vec4f(pulled(placed(c), 0.0012), 1.0);
    return Edge(position, c.uv_scale.z);
}

@fragment
fn fs_wire(e: Edge) -> @location(0) vec4f {
    return vec4f(0.03, 0.035, 0.05, 1.0) * e.opacity;
}

struct Place {
    @builtin(position) position: vec4f,
    @location(0) distance: f32,
}

@vertex
fn vs_place(c: Corner) -> Place {
    let world = placed(c);
    return Place(view.view_projection * vec4f(world, 1.0), distance_along_view(world));
}

// The back sides minus the front sides of a closed mesh are the way through it. Each ray meets as
// many of both, so the distance to the target cancels out and keeps the numbers small.
@fragment
fn fs_thickness(p: Place, @builtin(front_facing) front: bool) -> @location(0) vec4f {
    let distance = p.distance - view.forward.w;
    return vec4f(select(distance, -distance, front), 0.0, 0.0, 0.0);
}

@fragment
fn fs_mask() -> @location(0) vec4f {
    return vec4f(1.0);
}

fn facing_normal(p: Point, front: bool) -> vec3f {
    return normalize(p.normal) * select(-1.0, 1.0, front != has_flag(p.tint, MIRRORED));
}

@fragment
fn fs_geometry(p: Point, @builtin(front_facing) front: bool) -> @location(0) vec4f {
    let border = select(border_for(shading_of(p.relief)), 0.0, is_endless(p.relief));
    return pack_geometry(p.world, facing_normal(p, front), border);
}
