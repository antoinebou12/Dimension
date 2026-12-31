struct Finish {
    // Tone map, exposure as a factor, strength of the glow, pixels per block of pixel art.
    curve: vec4f,
    // sRGB colors behind the scene, and 1 for borders.
    top: vec4f,
    // And 1 for paper.
    bottom: vec4f,
}

@group(0) @binding(1) var<uniform> finish: Finish;
@group(0) @binding(2) var picture: texture_2d<f32>;
@group(0) @binding(3) var picture_sampler: sampler;
@group(0) @binding(4) var coverage_map: texture_2d<f32>;
@group(0) @binding(5) var glow_map: texture_2d<f32>;
@group(0) @binding(6) var overlay_map: texture_2d<f32>;
@group(0) @binding(7) var geometry_map: texture_2d<f32>;

fn brightness(c: vec3f) -> f32 {
    return dot(c, vec3f(0.2126, 0.7152, 0.0722));
}

// Glow: Jimenez, "Next Generation Post Processing in Call of Duty: Advanced Warfare".
@fragment
fn fs_glow_start(in: Screen) -> @location(0) vec4f {
    let step = vec2f(dpdx(in.uv.x), abs(dpdy(in.uv.y))) * 0.5;
    var sum = vec3f(0.0);
    var weights = 0.0;
    for (var i = 0u; i < 4u; i++) {
        let offset = vec2f(f32(i & 1u), f32(i >> 1u)) * 2.0 - 1.0;
        let c = textureSampleLevel(picture, picture_sampler, in.uv + offset * step, 0.0).rgb
            * finish.curve.y;
        let bright = max(c.r, max(c.g, c.b));
        let over = max(bright - 1.0, 0.0);
        let light = min(c * over / max(bright, 1e-4), vec3f(60.0));
        let weight = 1.0 / (1.0 + brightness(light));
        sum += light * weight;
        weights += weight;
    }
    return vec4f(sum / weights, 1.0);
}

@fragment
fn fs_glow_down(in: Screen) -> @location(0) vec4f {
    let step = vec2f(dpdx(in.uv.x), abs(dpdy(in.uv.y))) * 0.5;
    var sum = textureSampleLevel(picture, picture_sampler, in.uv, 0.0).rgb * 0.125;
    for (var i = 0u; i < 4u; i++) {
        let corner = vec2f(f32(i & 1u), f32(i >> 1u)) * 2.0 - 1.0;
        let edge = select(vec2f(corner.x, 0.0), vec2f(0.0, corner.x), i > 1u);
        sum += textureSampleLevel(picture, picture_sampler, in.uv + corner * step, 0.0).rgb * 0.125;
        sum += textureSampleLevel(picture, picture_sampler, in.uv + corner * step * 2.0, 0.0).rgb * 0.03125;
        sum += textureSampleLevel(picture, picture_sampler, in.uv + edge * step * 2.0, 0.0).rgb * 0.0625;
    }
    return vec4f(sum, 1.0);
}

@fragment
fn fs_glow_up(in: Screen) -> @location(0) vec4f {
    let step = vec2f(dpdx(in.uv.x), abs(dpdy(in.uv.y))) * 2.0;
    var sum = vec3f(0.0);
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            let weight = f32((2 - abs(x)) * (2 - abs(y))) / 16.0;
            let at = in.uv + vec2f(f32(x), f32(y)) * step;
            sum += textureSampleLevel(picture, picture_sampler, at, 0.0).rgb * weight;
        }
    }
    return vec4f(sum, 1.0);
}

// Fit by Krzysztof Narkowicz.
fn aces(x: vec3f) -> vec3f {
    return x * (2.51 * x + 0.03) / (x * (2.43 * x + 0.59) + 0.14);
}

// Troy Sobotka's AgX in the polynomial form of Benjamin Wrensch.
fn agx(color: vec3f) -> vec3f {
    let inset = mat3x3f(
        0.842479062253094, 0.0423282422610123, 0.0423756549057051,
        0.0784335999999992, 0.878468636469772, 0.0784336,
        0.0792237451477643, 0.0791661274605434, 0.879142973793104);
    let outset = mat3x3f(
        1.19687900512017, -0.0528968517574562, -0.0529716355144438,
        -0.0980208811401368, 1.15190312990417, -0.0980434501171241,
        -0.0990297440797205, -0.0989611768448433, 1.15107367264116);
    let stops = clamp(log2(max(inset * color, vec3f(1e-10))), vec3f(-12.47393), vec3f(4.026069));
    let x = (stops + 12.47393) / 16.499999;
    let x2 = x * x;
    let x4 = x2 * x2;
    let curve = 15.5 * x4 * x2 - 40.14 * x4 * x + 31.96 * x4 - 6.868 * x2 * x + 0.4298 * x2
        + 0.1191 * x - 0.00232;
    return pow(max(outset * curve, vec3f(0.0)), vec3f(2.2));
}

