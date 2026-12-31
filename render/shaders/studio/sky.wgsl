// The sky behind the scene, sharper than the picture that gives the light: with hills, a sun, a moon and
// stars.

// Catmull-Rom splines from five looks at the texture: Jimenez, "Filmic SMAA", 2016.
fn sharp_sky(uv: vec2f) -> vec3f {
    let size = vec2f(textureDimensions(backdrop));
    let place = vec2f(uv.x, uv.y / scene.land[3].y) * size;
    let middle = floor(place - 0.5) + 0.5;
    let f = place - middle;
    let w0 = f * (-0.5 + f * (1.0 - 0.5 * f));
    let w1 = 1.0 + f * f * (-2.5 + 1.5 * f);
    let w2 = f * (0.5 + f * (2.0 - 1.5 * f));
    let w3 = f * f * (-0.5 + 0.5 * f);
    let w12 = w1 + w2;
    let first = (middle - 1.0) / size;
    let last = (middle + 2.0) / size;
    let inner = (middle + w2 / w12) / size;
    var sum = vec4f(sky_texel(inner), 1.0) * w12.x * w12.y;
    sum += vec4f(sky_texel(vec2f(inner.x, first.y)), 1.0) * w12.x * w0.y;
    sum += vec4f(sky_texel(vec2f(first.x, inner.y)), 1.0) * w0.x * w12.y;
    sum += vec4f(sky_texel(vec2f(last.x, inner.y)), 1.0) * w3.x * w12.y;
    sum += vec4f(sky_texel(vec2f(inner.x, last.y)), 1.0) * w12.x * w3.y;
    return max(sum.rgb / sum.w, vec3f(0.0));
}

fn sky_texel(uv: vec2f) -> vec3f {
    return textureSampleLevel(backdrop, sky_sampler, uv, 0.0).rgb;
}

// Three numbers from 0 to 1 for a cell: Jarzynski and Olano, "Hash Functions for GPU Rendering".
fn dice(cell: vec3i) -> vec3f {
    var v = vec3u(cell + 32768) * 1664525u + 1013904223u;
    v.x += v.y * v.z;
    v.y += v.z * v.x;
    v.z += v.x * v.y;
    v = v ^ (v >> vec3u(16u));
    v.x += v.y * v.z;
    v.y += v.z * v.x;
    v.z += v.x * v.y;
    return vec3f(v & vec3u(0xffffu)) / 65535.0;
}

// Height of a pixel as an angle.
fn pixel_angle() -> f32 {
    return 2.0 * select(view.lens.y, 0.45, is_flat_view()) * view.size.w;
}

// The plain and the hills, and their share of the pixel.
fn land_light(d: vec3f, u: f32) -> vec4f {
    let hills = i32(scene.land[0].w + 0.5);
    let ahead = sqrt(max(1.0 - d.y * d.y, 1e-6));
    let up = d.y / ahead;
    let soft = 0.6 * pixel_angle();
    if hills == 0 || up > scene.land[2].w + 4.0 * soft {
        return vec4f(0.0);
    }
    let rows = f32(2 * hills + 1);
    let turn = 2.0 * PI * u;
    let right = vec3f(-d.z, 0.0, d.x) / ahead;
    let detail = 1.0 - smoothstep(0.1, 0.6, 260.0 * pixel_angle());
    var light = vec3f(0.0);
    var open = 1.0;
    for (var i = 0; i < hills; i++) {
        let row = 2.0 * f32(i) + 0.5;
        let far = textureSampleLevel(ridges, sky_sampler, vec2f(u, row / rows), 0.0);
        let lit = textureSampleLevel(ridges, sky_sampler, vec2f(u, (row + 1.0) / rows), 0.0);
        let border = soft * sqrt(1.0 + lit.w * lit.w);
        let part = open * smoothstep(-border, border, far.w - up);
        if part > 0.0 {
            let shift = 17.0 * f32(i);
            let rough = grain(vec2f(34.0 * turn + shift, 90.0 * up)) - 0.5;
            let fine = (grain(vec2f(260.0 * turn, 620.0 * up + shift)) - 0.5) * detail;
            let bumps = right * (-lit.w - 1.7 * rough - 1.2 * fine);
            let normal = normalize(bumps + vec3f(0.0, 1.0, 0.0) - 0.7 * d);
            let facing = max(dot(normal, scene.disk.xyz), 0.0);
            let spots = 1.0 + (0.35 * rough + 0.45 * fine) / f32(i + 1);
            light += part * spots * (far.rgb + lit.rgb * facing);
            open -= part;
        }
        if open < 0.004 {
            break;
        }
    }
    let below = smoothstep(-soft, soft, -up);
    if below > 0.0 {
        let end = scene.land[1].w;
        let away = min(scene.land[3].x / max(-up, 1e-5), end);
        // Fields that are smaller than a pixel would flicker.
        let deep = away * away / scene.land[3].x * pixel_angle();
        let fields = grain(d.xz / ahead * away * 1.7) - 0.5;
        let spots = 1.0 + 0.3 * fields * (1.0 - smoothstep(0.1, 0.5, deep));
        let ground = mix(scene.land[0].rgb, scene.land[1].rgb, smoothstep(0.4 * end, end, away));
        let left = exp(-scene.land[2].rgb * away);
        let haze = textureSampleLevel(ridges, sky_sampler, vec2f(u, 1.0 - 0.5 / rows), 0.0).rgb;
        light = mix(light, mix(haze, ground * spots, left), below);
        open *= 1.0 - below;
    }
    return vec4f(light, 1.0 - open);
}

