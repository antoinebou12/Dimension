// The sky behind the scene, sharper than the picture that gives the light: with hills, a sun, a moon and
// stars.

// Catmull-Rom splines from five looks at the texture: Jimenez, "Filmic SMAA", 2016. Next to bright
// lamps and clouds they would go below zero, so the result stays between the darkest and the brightest.
// The first small picture of a sky has steps, so softer splines show it like a camera out of focus.
fn sharp_sky(uv: vec2f) -> vec4f {
    let size = vec2f(textureDimensions(backdrop));
    let place = vec2f(uv.x, uv.y / scene.land[3].y) * size;
    let middle = floor(place - 0.5) + 0.5;
    let f = place - middle;
    let coarse = step(size.x, 600.0);
    let g = 1.0 - f;
    let w0 = mix(f * (-0.5 + f * (1.0 - 0.5 * f)), g * g * g / 6.0, coarse);
    let w1 = mix(1.0 + f * f * (-2.5 + 1.5 * f), 2.0 / 3.0 - f * f * (1.0 - 0.5 * f), coarse);
    let w2 = mix(f * (0.5 + f * (2.0 - 1.5 * f)), 2.0 / 3.0 - g * g * (1.0 - 0.5 * g), coarse);
    let w3 = mix(f * f * (-0.5 + 0.5 * f), f * f * f / 6.0, coarse);
    let w12 = w1 + w2;
    let first = (middle - 1.0) / size;
    let last = (middle + 2.0) / size;
    let inner = (middle + w2 / w12) / size;
    let sides = vec4f(w12.x * w0.y, w0.x * w12.y, w3.x * w12.y, w12.x * w3.y);
    let here = sky_texel(inner);
    let above = sky_texel(vec2f(inner.x, first.y));
    let left = sky_texel(vec2f(first.x, inner.y));
    let right = sky_texel(vec2f(last.x, inner.y));
    let under = sky_texel(vec2f(inner.x, last.y));
    let sum = here * w12.x * w12.y
        + above * sides.x + left * sides.y + right * sides.z + under * sides.w;
    let color = sum / (w12.x * w12.y + dot(sides, vec4f(1.0)));
    let least = min(here, min(min(above, under), min(left, right)));
    let most = max(here, max(max(above, under), max(left, right)));
    return clamp(color, least, most);
}

fn sky_texel(uv: vec2f) -> vec4f {
    return textureSampleLevel(backdrop, sky_sampler, uv, 0.0);
}

// The sky without clouds.
fn clear_sky(d: vec3f, u: f32) -> vec3f {
    let first = 2.0 * scene.land[0].w + 1.5;
    let rows = f32(textureDimensions(ridges).y);
    let row = first + sqrt(max(d.y, 0.0)) * (rows - first - 0.5);
    return textureSampleLevel(ridges, sky_sampler, vec2f(u, row / rows), 0.0).rgb;
}

// Round lumps around zero that repeat `often` times per radian. Those smaller than a pixel are gone.
fn lumps(p: vec3f, often: f32) -> f32 {
    let more = 3.7 * often;
    let turned = vec3f(0.8 * p.x + 0.6 * p.z, p.y, 0.8 * p.z - 0.6 * p.x);
    let large = textureSampleLevel(cloud_noise, cloud_sampler, p * often, 0.0).r - 0.5;
    let small = textureSampleLevel(cloud_noise, cloud_sampler, turned * more, 0.0).r - 0.5;
    let seen = vec2f(1.0) - smoothstep(vec2f(0.05), vec2f(0.25), vec2f(often, more) * pixel_angle());
    return large * seen.x + 0.8 * small * seen.y;
}