// Khronos PBR Neutral.
fn neutral(color: vec3f) -> vec3f {
    let least = min(color.r, min(color.g, color.b));
    let c = color - select(0.04, least - 6.25 * least * least, least < 0.08);
    let peak = max(c.r, max(c.g, c.b));
    if peak < 0.76 {
        return c;
    }
    let new_peak = 1.0 - 0.0576 / (peak - 0.52);
    let gray = 1.0 - 1.0 / (0.15 * (peak - new_peak) + 1.0);
    return mix(c * new_peak / peak, vec3f(new_peak), gray);
}

fn tone_mapped(color: vec3f) -> vec3f {
    let c = max(color, vec3f(0.0));
    switch u32(finish.curve.x + 0.5) {
        case 1u: {
            return c / (1.0 + c);
        }
        case 2u: {
            return aces(c);
        }
        case 3u: {
            return agx(c);
        }
        case 4u: {
            return neutral(c);
        }
        default: {
            return c;
        }
    }
}

// Borders where the distance or the direction of the surface jumps, and their kind.
fn border(at: vec2i) -> vec2f {
    let last = vec2i(textureDimensions(geometry_map)) - 1;
    let here = textureLoad(geometry_map, at, 0);
    let depth = here.z + here.w;
    let normal = decode_normal(here.xy);
    var kind = border_of(here.xy);
    var edge = 0.0;
    for (var i = 0u; i < 8u; i++) {
        let angle = f32(i) * PI / 4.0;
        let offset = vec2i(round(vec2f(cos(angle), sin(angle)) * 1.4));
        let there = textureLoad(geometry_map, clamp(at + offset, vec2i(0), last), 0);
        kind = max(kind, border_of(there.xy));
        let nearer = min(depth, there.z + there.w);
        let gap = abs(there.z + there.w - depth) / nearer;
        let facing = max(abs(normal.z), 0.15);
        let bend = 1.0 - dot(normal, decode_normal(there.xy));
        let bent = select(0.0, smoothstep(0.25, 0.6, bend), max(depth, there.z + there.w) < FAR_AWAY * 0.9);
        edge += max(smoothstep(0.02, 0.05, gap * facing), bent);
    }
    return vec2f(clamp(edge / 3.0, 0.0, 1.0), kind);
}

// The picture without the overlay, as colors of the screen.
fn finished(at: vec2i, uv: vec2f) -> vec3f {
    let cover = textureLoad(coverage_map, at, 0).rg;
    let covered = clamp(cover.r, 0.0, 1.0);
    let lit = textureLoad(picture, at, 0).rgb / max(covered, 1e-3);
    let glow = textureSampleLevel(glow_map, picture_sampler, uv, 0.0).rgb * finish.curve.z;
    let as_seen = clamp(cover.g / max(covered, 1e-3), 0.0, 1.0);
    let seen = mix(tone_mapped(lit * finish.curve.y + glow), lit, as_seen);
    var color = to_srgb(seen) * covered + to_srgb(tone_mapped(glow)) * (1.0 - covered);
    var behind = mix(finish.top.rgb, finish.bottom.rgb, smoothstep(0.0, 1.0, uv.y));
    if finish.bottom.w > 0.5 {
        behind *= 0.985 + 0.03 * gradient_noise(vec2f(at) * 0.5);
    }
    color += behind * (1.0 - covered);
    if finish.top.w > 0.5 {
        let edge = border(at);
        if edge.y > 1.5 {
            color = mix(color, vec3f(0.92, 0.96, 1.0), 0.9 * edge.x);
        } else if edge.y > 0.5 {
            color *= 1.0 - 0.92 * edge.x;
        }
    }
    return color;
}

// Large pixels in few colors, with the pattern of Bayer, "An Optimum Method for Two-Level Rendition of
// Continuous-Tone Pictures", 1973, between them.
fn pixel_art(at: vec2i, block: i32) -> vec3f {
    let cell = at / block;
    let last = vec2i(view.size.xy) - 1;
    var sum = vec3f(0.0);
    for (var i = 0; i < 4; i++) {
        let inside = (vec2i(i & 1, i >> 1u) * 2 + 1) * block / 4;
        let place = min(cell * block + inside, last);
        sum += finished(place, (vec2f(place) + 0.5) * view.size.zw) * 0.25;
    }
    let x = vec2u(cell);
    let bits = (((x.x ^ x.y) & 1u) << 3u) | ((x.y & 1u) << 2u) | (((x.x ^ x.y) & 2u)) | ((x.y & 2u) >> 1u);
    let threshold = (f32(bits) + 0.5) / 16.0 - 0.5;
    let steps = 7.0;
    return floor(clamp(sum, vec3f(0.0), vec3f(1.0)) * steps + 0.5 + 0.7 * threshold) / steps;
}

