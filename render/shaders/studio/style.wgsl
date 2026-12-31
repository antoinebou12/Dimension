// Drawings instead of photographs. They keep one number per place, how much light arrives, and turn
// it into strokes, dots or washes. Their colors are colors of the screen and skip the tone map.

// How the texture coordinates change per pixel.
struct Pixel {
    across: vec2f,
    down: vec2f,
}

struct Drawn {
    color: vec3f,
    opacity: f32,
}

fn is_drawn() -> bool {
    return shading() >= SHADING_GOOCH;
}

fn random_at(cell: vec2f) -> f32 {
    return fract(sin(dot(cell, vec2f(12.9898, 78.233))) * 43758.547);
}

fn soft_noise(p: vec2f) -> f32 {
    let cell = floor(p);
    let f = p - cell;
    let s = f * f * (3.0 - 2.0 * f);
    let top = mix(random_at(cell), random_at(cell + vec2f(1.0, 0.0)), s.x);
    let bottom = mix(random_at(cell + vec2f(0.0, 1.0)), random_at(cell + vec2f(1.0, 1.0)), s.x);
    return mix(top, bottom, s.y);
}

fn grain(p: vec2f) -> f32 {
    return 0.55 * soft_noise(p) + 0.3 * soft_noise(p * 2.1 + 7.3) + 0.15 * soft_noise(p * 4.3 + 3.1);
}

// Lines across `way` that stick to the texture and keep their distance on the screen. When the surface
// comes closer, a new line grows between two old ones: Praun et al., "Real-Time Hatching", 2001.
fn strokes(uv: vec2f, pixel: Pixel, way: vec2f, spacing: f32, width: f32) -> f32 {
    let change = length(vec2f(dot(pixel.across, way), dot(pixel.down, way)));
    let level = -log2(max(change * spacing, 1e-9));
    let whole = floor(level);
    let along = dot(uv, vec2f(-way.y, way.x)) * exp2(whole);
    let wobble = 0.16 * (soft_noise(vec2f(along * 0.7, whole)) - 0.5);
    let place = dot(uv, way) * exp2(whole + 1.0) + wobble;
    let line = floor(place + 0.5);
    let is_old = fract(line * 0.5) < 0.25;
    let pixels = abs(place - line) / max(change * exp2(whole + 1.0), 1e-9);
    let press = 0.65 + 0.7 * soft_noise(vec2f(along * 1.3, line * 7.7));
    let reach = 0.5 * width * press * select(level - whole, 1.0, is_old);
    return clamp(reach - pixels + 0.5, 0.0, 1.0) * step(0.02, reach);
}

// The picture of a white matte surface under `arriving` light, painted with the color `base`.
fn drawn_color(
    s: Surface, base: vec3f, arriving: vec3f, uv: vec2f, change: Pixel, at: vec2f,
) -> Drawn {
    let kind = shading();
    let tone = 1.0 - exp(-1.5 * dot(arriving, vec3f(0.2126, 0.7152, 0.0722)));
    let n_v = clamp(dot(s.normal, s.to_eye), 0.0, 1.0);
    var place = uv;
    var pixel = change;
    // Without texture coordinates, the strokes stick to the picture.
    if dot(pixel.across, pixel.across) + dot(pixel.down, pixel.down) < 1e-14 {
        place = at / 256.0;
        pixel = Pixel(vec2f(1.0 / 256.0, 0.0), vec2f(0.0, 1.0 / 256.0));
    }
    let ratio = max(view.right.w, 0.5);
    let paper = vec3f(0.93, 0.905, 0.85) * (0.97 + 0.06 * grain(at / (1.6 * ratio)));
    if kind == SHADING_GOOCH {
        // Gooch et al., "A Non-Photorealistic Lighting Model for Automatic Technical Illustration".
        let cool = vec3f(0.02, 0.06, 0.30) + 0.30 * base;
        let warm = vec3f(0.36, 0.27, 0.05) + 0.62 * base;
        let shine = pow(n_v, 40.0) * smoothstep(0.6, 0.95, tone) * 0.35;
        return Drawn(mix(cool, warm, smoothstep(0.05, 0.85, tone)) + shine, 1.0);
    }
    if kind == SHADING_HATCHING {
        let dark = 1.0 - tone;
        let gap = 7.0 * ratio;
        let first = 3.4 * ratio * smoothstep(0.18, 0.6, dark);
        let second = 3.0 * ratio * smoothstep(0.45, 0.8, dark);
        let third = 3.4 * ratio * smoothstep(0.68, 1.0, dark);
        var ink = strokes(place, pixel, vec2f(0.8, 0.6), gap, first);
        ink = max(ink, strokes(place, pixel, vec2f(-0.6, 0.8), gap, second));
        ink = max(ink, strokes(place, pixel, vec2f(0.0, 1.0), gap, third));
        let sheet = paper * mix(vec3f(1.0), base, 0.25);
        return Drawn(mix(sheet, vec3f(0.035, 0.03, 0.04), 0.88 * ink), 1.0);
    }
    if kind == SHADING_INK {
        // Pigment that lets the paper shine through, in washes with uneven borders: after Bousseau
        // et al., "Interactive Watercolor Rendering with Temporal Coherence and Abstraction", 2006.
        let blots = grain(place * 9.0) - 0.5;
        let wet = 1.0 - tone + 0.22 * blots;
        let wash = 0.30 + 0.32 * smoothstep(0.30, 0.36, wet) + 0.36 * smoothstep(0.55, 0.60, wet)
            + 0.45 * smoothstep(0.80, 0.84, wet);
        let pool = 0.5 * pow(1.0 - n_v, 3.0) + 0.35 * blots
            + 0.25 * (grain(at / (2.4 * ratio)) - 0.5);
        let pigment = clamp(base, vec3f(0.02), vec3f(0.98));
        return Drawn(paper * pow(pigment, vec3f(max(1.15 * (wash + pool), 0.05))), 1.0);
    }
    if kind == SHADING_HALFTONE {
        let cell = 7.0 * ratio;
        let turned = vec2f(at.x + at.y, at.y - at.x) * 0.70710678 / cell;
        let away = length(fract(turned) - 0.5) * cell;
        let radius = 0.77 * cell * sqrt(clamp(0.92 - tone, 0.0, 0.8));
        let share = clamp(radius - away + 0.5, 0.0, 1.0);
        let light = mix(base, vec3f(1.0), 0.18) * (0.72 + 0.28 * step(0.42, tone));
        return Drawn(mix(light, base * base * 0.35, share), 1.0);
    }
    if kind == SHADING_XRAY {
        let edge = pow(1.0 - n_v, 2.2);
        let glow = mix(vec3f(0.30, 0.68, 1.0), base, 0.3);
        return Drawn(glow * (0.55 + 0.6 * edge), 0.07 + 0.8 * edge);
    }
    // Blueprint: white lines on blue paper.
    let sheet = vec3f(0.018, 0.075, 0.235) * (0.94 + 0.12 * grain(at / (1.6 * ratio)));
    let shade = strokes(place, pixel, vec2f(0.7071, 0.7071), 9.0 * ratio, 0.9 * ratio);
    let dark = smoothstep(0.35, 0.75, 1.0 - tone);
    return Drawn(sheet * (0.85 + 0.75 * tone) + 0.16 * shade * dark, 1.0);
}
