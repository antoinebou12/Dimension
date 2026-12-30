// Lines, grid, outlines and handles. All colors here are sRGB and multiplied with their opacity.

struct Overlay {
    // Middle of the grid and its size.
    grid_middle: vec4f,
    // Direction of the first axis, and the distance of two lines.
    grid_u: vec4f,
    // Direction of the second axis, and 1 if the grid is behind everything.
    grid_v: vec4f,
    color_u: vec4f,
    color_v: vec4f,
    // Width of lines and of outlines in pixels, and 1 to pull lines to the eye.
    widths: vec4f,
}

@group(0) @binding(1) var<uniform> overlay: Overlay;
@group(0) @binding(2) var mask: texture_2d<f32>;
@group(0) @binding(3) var mask_sampler: sampler;

struct Stroke {
    @builtin(position) position: vec4f,
    @location(0) color: vec4f,
    @location(1) across: f32,
}

// Two triangles per line, wide enough for a soft border. The corners get w = 1, so that all values
// change evenly in the picture.
fn stroke(index: u32, a: vec3f, b: vec3f, color_a: vec4f, color_b: vec4f, pull: f32) -> Stroke {
    let end = f32((0x32u >> index) & 1u);
    let side = f32((0x2Cu >> index) & 1u) * 2.0 - 1.0;
    var p = view.view_projection * vec4f(pulled(a, pull), 1.0);
    var q = view.view_projection * vec4f(pulled(b, pull), 1.0);
    let near = select(view.lens.z, -1.0, is_flat_view());
    if p.w < near && q.w < near {
        return Stroke(vec4f(2.0, 2.0, 0.0, 1.0), vec4f(0.0), 0.0);
    }
    if p.w < near {
        p = mix(q, p, (q.w - near) / (q.w - p.w));
    } else if q.w < near {
        q = mix(p, q, (p.w - near) / (p.w - q.w));
    }
    let start = p.xyz / p.w;
    let stop = q.xyz / q.w;
    let path = (stop.xy - start.xy) * view.size.xy * 0.5;
    let size = length(path);
    let along = select(vec2f(1.0, 0.0), path / max(size, 1e-6), size > 1e-3);
    let reach = overlay.widths.x * 0.5 + 1.0;
    let offset = vec2f(-along.y, along.x) * side * reach + along * (end * 2.0 - 1.0) * 0.5;
    let place = mix(start, stop, end);
    return Stroke(
        vec4f(place.xy + offset * 2.0 * view.size.zw, place.z, 1.0),
        mix(color_a, color_b, end),
        side * reach);
}

@vertex
fn vs_line(
    @builtin(vertex_index) index: u32,
    @location(0) a: vec3f,
    @location(1) color_a: vec4f,
    @location(2) b: vec3f,
    @location(3) color_b: vec4f,
) -> Stroke {
    return stroke(index, a, b, color_a, color_b, 0.001);
}

@fragment
fn fs_line(s: Stroke) -> @location(0) vec4f {
    let alpha = s.color.a * clamp(overlay.widths.x * 0.5 + 0.5 - abs(s.across), 0.0, 1.0);
    return vec4f(s.color.rgb * alpha, alpha);
}

struct Plain {
    @builtin(position) position: vec4f,
    @location(0) color: vec4f,
}

@vertex
fn vs_flat(@location(0) position: vec3f, @location(1) color: vec4f) -> Plain {
    return Plain(view.view_projection * vec4f(position, 1.0), color);
}

@fragment
fn fs_flat(p: Plain) -> @location(0) vec4f {
    return vec4f(p.color.rgb * p.color.a, p.color.a);
}

struct GridPoint {
    @builtin(position) position: vec4f,
    // Place along both axes, and the place in the world.
    @location(0) place: vec2f,
    @location(1) world: vec3f,
}

