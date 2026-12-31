struct PaintedAndDepth {
    @location(0) color: vec4f,
    @location(1) coverage: vec4f,
    @builtin(frag_depth) depth: f32,
}

// A smooth surface without maps, such as a ball or water that is not drawn as water.
fn plain_surface(world: vec3f, normal: vec3f, base: vec3f) -> Surface {
    var s: Surface;
    s.world = world;
    s.normal = normal;
    s.smooth_normal = normal;
    s.to_eye = -away_from_eye(world);
    s.base = base;
    s.metallic = 0.0;
    s.roughness = 0.35;
    s.emissive = vec3f(0.0);
    s.coat = 0.0;
    s.coat_roughness = 0.1;
    s.open = 1.0;
    return s;
}

fn paint_plainly(surface: Surface, pixel: vec2f) -> Painted {
    var s = surface;
    let base = s.base;
    if shows_data() {
        return painted_as_seen(data_color(s, vec2f(0.0), base), 1.0);
    }
    if shading() == SHADING_CLAY {
        s.base = vec3f(0.42, 0.41, 0.4);
        s.roughness = 0.75;
    }
    if is_drawn() {
        s.base = vec3f(1.0);
    }
    s.open = open_share(pixel, distance_along_view(s.world));
    let lit = light_surface(s);
    if is_drawn() {
        let nothing = Pixel(vec2f(0.0), vec2f(0.0));
        let drawn = drawn_color(s, base, lit.diffuse, vec2f(0.0), nothing, pixel);
        return painted_as_seen(drawn.color, drawn.opacity);
    }
    return painted(lit.diffuse + lit.specular, 1.0);
}

fn covered_share(hit: Hit) -> f32 {
    return clamp((1.0 - hit.off) / max(fwidth(hit.off), 1e-6) + 0.5, 0.0, 1.0);
}

// Solid balls: the alpha becomes the number of covered samples, which smooths the outline.
@fragment
fn fs_ball(b: Ball) -> PaintedAndDepth {
    let hit = hit_ball(b);
    let share = covered_share(hit);
    let clear = b.color.a < 0.999;
    if share < select(0.1, 0.004, clear) {
        discard;
    }
    let surface = plain_surface(hit.world, hit.normal, b.color.rgb);
    let paint = paint_plainly(surface, b.position.xy);
    let depth = depth_of(hit.world);
    if clear {
        let alpha = share * b.color.a;
        return PaintedAndDepth(paint.color * alpha, paint.coverage * alpha, depth);
    }
    return PaintedAndDepth(vec4f(paint.color.rgb, share), paint.coverage, depth);
}
