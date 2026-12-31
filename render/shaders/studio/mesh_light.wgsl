@group(1) @binding(0) var base_map: texture_2d<f32>;
@group(1) @binding(1) var normal_map: texture_2d<f32>;
@group(1) @binding(2) var orm_map: texture_2d<f32>;
@group(1) @binding(3) var map_sampler: sampler;

const BLUR_TAPS: u32 = 8u;

struct Bent {
    light: vec3f,
    // How much of it replaces what lies straight behind.
    share: f32,
}

// Light from behind that a piece of glass has bent, as if its other side were parallel.
fn bent_light(s: Surface, glass: vec2f, pixel: vec2f) -> Bent {
    let way = refract(-s.to_eye, s.normal, 1.0 / glass.x) * glass.y;
    let there = view.view_projection * vec4f(s.world + way, 1.0);
    let uv = clamp(there.xy / max(there.w, 1e-6) * vec2f(0.5, -0.5) + 0.5, vec2f(0.0), vec2f(1.0));
    let distance = select(distance_along_view(s.world), 1.0, is_flat_view());
    let blur = s.roughness * s.roughness * glass.y / (view.lens.xy * max(distance, 1e-3));
    var sum = vec3f(0.0);
    let turn = 6.2831853 * gradient_noise(pixel);
    for (var i = 0u; i < BLUR_TAPS; i++) {
        let angle = turn + 2.3999632 * f32(i);
        let away = sqrt((f32(i) + 0.5) / f32(BLUR_TAPS)) * vec2f(cos(angle), sin(angle));
        sum += min(textureSampleLevel(behind, smooth_sampler, uv + away * blur, 0.0).rgb, vec3f(64.0));
    }
    let moved = length((uv - pixel * view.size.zw) * view.size.xy);
    let colorful = 1.0 - min(s.base.r, min(s.base.g, s.base.b));
    let blurred = 0.5 * max(blur.x * view.size.x, blur.y * view.size.y);
    let share = max(smoothstep(1.5, 10.0, max(moved, blurred)), min(1.5 * colorful, 1.0));
    return Bent(sum / f32(BLUR_TAPS) * s.base, share);
}

fn distance_behind(uv: vec2f) -> f32 {
    let last = vec2i(view.size.xy) - 1;
    let there = textureLoad(geometry, clamp(vec2i(uv * view.size.xy), vec2i(0), last), 0);
    return there.z + there.w;
}

// Light from behind and from inside of something with a depth, such as water. What comes from
// behind takes on the color on its way (Beer and Lambert), and the inside of deep water shines in
// its own color.
fn deep_light(s: Surface, index: f32, clear: f32, shine: vec3f, pixel: vec2f) -> vec3f {
    let front = distance_along_view(s.world);
    // The length of the way, for each meter along the view.
    let slant = 1.0 / max(dot(-s.to_eye, view.forward.xyz), 0.2);
    let whole = max(textureLoad(thickness, vec2i(pixel), 0).r, 0.0);
    let straight = pixel * view.size.zw;
    var inside = clamp(distance_behind(straight) - front, 0.0, whole);
    let way = refract(-s.to_eye, s.normal, 1.0 / index);
    let there = view.view_projection * vec4f(s.world + way * inside * slant, 1.0);
    var uv = clamp(there.xy / max(there.w, 1e-6) * vec2f(0.5, -0.5) + 0.5, vec2f(0.0), vec2f(1.0));
    let reach = distance_behind(uv) - front;
    if reach < 0.0 {
        // That is something in front of the water.
        uv = straight;
    } else {
        inside = min(reach, whole);
    }
    let picture = min(textureSampleLevel(behind, smooth_sampler, uv, 0.0).rgb, vec3f(64.0));
    let depth = inside * slant / clear;
    let left = pow(max(s.base, vec3f(1e-3)), vec3f(depth));
    return picture * left + shine * (1.0 - exp(-depth));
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
    own_shading = i32(shading_of(p.relief));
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
    let relief = p.relief.x * (1.0 - smoothstep(3.0, 9.0, texels));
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
    // Where the floor turns into what is behind it.
    var gone = 0.0;
    if is_endless(p.relief) {
        gone = floor_gone(p.world);
    }
    if shows_data() {
        let alpha = select(1.0, base.a, decal) * (1.0 - gone);
        return painted_as_seen(data_color(s, p.uv, p.tint.rgb), alpha);
    }
    if is_drawn() {
        s.base = vec3f(1.0);
        s.metallic = 0.0;
        s.roughness = 1.0;
        s.emissive = vec3f(0.0);
        s.normal = normalize(mix(smooth_normal, normal, 0.5));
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
    if is_drawn() {
        let drawn = drawn_color(s, base.rgb, lit.diffuse, p.uv, pixel, p.position.xy);
        let opacity = drawn.opacity * select(1.0, base.a, decal) * (1.0 - gone);
        return painted_as_seen(drawn.color, opacity);
    }
    if decal {
        return painted(lit.diffuse + lit.specular, base.a);
    }
    if gone > 0.0 {
        let color = lit.diffuse + lit.specular;
        if scene.fade.z > 0.5 {
            return painted(mix(color, light_behind(-to_eye), gone), 1.0);
        }
        return painted(color, 1.0 - gone);
    }
    // Glass keeps its highlights.
    let alpha = mix(base.a, 1.0, 0.5 * clamp(strongest(lit.specular), 0.0, 1.0));
    var out = lit.diffuse * base.a + lit.specular;
    let glass = glass_of(p.tint);
    if p.relief.z > 0.0 {
        out += deep_light(s, glass.x, p.relief.z, 0.6 * lit.diffuse, p.position.xy) * (1.0 - alpha);
        return Painted(vec4f(finite(out), 1.0), vec4f(1.0));
    }
    if glass.x > 1.005 && front {
        let bent = bent_light(s, glass, p.position.xy);
        out += bent.light * bent.share * (1.0 - alpha);
        let covered = mix(alpha, 1.0, bent.share);
        return Painted(vec4f(finite(out), covered), vec4f(covered, 0.0, 0.0, covered));
    }
    return Painted(vec4f(finite(out), alpha), vec4f(alpha, 0.0, 0.0, alpha));
}