// A star in some of the cells on the sides of a cube.
fn star_light(d: vec3f) -> vec3f {
    let a = abs(d);
    var side = vec4f(d.y, d.z, d.x, 0.0);
    if a.y >= a.x && a.y >= a.z {
        side = vec4f(d.x, d.z, d.y, 1.0);
    } else if a.z >= a.x {
        side = vec4f(d.x, d.y, d.z, 2.0);
    }
    let cells = 42.0;
    let place = side.xy / abs(side.z) * cells;
    let cell = vec3i(vec2i(floor(place)), i32(side.w * 2.0 + select(0.0, 1.0, side.z > 0.0)));
    let one = dice(cell);
    let two = dice(cell + vec3i(911, 353, 7));
    let away = length(fract(place) - 0.15 - 0.7 * one.xy) / cells * abs(side.z);
    // Not smaller than a pixel, and then only as bright as its light on a whole pixel.
    let least = 0.00055;
    let radius = max(least, 0.8 * pixel_angle());
    let share = least / radius;
    let bright = 0.05 + 7.0 * pow(one.z, 9.0);
    let tint = mix(vec3f(1.0, 0.82, 0.62), vec3f(0.68, 0.82, 1.0), two.x);
    let shape = 1.0 - smoothstep(0.0, 1.0, away / radius);
    let seen = select(0.0, 1.0, two.y > 0.35) * smoothstep(0.03, 0.3, d.y);
    return tint * (shape * bright * share * share * seen);
}

// The dark plains of the moon, on a disk with the radius 1.
fn moon_face(p: vec2f) -> f32 {
    var spots = array<vec3f, 6>(
        vec3f(-0.35, 0.35, 0.34), vec3f(0.15, 0.42, 0.26), vec3f(0.42, 0.12, 0.24),
        vec3f(-0.52, -0.08, 0.34), vec3f(-0.12, -0.32, 0.22), vec3f(0.6, 0.38, 0.14));
    var dark = 0.0;
    for (var i = 0u; i < 6u; i++) {
        let spot = spots[i];
        dark += 0.34 * (1.0 - smoothstep(0.4 * spot.z, 1.25 * spot.z, distance(p, spot.xy)));
    }
    return 1.0 - min(dark, 0.45);
}

// What shows where nothing is, for a ray in the world.
fn light_behind(ray: vec3f) -> vec3f {
    let direction = sky_direction(ray);
    let level = scene.style.z * scene.environment.w;
    let place = sky_uv(direction);
    var color = sharp_sky(place);
    let stars = scene.disk_light.w;
    var inside = 0.0;
    if scene.disk.w > 0.0 {
        let soft = 0.75 * pixel_angle();
        let away = distance(direction, scene.disk.xyz);
        inside = 1.0 - smoothstep(scene.disk.w - soft, scene.disk.w + soft, away);
    }
    if stars > 0.0 {
        color += star_light(direction) * stars;
    }
    if inside > 0.0 {
        var face = 1.0;
        if stars > 0.0 {
            let side = normalize(cross(scene.disk.xyz, vec3f(0.0, 1.0, 0.0)));
            let top = cross(side, scene.disk.xyz);
            face = moon_face(vec2f(dot(direction, side), dot(direction, top)) / scene.disk.w);
        }
        color = mix(color, scene.disk_light.rgb * face, inside);
    }
    let land = land_light(direction, place.x);
    color = color * (1.0 - land.a) + land.rgb;
    if level > 0.0 {
        // Four taps hide the coarse texels of the blurred levels.
        var soft = vec3f(0.0);
        let width = 0.7 * exp2(level) / f32(textureDimensions(reflections).x);
        let side = normalize(cross(direction, vec3f(0.31, 0.87, 0.38)));
        let top = cross(side, direction);
        for (var i = 0u; i < 4u; i++) {
            let offset = vec2f(f32(i & 1u), f32(i >> 1u)) * 2.0 - 1.0;
            let tap = direction + (side * offset.x + top * offset.y) * width;
            soft += textureSampleLevel(reflections, smooth_sampler, tap, level).rgb * 0.25;
        }
        color = mix(color, soft, clamp(level, 0.0, 1.0));
    }
    return color * scene.environment.x;
}

@fragment
fn fs_background(in: Screen) -> Painted {
    let place = (in.uv * 2.0 - 1.0) * vec2f(1.0, -1.0);
    var lens = view.lens.xy;
    if is_flat_view() {
        lens = vec2f(0.45 * view.size.x * view.size.w, 0.45);
    }
    let ray = normalize(
        view.forward.xyz + view.right.xyz * place.x * lens.x + view.up.xyz * place.y * lens.y);
    return painted(light_behind(ray), 1.0);
}

// How much of an endless floor has turned into the background, by its distance.
fn floor_gone(world: vec3f) -> f32 {
    if is_flat_view() {
        return 0.0;
    }
    return smoothstep(scene.fade.x, scene.fade.y, distance(world, view.eye.xyz));
}