// Clouds with borders and lumps that are finer than their picture, the smaller the farther away.
fn finer_clouds(d: vec3f, seen: vec4f, u: f32) -> vec4f {
    let height = scene.land[3].z;
    let cover = 1.0 - seen.a;
    if height <= 0.0 {
        return seen;
    }
    // Along the ray to the clouds, over a round earth.
    let earth = 6360.0;
    let rest = height * (2.0 * earth + height);
    let up = earth * max(d.y, 0.0);
    let away = rest / (sqrt(up * up + rest) + up);
    // Clouds far away keep their closed shape.
    let part = 1.0 - 0.8 * smoothstep(4.0 * height, 15.0 * height, away);
    let clear = clear_sky(d, u);
    // Sharper borders leave no veil around a cloud. A rest of it would be a line around the cloud.
    if cover < 0.004 {
        return mix(seen, vec4f(clear, 1.0), part);
    }
    let level = log2(max(away, 0.5) / scene.land[3].w);
    let often = exp2(floor(level));
    let between = fract(level);
    let to_side = scene.disk.xyz - d * dot(scene.disk.xyz, d);
    let toward = d + to_side * (0.006 / max(length(to_side), 0.2));
    let here = mix(lumps(d, often), lumps(d, 2.0 * often), between);
    let there = mix(lumps(toward, often), lumps(toward, 2.0 * often), between);
    let edge = 4.0 * cover * (1.0 - cover);
    let moved = (cover + 0.7 * here * sqrt(edge) - 0.5) * (1.0 + 1.2 * edge) + 0.5;
    let now = clamp(moved, 0.0, 1.0) * smoothstep(0.0, 0.06, cover);
    let own = max(seen.rgb - clear * seen.a, vec3f(0.0));
    let shade = clamp(1.0 + scene.land[4].z * (here - there), 0.4, 1.8);
    let change = min(now / max(cover, 0.03), 4.0) * shade;
    let color = seen.rgb + clear * (cover - now) + own * (change - 1.0);
    return mix(seen, vec4f(max(color, vec3f(0.0)), 1.0 - now), part);
}

