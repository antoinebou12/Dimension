struct PaintedAndDepth {
    @location(0) color: vec4f,
    @location(1) coverage: vec4f,
    @builtin(frag_depth) depth: f32,
}

fn paint_ball(b: Ball, hit: Hit) -> vec3f {
    var s: Surface;
    s.world = hit.world;
    s.normal = hit.normal;
    s.smooth_normal = hit.normal;
    s.to_eye = -away_from_eye(hit.world);
    s.base = b.color.rgb;
    s.metallic = 0.0;
    s.roughness = 0.35;
    s.emissive = vec3f(0.0);
    s.coat = 0.0;
    s.coat_roughness = 0.1;
    s.open = 1.0;
    if shows_data() {
        return data_color(s, vec2f(0.0), b.color.rgb);
    }
    if shading() == SHADING_CLAY {
        s.base = vec3f(0.42, 0.41, 0.4);
        s.roughness = 0.75;
    }
    s.open = open_share(b.position.xy, distance_along_view(hit.world));
    let lit = light_surface(s);
    return finite(lit.diffuse + lit.specular);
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
    let color = paint_ball(b, hit);
    let depth = depth_of(hit.world);
    if clear {
        let alpha = share * b.color.a;
        return PaintedAndDepth(vec4f(color, 1.0) * alpha, vec4f(alpha), depth);
    }
    return PaintedAndDepth(vec4f(color, share), vec4f(1.0), depth);
}
