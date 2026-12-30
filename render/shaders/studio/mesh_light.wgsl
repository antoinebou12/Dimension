@group(1) @binding(0) var base_map: texture_2d<f32>;
@group(1) @binding(1) var normal_map: texture_2d<f32>;
@group(1) @binding(2) var orm_map: texture_2d<f32>;
@group(1) @binding(3) var map_sampler: sampler;

@fragment
fn fs_mesh(p: Point, @builtin(front_facing) front: bool) -> Painted {
    let base = p.base * textureSample(base_map, map_sampler, p.uv);
    let orm = textureSample(orm_map, map_sampler, p.uv).rgb;
    let bump = textureSample(normal_map, map_sampler, p.uv).xyz * 2.0 - 1.0;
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