// Trees on the closest hills, one row above the other: their light and their share of the pixel. `sun`
// and `soft` are the light on them, and `top` is the height of the hill.
fn forest(d: vec3f, turn: f32, up: f32, foot: f32, top: f32, sun: vec3f, soft: vec3f) -> vec4f {
    let wide = 0.0034;
    let gap = 0.0021;
    let pixel = pixel_angle();
    let right = normalize(vec3f(-d.z, 0.0, d.x));
    let first = floor((up - foot) / gap) - 4.0;
    let ground = 1.0 - smoothstep(-0.6 * pixel, 0.6 * pixel, up - top);
    let patches = grain(vec2f(24.0 * turn, 70.0 * up));
    let growth = 0.35 * grain(vec2f(55.0 * turn, 3.0));
    var light = vec3f(0.0);
    var open = 1.0;
    // The rows in front come first.
    for (var i = 0; i < 15; i++) {
        let row = first + f32(i / 3);
        if row < 0.0 || open < 0.02 {
            continue;
        }
        let shift = dice(vec3i(i32(row), 0, 3)).x + 0.37 * row;
        let cell = floor(turn / wide + shift + 0.5) + f32(i % 3) - 1.0;
        let one = dice(vec3i(i32(cell), i32(row), 1));
        let tall = 0.0064 * (0.45 + 0.75 * one.y * one.y + growth);
        let base = foot + (row + 0.6 * (one.z - 0.5)) * gap;
        let part = (up - base) / tall;
        if base > top || part >= 1.0 {
            continue;
        }
        let side = (turn / wide + shift - cell - 0.5 * (one.x - 0.5)) / (0.62 + 0.25 * one.z);
        let half_width = sqrt(1.0 - pow(max(part, 0.0), 2.2));
        let share = open * clamp((half_width - abs(side)) * 0.7 * wide / pixel + 0.5, 0.0, 1.0);
        let round = right * (0.9 * clamp(side, -1.0, 1.0));
        let normal = normalize(round + vec3f(0.0, 0.25 + 0.9 * clamp(part, 0.0, 1.0), 0.0) - 0.55 * d);
        let facing = max(dot(normal, scene.disk.xyz), 0.0);
        let deep = 0.3 + 0.7 * smoothstep(-0.4, 0.8, part);
        let tint = 1.25 * (0.55 + 0.6 * dice(vec3i(i32(cell), i32(row), 9)).y + 0.7 * patches);
        light += share * deep * tint * (sun * facing + soft);
        open -= share;
    }
    light += open * ground * 0.35 * soft;
    return vec4f(light, 1.0 - open * (1.0 - ground));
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
    // The highest trees are lower than this.
    let trees = 0.011;
    if hills == 0 || up > scene.land[2].w + trees + 4.0 * soft {
        return vec4f(0.0);
    }
    let rows = f32(textureDimensions(ridges).y);
    let haze = textureSampleLevel(ridges, sky_sampler, vec2f(u, (2.0 * f32(hills) + 0.5) / rows), 0.0).rgb;
    let end = scene.land[1].w;
    let foot = -scene.land[3].x / end;
    let mist = scene.land[4].x;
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
        var part = open * smoothstep(-border, border, far.w - up);
        // Trees smaller than a pixel would flicker.
        let shows_trees = select(0.0, 1.0 - smoothstep(0.3, 0.9, pixel_angle() / 0.0034), i == 0);
        if shows_trees > 0.0 && up > foot - soft && up < far.w + trees {
            let left = exp(-scene.land[2].rgb * end);
            let dim = max(far.rgb - haze * (1.0 - left), vec3f(0.0));
            let wood = forest(d, turn, up, foot, far.w, lit.rgb, dim);
            light += open * shows_trees * (wood.rgb + wood.a * haze * (1.0 - left));
            open *= 1.0 - shows_trees * wood.a;
            part *= 1.0 - shows_trees;
        }
        if part > 0.0 {
            let shift = 17.0 * f32(i);
            let rough = grain(vec2f(34.0 * turn + shift, 90.0 * up)) - 0.5;
            let fine = (grain(vec2f(260.0 * turn, 620.0 * up + shift)) - 0.5) * detail;
            // The slope of the top says less and less about places further down.
            let slope = lit.w * exp(-30.0 * max(far.w - up, 0.0));
            let bumps = right * (-slope - 1.7 * rough - 1.2 * fine);
            let normal = normalize(bumps + vec3f(0.0, 1.0, 0.0) - 0.7 * d);
            let facing = max(dot(normal, scene.disk.xyz), 0.0);
            let spots = 1.0 + (0.35 * rough + 0.45 * fine) / f32(i + 1);
            light += part * spots * (far.rgb + lit.rgb * facing);
            open -= part;
        }
        if i == 0 {
            let thick = mist * exp(min(foot - up, 0.0) / scene.land[4].y);
            light = mix(light, haze * (1.0 - open), thick);
        }
        if open < 0.004 {
            break;
        }
    }
    let below = smoothstep(-soft, soft, foot - up);
    if below > 0.0 {
        let away = min(scene.land[3].x / max(-up, 1e-5), end);
        // Fields that are smaller than a pixel would flicker.
        let deep = away * away / scene.land[3].x * pixel_angle();
        let fields = grain(d.xz / ahead * away * 1.7) - 0.5;
        let spots = 1.0 + 0.3 * fields * (1.0 - smoothstep(0.1, 0.5, deep));
        let ground = mix(scene.land[0].rgb, scene.land[1].rgb, smoothstep(0.4 * end, end, away));
        let left = exp(-scene.land[2].rgb * away) * (1.0 - mist * smoothstep(0.2 * end, end, away));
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
    let seen = finer_clouds(direction, sharp_sky(place), place.x);
    var color = seen.rgb;
    let stars = scene.disk_light.w;
    var inside = 0.0;
    if scene.disk.w > 0.0 {
        let soft = 0.75 * pixel_angle();
        let away = distance(direction, scene.disk.xyz);
        inside = 1.0 - smoothstep(scene.disk.w - soft, scene.disk.w + soft, away);
    }
    if stars > 0.0 {
        color += star_light(direction) * (stars * seen.a);
    }
    if inside > 0.0 {
        var face = 1.0;
        if stars > 0.0 {
            let side = normalize(cross(scene.disk.xyz, vec3f(0.0, 1.0, 0.0)));
            let top = cross(side, scene.disk.xyz);
            face = moon_face(vec2f(dot(direction, side), dot(direction, top)) / scene.disk.w);
        }
        color = mix(color, scene.disk_light.rgb * face, inside * seen.a);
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
