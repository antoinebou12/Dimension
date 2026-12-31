// Light on and in a liquid, from the maps of `fluid.wgsl`.

@group(1) @binding(0) var fluid_front: texture_2d<f32>;
@group(1) @binding(1) var fluid_inside: texture_2d<f32>;

const WATER: f32 = 1.33;

struct Wet {
    depth: f32,
    foam: f32,
    radius: f32,
    normal: vec3f,
    // How much of the pixel the liquid covers.
    share: f32,
}

fn wet_texel(at: vec2i) -> vec4f {
    let last = vec2i(textureDimensions(fluid_front)) - 1;
    return textureLoad(fluid_front, clamp(at, vec2i(0), last), 0);
}

fn place_of_texel(at: vec2i, texel: vec4f) -> vec3f {
    let pixel = (vec2f(at) + 0.5) / vec2f(textureDimensions(fluid_front)) * view.size.xy;
    return place_in_view(pixel, texel.x + texel.y);
}

// The way from one neighbor to the other, over the side where the surface goes on.
fn step_between(before: vec4f, here: vec4f, after: vec4f, at: vec2i, way: vec2i) -> vec3f {
    let depth = here.x + here.y;
    let far = 1e9;
    let back = select(far, abs(before.x + before.y - depth), before.w > 0.0);
    let ahead = select(far, abs(after.x + after.y - depth), after.w > 0.0);
    if min(back, ahead) >= far {
        return vec3f(vec2f(way) * vec2f(1.0, -1.0), 0.0);
    }
    if abs(back - ahead) < 0.3 * here.w {
        return place_of_texel(at + way, after) - place_of_texel(at - way, before);
    }
    if ahead < back {
        return place_of_texel(at + way, after) - place_of_texel(at, here);
    }
    return place_of_texel(at, here) - place_of_texel(at - way, before);
}

fn wet_normal(at: vec2i, here: vec4f) -> vec3f {
    let x = vec2i(1, 0);
    let y = vec2i(0, 1);
    let across = step_between(wet_texel(at - x), here, wet_texel(at + x), at, x);
    let down = step_between(wet_texel(at - y), here, wet_texel(at + y), at, y);
    return normalize(cross(down, across));
}

// The liquid at a pixel, mixed from the four texels around it that belong to the nearest surface.
fn liquid_at(uv: vec2f) -> Wet {
    let place = uv * vec2f(textureDimensions(fluid_front)) - 0.5;
    let corner = floor(place);
    let part = place - corner;
    var texels: array<vec4f, 4>;
    var nearest = FAR_AWAY;
    for (var i = 0; i < 4; i++) {
        let texel = wet_texel(vec2i(corner) + vec2i(i & 1, i >> 1u));
        texels[i] = texel;
        if texel.w > 0.0 {
            nearest = min(nearest, texel.x + texel.y);
        }
    }
    var wet = Wet(0.0, 0.0, 0.0, vec3f(0.0), 0.0);
    var weights = 0.0;
    for (var i = 0; i < 4; i++) {
        let texel = texels[i];
        let offset = vec2f(f32(i & 1), f32(i >> 1u));
        let near = mix(1.0 - part, part, offset);
        let weight = near.x * near.y;
        if texel.w <= 0.0 || weight < 1e-3 {
            continue;
        }
        wet.share += weight;
        if texel.x + texel.y > nearest + 3.0 * texel.w {
            continue;
        }
        wet.depth += weight * (texel.x + texel.y);
        wet.foam += weight * texel.z;
        wet.radius += weight * texel.w;
        wet.normal += weight * wet_normal(vec2i(corner) + vec2i(offset), texel);
        weights += weight;
    }
    if weights > 0.0 {
        wet.depth /= weights;
        wet.foam /= weights;
        wet.radius /= weights;
        wet.normal = normalize(wet.normal);
    }
    return wet;
}

fn scene_depth(uv: vec2f) -> f32 {
    let size = vec2f(textureDimensions(geometry));
    let texel = textureLoad(geometry, vec2i(clamp(uv, vec2f(0.0), vec2f(0.9999)) * size), 0);
    return texel.z + texel.w;
}

// What a ray loses on its way through the liquid behind a pixel, and the length of the way. Whatever
// stands in the liquid ends it.
fn way_inside(uv: vec2f, depth: f32, stretch: f32) -> vec4f {
    let whole = textureSampleLevel(fluid_inside, smooth_sampler, uv, 0.0);
    let room = max(scene_depth(uv) - depth, 0.0) * stretch;
    return whole * min(1.0, room / max(whole.a, 1e-4));
}

@fragment
fn fs_fluid(in: Screen) -> PaintedAndDepth {
    let wet = liquid_at(in.uv);
    if wet.share < 0.02 {
        discard;
    }
    let seen = place_in_view(in.position.xy, wet.depth);
    let world = view.eye.xyz + view.right.xyz * seen.x + view.up.xyz * seen.y - view.forward.xyz * seen.z;
    let normal = normalize(
        view.right.xyz * wet.normal.x + view.up.xyz * wet.normal.y - view.forward.xyz * wet.normal.z);
    let ray = away_from_eye(world);
    let stretch = 1.0 / max(dot(ray, view.forward.xyz), 0.2);
    let opacity = smoothstep(0.02, 0.9, wet.share);

    let straight = way_inside(in.uv, wet.depth, stretch);
    // What is left of light after one meter gives the liquid its color.
    let lost = straight.rgb / max(straight.a, 1e-4);
    var paint: Painted;
    if shading() != SHADING_PBR && shading() != SHADING_ENVIRONMENT {
        paint = paint_plainly(plain_surface(world, normal, exp(-0.6 * lost)), in.position.xy);
    } else {
        // The ray bends, and meets what stands behind at another pixel.
        let bent = refract(ray, normal, 1.0 / WATER);
        let there = view.view_projection * vec4f(world + bent * clamp(straight.a, 0.0, 1.2), 1.0);
        var uv = there.xy / max(there.w, 1e-6) * vec2f(0.5, -0.5) + 0.5;
        uv = clamp(uv, vec2f(0.002), vec2f(0.998));
        if scene_depth(uv) < wet.depth {
            uv = in.uv;
        }
        let way = way_inside(uv, wet.depth, stretch);
        let clear = exp(-way.rgb);

        var s = plain_surface(world, normal, 0.30 * exp(-0.35 * lost) + 0.02);
        s.roughness = 0.06;
        let lit = light_surface(s);
        let arriving = lit.diffuse / s.base;
        let mirror = 0.02 + 0.98 * pow(1.0 - clamp(dot(normal, -ray), 0.0, 1.0), 5.0);
        let behind_it = min(textureSampleLevel(behind, smooth_sampler, uv, 0.0).rgb, vec3f(64.0));
        var color = behind_it * clear * (1.0 - mirror) + lit.diffuse * (1.0 - clear) + lit.specular;

        // Bubbles come in clumps.
        let clumps = grain(world.xz * 21.0 + world.y * 13.0) * 0.7
            + grain(world.xz * 63.0 - world.y * 41.0) * 0.5;
        let foam = smoothstep(0.35, 1.0, wet.foam * (0.45 + clumps));
        color = mix(color, arriving * vec3f(0.80, 0.84, 0.86), 0.92 * foam);
        paint = painted(color, 1.0);
    }
    return PaintedAndDepth(paint.color * opacity, paint.coverage * opacity, depth_of(world));
}
