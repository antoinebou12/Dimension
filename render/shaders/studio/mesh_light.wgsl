@group(1) @binding(0) var base_map: texture_2d<f32>;
@group(1) @binding(1) var normal_map: texture_2d<f32>;
@group(1) @binding(2) var orm_map: texture_2d<f32>;
@group(1) @binding(3) var map_sampler: sampler;

// How a pixel moves in the texture, for the right level of detail after a jump.
struct Pixel {
    across: vec2f,
    down: vec2f,
}

struct Dent {
    uv: vec2f,
    height: f32,
}

fn height_at(uv: vec2f, pixel: Pixel) -> f32 {
    return textureSampleGrad(normal_map, map_sampler, uv, pixel.across, pixel.down).a;
}

// Follows the view into the relief until it meets the surface. `way` leads in the texture to the
// deepest height. Tatarchuk, "Practical Parallax Occlusion Mapping", 2006.
fn sunken(uv: vec2f, way: vec2f, count: f32, pixel: Pixel) -> Dent {
    var ray = Dent(uv, 1.0);
    var above = 1.0 - height_at(uv, pixel);
    let stride = 1.0 / count;
    for (var i = 0.0; i < count && above > 0.0; i += 1.0) {
        let last = above;
        ray = Dent(ray.uv + way * stride, ray.height - stride);
        above = ray.height - height_at(ray.uv, pixel);
        if above <= 0.0 {
            let back = stride * above / (above - last);
            ray = Dent(ray.uv - way * back, ray.height + back);
        }
    }
    return ray;
}

// Share of the sun that higher places of the relief block. `way` leads to the sun.
fn dark_share(start: Dent, way: vec2f, pixel: Pixel) -> f32 {
    var dark = 0.0;
    let left = 1.0 - start.height;
    for (var i = 1.0; i < 13.0; i += 1.0) {
        let rise = left * i / 12.0;
        dark = max(dark, height_at(start.uv + way * rise, pixel) - start.height - rise);
    }
    return clamp(dark * 12.0, 0.0, 1.0);
}

@fragment
fn fs_mesh(p: Point, @builtin(front_facing) front: bool) -> Painted {
    let across = dpdx(p.world);
    let up = -dpdy(p.world);
    let uv_across = dpdx(p.uv);
    let uv_up = -dpdy(p.uv);

    let to_eye = -away_from_eye(p.world);
    let smooth_normal = facing_normal(p, front);
    var normal = smooth_normal;

    var tangent = p.tangent.xyz;
    var bitangent = cross(smooth_normal, tangent) * p.tangent.w;
    if dot(tangent, tangent) < 0.5 {
        // Without tangents, the frame comes from the picture: Schüler, "Normal Mapping Without
        // Precomputed Tangents".
        let a = cross(up, smooth_normal);
        let b = cross(smooth_normal, across);
        let t = a * uv_across.x + b * uv_up.x;
        let u = a * uv_across.y + b * uv_up.y;
        let size = inverseSqrt(max(max(dot(t, t), dot(u, u)), 1e-20));
        tangent = t * size;
        bitangent = -u * size;
    }

    let pixel = Pixel(dpdx(p.uv), dpdy(p.uv));
    var dent = Dent(p.uv, 1.0);
    var dark = 0.0;
    // Far away, the relief is smaller than a pixel.
    let texels = max(length(pixel.across), length(pixel.down)) * f32(textureDimensions(normal_map).x);
    let relief = p.relief * (1.0 - smoothstep(3.0, 9.0, texels));
    if relief > 0.0 {
        let facing = max(dot(to_eye, smooth_normal), 0.12);
        let way = vec2f(-dot(to_eye, tangent), dot(to_eye, bitangent)) * relief / facing;
        dent = sunken(p.uv, way, mix(32.0, 10.0, facing), pixel);
        let sun = scene.shadow_sources[0];
        let height = dot(sun.xyz, smooth_normal);
        if sun.w > 0.5 && sun.w < 1.5 && height > 0.05 {
            let to_sun = vec2f(dot(sun.xyz, tangent), -dot(sun.xyz, bitangent)) * relief / height;
            dark = dark_share(dent, to_sun, pixel);
        }
    }
    let base = p.base * textureSampleGrad(base_map, map_sampler, dent.uv, pixel.across, pixel.down);
    let orm = textureSampleGrad(orm_map, map_sampler, dent.uv, pixel.across, pixel.down).rgb;
    let bump = textureSampleGrad(normal_map, map_sampler, dent.uv, pixel.across, pixel.down).xyz * 2.0 - 1.0;
    let bend = bump.xy * p.emissive.w;
    if dot(bend, bend) > 1e-4 {
        normal = normalize(tangent * bend.x + bitangent * bend.y + smooth_normal * max(bump.z, 1e-3));
    }

    // Shiny bumps smaller than a pixel become rough: Tokuyoshi and Kaplanyan 2019.
    let turn_across = dpdx(normal);
    let turn_up = dpdy(normal);
    let spread = min(0.5 * (dot(turn_across, turn_across) + dot(turn_up, turn_up)), 0.18);

    var s: Surface;
    s.world = p.world;
    s.normal = normal;
    s.smooth_normal = smooth_normal;
    s.to_eye = to_eye;
    s.base = base.rgb;
    s.metallic = clamp(p.surface.x * orm.b, 0.0, 1.0);
    s.roughness = clamp(p.surface.y * orm.g, 0.0, 1.0);
    s.emissive = p.emissive.rgb;
    s.coat = p.surface.z;
    s.coat_roughness = clamp(p.surface.w, 0.03, 1.0);
    s.open = 1.0;
    s.dark = dark;

    let decal = has_flag(p.tint, DECAL);
    if shows_data() {
        let alpha = select(1.0, base.a, decal);
        return Painted(vec4f(data_color(s, p.uv, p.tint.rgb), 1.0) * alpha, vec4f(alpha));
    }
    s.roughness = max(s.roughness, 0.03);
    s.roughness = sqrt(sqrt(min(pow(s.roughness, 4.0) + spread, 1.0)));
    if shading() == SHADING_CLAY {
        s.base = vec3f(0.42, 0.41, 0.4);
        s.metallic = 0.0;
        s.roughness = 0.75;
        s.emissive = vec3f(0.0);
        s.coat = 0.0;
    }
    if shading() == SHADING_FLAT {
        let face = normalize(cross(across, up));
        s.normal = face * select(-1.0, 1.0, dot(face, to_eye) >= 0.0);
        s.smooth_normal = s.normal;
    }
    s.open = min(orm.r, open_share(p.position.xy, distance_along_view(p.world)));

    let lit = light_surface(s);
    if decal {
        return Painted(vec4f(finite(lit.diffuse + lit.specular), 1.0) * base.a, vec4f(base.a));
    }
    // Glass keeps its highlights.
    let alpha = mix(base.a, 1.0, 0.5 * clamp(strongest(lit.specular), 0.0, 1.0));
    return Painted(vec4f(finite(lit.diffuse * base.a + lit.specular), alpha), vec4f(alpha));
}