@fragment
fn fs_compose(in: Screen) -> @location(0) vec4f {
    let at = vec2i(in.position.xy);
    let block = i32(finish.curve.w + 0.5);
    var color: vec3f;
    if block > 1 {
        color = pixel_art(at, block);
    } else {
        color = finished(at, in.uv) + (gradient_noise(in.position.xy) - 0.5) / 255.0;
    }
    let overlay = textureLoad(overlay_map, at, 0);
    return vec4f(color * (1.0 - overlay.a) + overlay.rgb, 1.0);
}

@fragment
fn fs_copy(in: Screen) -> @location(0) vec4f {
    return textureLoad(picture, vec2i(in.position.xy), 0);
}

fn tone_at(uv: vec2f) -> f32 {
    return dot(textureSampleLevel(picture, picture_sampler, uv, 0.0).rgb, vec3f(0.299, 0.587, 0.114));
}

// Lottes, FXAA 3.11, quality version.
@fragment
fn fs_smooth(in: Screen) -> @location(0) vec4f {
    let texel = view.size.zw;
    let uv = in.uv;
    let color = textureSampleLevel(picture, picture_sampler, uv, 0.0);
    let middle = tone_at(uv);
    let north = tone_at(uv + vec2f(0.0, -1.0) * texel);
    let south = tone_at(uv + vec2f(0.0, 1.0) * texel);
    let west = tone_at(uv + vec2f(-1.0, 0.0) * texel);
    let east = tone_at(uv + vec2f(1.0, 0.0) * texel);
    let high = max(middle, max(max(north, south), max(west, east)));
    let low = min(middle, min(min(north, south), min(west, east)));
    let range = high - low;
    if range < max(0.0312, high * 0.125) {
        return color;
    }
    let nw = tone_at(uv + vec2f(-1.0, -1.0) * texel);
    let ne = tone_at(uv + vec2f(1.0, -1.0) * texel);
    let sw = tone_at(uv + vec2f(-1.0, 1.0) * texel);
    let se = tone_at(uv + vec2f(1.0, 1.0) * texel);
    let flat_edge = abs(nw + ne - 2.0 * north) + 2.0 * abs(west + east - 2.0 * middle)
        + abs(sw + se - 2.0 * south);
    let steep_edge = abs(nw + sw - 2.0 * west) + 2.0 * abs(north + south - 2.0 * middle)
        + abs(ne + se - 2.0 * east);
    let is_flat = flat_edge >= steep_edge;

    let before = select(west, north, is_flat);
    let after = select(east, south, is_flat);
    let rise_before = abs(before - middle);
    let rise_after = abs(after - middle);
    var across = select(texel.x, texel.y, is_flat);
    var side = after;
    if rise_before >= rise_after {
        across = -across;
        side = before;
    }
    let edge_tone = 0.5 * (side + middle);
    let steepness = 0.25 * max(rise_before, rise_after);
    let along = select(vec2f(0.0, texel.y), vec2f(texel.x, 0.0), is_flat);
    let start = uv + select(vec2f(across, 0.0), vec2f(0.0, across), is_flat) * 0.5;

    var end_a = 0.0;
    var end_b = 0.0;
    var stride_a = 0.0;
    var stride_b = 0.0;
    var done_a = false;
    var done_b = false;
    for (var i = 0; i < 10; i++) {
        let stride = select(select(1.0, 2.0, i > 3), 4.0, i > 7);
        if !done_a {
            stride_a += stride;
            end_a = tone_at(start - along * stride_a) - edge_tone;
            done_a = abs(end_a) >= steepness;
        }
        if !done_b {
            stride_b += stride;
            end_b = tone_at(start + along * stride_b) - edge_tone;
            done_b = abs(end_b) >= steepness;
        }
        if done_a && done_b {
            break;
        }
    }
    let nearest = min(stride_a, stride_b);
    let end_tone = select(end_b, end_a, stride_a < stride_b);
    let crosses = (end_tone < 0.0) != (middle - edge_tone < 0.0);
    let shift = select(0.0, 0.5 - nearest / (stride_a + stride_b), crosses);

    let mean = (2.0 * (north + south + west + east) + nw + ne + sw + se) / 12.0;
    let blend = smoothstep(0.0, 1.0, clamp(abs(mean - middle) / range, 0.0, 1.0));
    let offset = max(shift, blend * blend * 0.6) * across;
    let place = uv + select(vec2f(offset, 0.0), vec2f(0.0, offset), is_flat);
    return textureSampleLevel(picture, picture_sampler, place, 0.0);
}