@vertex
fn vs_grid(@builtin(vertex_index) index: u32) -> GridPoint {
    let corner = vec2f(f32((0x32u >> index) & 1u), f32((0x2Cu >> index) & 1u)) * 2.0 - 1.0;
    let offset = corner * overlay.grid_middle.w;
    let world = overlay.grid_middle.xyz
        + overlay.grid_u.xyz * offset.x + overlay.grid_v.xyz * offset.y;
    var position = view.view_projection * vec4f(pulled(world, 0.0006), 1.0);
    if overlay.grid_v.w > 0.5 {
        position.z = 0.0;
    }
    return GridPoint(
        position, vec2f(dot(world, overlay.grid_u.xyz), dot(world, overlay.grid_v.xyz)), world);
}

fn grid_lines(place: vec2f, change: vec2f, step: f32, width: f32) -> f32 {
    let cell = place / step;
    let pixel = change / step;
    let off = abs(fract(cell - 0.5) - 0.5) / pixel;
    let line = clamp(vec2f(width * 0.5 + 0.5) - off, vec2f(0.0), vec2f(1.0));
    let sparse = 1.0 - smoothstep(vec2f(0.15), vec2f(0.4), pixel);
    let both = line * sparse;
    return max(both.x, both.y);
}

@fragment
fn fs_grid(p: GridPoint) -> @location(0) vec4f {
    let change = max(
        sqrt(dpdx(p.place) * dpdx(p.place) + dpdy(p.place) * dpdy(p.place)), vec2f(1e-9));
    let width = max(overlay.widths.x * 0.66, 1.0);
    // Two neighboring sizes of cells blend into each other, so that lines never crowd.
    let level = max(log2(max(change.x, change.y) * 10.0 / overlay.grid_u.w) / log2(10.0), 0.0);
    let step = overlay.grid_u.w * pow(10.0, floor(level));
    let next = fract(level);
    let fine = grid_lines(p.place, change, step, width) * 0.20 * (1.0 - next);
    let middle = grid_lines(p.place, change, step * 10.0, width) * mix(0.42, 0.20, next);
    let coarse = grid_lines(p.place, change, step * 100.0, width) * 0.42;
    var color = vec4f(0.56, 0.59, 0.68, 1.0) * max(fine, max(middle, coarse));

    let axis = clamp(vec2f(width * 0.5 + 1.0) - abs(p.place) / change, vec2f(0.0), vec2f(1.0));
    color = mix(color, vec4f(overlay.color_u.rgb, 1.0) * 0.85, axis.y);
    color = mix(color, vec4f(overlay.color_v.rgb, 1.0) * 0.85, axis.x);

    if is_flat_view() {
        return color;
    }
    let far = distance(p.world, overlay.grid_middle.xyz) / overlay.grid_middle.w;
    let up = cross(overlay.grid_u.xyz, overlay.grid_v.xyz);
    let grazing = abs(dot(away_from_eye(p.world), up));
    return color * (1.0 - smoothstep(0.1, 0.9, far)) * smoothstep(0.0, 0.12, grazing);
}

// Red is the whole silhouette, green the part of it that nothing hides.
@fragment
fn fs_outline(in: Screen) -> @location(0) vec4f {
    let width = overlay.widths.y;
    let inside = textureSampleLevel(mask, mask_sampler, in.uv, 0.0).r;
    var whole = 0.0;
    var seen = 0.0;
    for (var i = 0; i < 24; i++) {
        let angle = f32(i) * PI / 8.0;
        let reach = select(width * 0.5, width, i < 16);
        let offset = vec2f(cos(angle), sin(angle)) * reach * view.size.zw;
        let there = textureSampleLevel(mask, mask_sampler, in.uv + offset, 0.0);
        whole = max(whole, there.r);
        seen = max(seen, there.g);
    }
    let alpha = whole * (1.0 - inside) * mix(0.3, 1.0, seen / max(whole, 1e-3));
    return vec4f(vec3f(1.0, 0.56, 0.12) * alpha, alpha);
}
