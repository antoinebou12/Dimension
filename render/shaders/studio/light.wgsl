struct Light {
    // Place, and the kind: 0 sun, 1 point, 2 spot.
    position: vec4f,
    // Direction in which it shines, and 1 / range².
    direction: vec4f,
    // Color times intensity, and the first shadow tile or -1.
    color: vec4f,
    // Scale and offset of the cone.
    cone: vec4f,
}

struct Scene {
    // Strength, cosine and sine of the turn, last level of the reflections.
    environment: vec4f,
    // Shading, power of the occlusion, blur of the background, number of lights.
    style: vec4f,
    // Softness in texels, size of a texel of the atlas.
    shadow: vec4f,
    // Size of a shadow texel in the world, at distance 1 for spots.
    shadow_texels: vec4f,
    // Light of the strongest lamp in the sky divided by pi, and 1 if the first two tiles are its own.
    key: vec4f,
    // Direction to the sun or the moon in the sky, and the angle to its border. 0 for none.
    disk: vec4f,
    // Its light, and the brightness of the stars.
    disk_light: vec4f,
    // Distances at which an endless floor begins to fade and is gone, and 1 if it fades into the sky.
    fade: vec4f,
    shadow_tiles: array<vec4f, 4>,
    // Direction to the sun and 1, or place of a spot and 2. 0 for unused tiles.
    shadow_sources: array<vec4f, 4>,
    shadow_matrices: array<mat4x4f, 4>,
    harmonics: array<vec4f, 9>,
    // The plain and the hills in the background, with lengths in kilometers: its light close to the
    // eye and the number of rows of hills, its light at its end and how far that is, what the air loses
    // per kilometer and the highest top, the height of the eye, the share of the sky in `backdrop`, the
    // height of the clouds or 0 and where their lumps repeat, the mist at the end, how high it is, and
    // how much light and shadow is on the lumps.
    land: array<vec4f, 5>,
    lights: array<Light, 16>,
}

@group(0) @binding(1) var<uniform> scene: Scene;
@group(0) @binding(2) var shadow_atlas: texture_depth_2d;
@group(0) @binding(3) var shadow_sampler: sampler_comparison;
@group(0) @binding(4) var reflections: texture_cube<f32>;
@group(0) @binding(5) var sky: texture_2d<f32>;
@group(0) @binding(6) var brdf_table: texture_2d<f32>;
@group(0) @binding(7) var smooth_sampler: sampler;
@group(0) @binding(8) var sky_sampler: sampler;
@group(0) @binding(9) var occlusion: texture_2d<f32>;
@group(0) @binding(10) var geometry: texture_2d<f32>;
@group(0) @binding(11) var behind: texture_2d<f32>;
@group(0) @binding(12) var thickness: texture_2d<f32>;
// The air and the clouds, sharper than `sky`, with the share of the light behind the clouds.
@group(0) @binding(13) var backdrop: texture_2d<f32>;
// Two rows per row of hills: light without the sun and height of the top, light of the sun and slope of
// the top. Then a row for the light of the haze, and with clouds, the clear sky from the horizon up.
@group(0) @binding(14) var ridges: texture_2d<f32>;
@group(0) @binding(15) var cloud_noise: texture_3d<f32>;
@group(0) @binding(16) var cloud_sampler: sampler;

const SHADING_PBR: u32 = 0u;
const SHADING_MATTE: u32 = 1u;
const SHADING_PHONG: u32 = 2u;
const SHADING_TOON: u32 = 3u;
const SHADING_CLAY: u32 = 4u;
const SHADING_FLAT: u32 = 5u;
const SHADING_ALBEDO: u32 = 6u;
const SHADING_NORMALS: u32 = 7u;
const SHADING_DEPTH: u32 = 8u;
const SHADING_ROUGHNESS: u32 = 9u;
const SHADING_METALLIC: u32 = 10u;
const SHADING_UV: u32 = 11u;
const SHADING_ID: u32 = 12u;
const SHADING_ENVIRONMENT: u32 = 13u;
const SHADING_GOOCH: u32 = 14u;
const SHADING_HATCHING: u32 = 15u;
const SHADING_INK: u32 = 16u;
const SHADING_HALFTONE: u32 = 17u;
const SHADING_XRAY: u32 = 18u;
const SHADING_BLUEPRINT: u32 = 19u;

struct Surface {
    world: vec3f,
    normal: vec3f,
    // Normal without the normal map.
    smooth_normal: vec3f,
    // From the surface to the eye.
    to_eye: vec3f,
    base: vec3f,
    metallic: f32,
    roughness: f32,
    emissive: vec3f,
    coat: f32,
    coat_roughness: f32,
    // Share of the surrounding light that arrives.
    open: f32,
    // The same for the lamps with shadows.
    shadows: vec3f,
    // Share of the sun that the relief of the surface itself blocks.
    dark: f32,
}

struct Lit {
    diffuse: vec3f,
    specular: vec3f,
}

// The shading of the object that is drawn. Entry points of meshes set it.
var<private> own_shading: i32 = -1;

fn shading() -> u32 {
    if own_shading >= 0 {
        return u32(own_shading);
    }
    return u32(scene.style.x + 0.5);
}

fn light_count() -> i32 {
    return i32(scene.style.w + 0.5);
}

fn strongest(c: vec3f) -> f32 {
    return max(c.r, max(c.g, c.b));
}

fn sky_direction(d: vec3f) -> vec3f {
    let c = scene.environment.y;
    let s = scene.environment.z;
    return vec3f(c * d.x - s * d.z, d.y, s * d.x + c * d.z);
}

fn sky_uv(d: vec3f) -> vec2f {
    return vec2f(0.5 + atan2(d.x, -d.z) / (2.0 * PI), acos(clamp(d.y, -1.0, 1.0)) / PI);
}

// Irradiance divided by pi, so that a white sky gives 1.
fn sky_light(normal: vec3f) -> vec3f {
    let n = sky_direction(normal);
    let sum = scene.harmonics[0].rgb
        + scene.harmonics[1].rgb * n.y
        + scene.harmonics[2].rgb * n.z
        + scene.harmonics[3].rgb * n.x
        + scene.harmonics[4].rgb * (n.x * n.y)
        + scene.harmonics[5].rgb * (n.y * n.z)
        + scene.harmonics[6].rgb * (3.0 * n.z * n.z - 1.0)
        + scene.harmonics[7].rgb * (n.x * n.z)
        + scene.harmonics[8].rgb * (n.x * n.x - n.y * n.y);
    return max(sum, vec3f(0.0)) * scene.environment.x;
}

// The harmonics do not know what is in the way, so the light of the strongest lamp is taken out again
// in its shadow.
fn sky_light_in_shadow(normal: vec3f, lit: f32) -> vec3f {
    let whole = sky_light(normal);
    let facing = max(dot(normal, scene.shadow_sources[1].xyz), 0.0);
    return max(whole - scene.key.rgb * (facing * (1.0 - lit) * scene.key.w), 0.2 * whole);
}

fn sky_reflection(direction: vec3f, roughness: f32) -> vec3f {
    let level = roughness * scene.environment.w;
    let place = sky_direction(direction);
    var color = textureSampleLevel(reflections, smooth_sampler, place, level).rgb;
    if roughness < 0.12 {
        // The picture itself is sharper than the cube.
        let sharp = textureSampleLevel(sky, sky_sampler, sky_uv(place), 0.0).rgb;
        color = mix(sharp, color, smoothstep(0.04, 0.12, roughness));
    }
    return color * scene.environment.x;
}

fn shadow_in_tile(tile: i32, world: vec3f, normal: vec3f, to_light: vec3f) -> f32 {
    var texel = scene.shadow_texels[tile];
    if tile >= 2 {
        texel *= max((scene.shadow_matrices[tile] * vec4f(world, 1.0)).w, 0.0);
    }
    let softness = scene.shadow.x * select(1.0, 1.6, tile < 2 && scene.key.w > 0.5);
    let cosine = dot(normal, to_light);
    let slope = sqrt(clamp(1.0 - cosine * cosine, 0.0, 1.0));
    let lifted = world
        + (normal * slope * (softness + 1.5) + to_light * (0.5 + 0.5 * softness)) * texel;
    let clip = scene.shadow_matrices[tile] * vec4f(lifted, 1.0);
    if clip.w <= 0.0 {
        return 1.0;
    }
    let place = clip.xyz / clip.w;
    if max(abs(place.x), abs(place.y)) >= 1.0 {
        return 1.0;
    }
    let area = scene.shadow_tiles[tile];
    let texel_uv = scene.shadow.yz;
    let middle = area.xy + (place.xy * vec2f(0.5, -0.5) + 0.5) * area.zw;
    let low = area.xy + texel_uv;
    let high = area.xy + area.zw - texel_uv;
    let depth = clamp(place.z, 0.0, 1.0);
    var lit = 0.0;
    for (var y = 0; y < 4; y++) {
        for (var x = 0; x < 4; x++) {
            let offset = (vec2f(f32(x), f32(y)) - 1.5) * texel_uv * softness * 0.7;
            lit += textureSampleCompareLevel(
                shadow_atlas, shadow_sampler, clamp(middle + offset, low, high), depth);
        }
    }
    return lit / 16.0;
}

// Light that arrives from the sun and from the two spots with shadows. One loop outside of all others,
// because Direct3D needs many seconds to compile the filter inside of the loop over the lights.
fn shadows_at(world: vec3f, normal: vec3f) -> vec3f {
    var lit = vec3f(0.0);
    var far = 1.0;
    for (var tile = 0; tile < 4; tile++) {
        let source = scene.shadow_sources[tile];
        var share = 1.0;
        if tile == 0 {
            if source.w > 0.5 {
                let place = scene.shadow_matrices[0] * vec4f(world, 1.0);
                far = smoothstep(0.82, 0.96, max(abs(place.x), abs(place.y)));
            }
            share = 1.0 - far;
        } else if tile == 1 {
            share = far;
        }
        var open = 1.0;
        if source.w > 0.5 && share > 0.0 {
            let to_light = select(source.xyz, normalize(source.xyz - world), source.w > 1.5);
            open = 0.0;
            if dot(normal, to_light) > 0.0 {
                open = shadow_in_tile(tile, world, normal, to_light);
            }
        }
        lit += vec3f(f32(tile < 2), f32(tile == 2), f32(tile == 3)) * share * open;
    }
    return lit;
}

struct Incoming {
    direction: vec3f,
    // Light that arrives on a surface that faces the lamp.
    color: vec3f,
}

fn incoming(index: i32, world: vec3f, shadows: vec3f) -> Incoming {
    let light = scene.lights[index];
    var result = Incoming(-light.direction.xyz, light.color.rgb);
    if light.position.w > 0.5 {
        let to_light = light.position.xyz - world;
        let square = max(dot(to_light, to_light), 1e-4);
        result.direction = to_light / sqrt(square);
        let share = square * light.direction.w;
        let edge = clamp(1.0 - share * share, 0.0, 1.0);
        var strength = edge * edge / square;
        if light.position.w > 1.5 {
            let along = -dot(result.direction, light.direction.xyz);
            let cone = clamp(along * light.cone.x + light.cone.y, 0.0, 1.0);
            strength *= cone * cone;
        }
        result.color *= strength;
    }
    let tile = light.color.w;
    if tile > 2.5 {
        result.color *= shadows.z;
    } else if tile > 1.5 {
        result.color *= shadows.y;
    } else if tile > -0.5 {
        result.color *= shadows.x;
    }
    return result;
}

// GGX with the height-correlated term of Smith: Heitz 2014, in the form of Filament.
fn microfacets(alpha: f32, n_h: f32, n_v: f32, n_l: f32) -> f32 {
    let a2 = alpha * alpha;
    let d = (n_h * a2 - n_h) * n_h + 1.0;
    let masking = n_l * sqrt((n_v - n_v * a2) * n_v + a2) + n_v * sqrt((n_l - n_l * a2) * n_l + a2);
    return a2 / (PI * d * d) * 0.5 / max(masking, 1e-5);
}

fn fresnel(f0: vec3f, cosine: f32) -> vec3f {
    return f0 + (1.0 - f0) * pow(clamp(1.0 - cosine, 0.0, 1.0), 5.0);
}

// Light that bounces inside of dark corners takes the color of the surface: Jimenez et al. 2016.
fn colored_occlusion(open: f32, albedo: vec3f) -> vec3f {
    let a = 2.0404 * albedo - 0.3324;
    let b = -4.7951 * albedo + 0.6417;
    let c = 2.7552 * albedo + 0.6903;
    return max(vec3f(open), ((open * a + b) * open + c) * open);
}

fn specular_occlusion(open: f32, n_v: f32, roughness: f32) -> f32 {
    return clamp(pow(n_v + open, exp2(-16.0 * roughness - 1.0)) - 1.0 + open, 0.0, 1.0);
}

// Several bounces between the facets: Fdez-Agüera, "A Multiple-Scattering Microfacet Model for
// Real-Time Image-based Lighting".
fn shade_microfacets(s: Surface, with_lights: bool) -> Lit {
    let n_v = clamp(dot(s.normal, s.to_eye), 1e-3, 1.0);
    let f0 = mix(vec3f(0.04), s.base, s.metallic);
    let albedo = s.base * (1.0 - s.metallic);
    let table = textureSampleLevel(brdf_table, smooth_sampler, vec2f(n_v, s.roughness), 0.0).xy;
    let once = f0 * table.x + table.y;
    let missing = 1.0 - table.x - table.y;
    let mean = f0 + (1.0 - f0) / 21.0;
    let again = missing * once * mean / (1.0 - missing * mean);
    let body = albedo * (1.0 - once - again);

    let around = sky_light_in_shadow(s.normal, s.shadows.x);
    let mirror = reflect(-s.to_eye, s.normal);
    let horizon = clamp(1.0 + dot(mirror, s.smooth_normal), 0.0, 1.0);
    let gloss_open = specular_occlusion(s.open, n_v, s.roughness) * horizon * horizon;
    var diffuse = body * around * colored_occlusion(s.open, albedo);
    var specular = (once * sky_reflection(mirror, s.roughness) + again * around) * gloss_open;

    let coat_n_v = clamp(dot(s.smooth_normal, s.to_eye), 1e-3, 1.0);
    var through = 1.0;
    if s.coat > 0.0 {
        let coat = textureSampleLevel(
            brdf_table, smooth_sampler, vec2f(coat_n_v, s.coat_roughness), 0.0).xy;
        let share = s.coat * (0.04 * coat.x + coat.y);
        through = 1.0 - share;
        let coat_mirror = reflect(-s.to_eye, s.smooth_normal);
        diffuse *= through;
        specular = specular * through + share * sky_reflection(coat_mirror, s.coat_roughness)
            * specular_occlusion(s.open, coat_n_v, s.coat_roughness);
    }
    if !with_lights {
        return Lit(diffuse, specular);
    }

    let alpha = max(s.roughness * s.roughness, 2e-3);
    let coat_alpha = max(s.coat_roughness * s.coat_roughness, 2e-3);
    let compensation = 1.0 + f0 * (1.0 / max(table.x + table.y, 1e-3) - 1.0);
    let count = light_count();
    for (var i = 0; i < count; i++) {
        let light = incoming(i, s.world, s.shadows);
        let n_l = clamp(dot(s.normal, light.direction), 0.0, 1.0);
        let middle = normalize(light.direction + s.to_eye);
        let v_h = clamp(dot(s.to_eye, middle), 0.0, 1.0);
        let n_h = clamp(dot(s.normal, middle), 0.0, 1.0);
        let shine = microfacets(alpha, n_h, n_v, n_l) * fresnel(f0, v_h) * compensation;
        diffuse += body / PI * light.color * n_l * through;
        specular += shine * light.color * n_l * through;
        if s.coat > 0.0 {
            let coat_n_l = clamp(dot(s.smooth_normal, light.direction), 0.0, 1.0);
            let coat_n_h = clamp(dot(s.smooth_normal, middle), 0.0, 1.0);
            specular += s.coat * microfacets(coat_alpha, coat_n_h, coat_n_v, coat_n_l)
                * fresnel(vec3f(0.04), v_h) * light.color * coat_n_l;
        }
    }
    return Lit(diffuse, specular);
}

fn band(value: f32, edge: f32) -> f32 {
    return smoothstep(edge - 0.012, edge + 0.012, value);
}

// The shadings without microfacets. They share one loop, which keeps the time to compile short.
fn shade_simply(s: Surface) -> Lit {
    let kind = shading();
    let n_v = clamp(dot(s.normal, s.to_eye), 0.0, 1.0);
    let body = s.base * select(1.0, 1.0 - 0.7 * s.metallic, kind == SHADING_PHONG);
    var diffuse = body * sky_light_in_shadow(s.normal, s.shadows.x) * colored_occlusion(s.open, body);
    var specular = vec3f(0.0);
    if kind == SHADING_TOON {
        let around = (sky_light(vec3f(0.0, 1.0, 0.0)) + sky_light(vec3f(0.0, -1.0, 0.0))) * 0.5;
        let rim = band(1.0 - n_v, 0.72) * band(s.normal.y, -0.2);
        diffuse = s.base * around * (0.75 + 0.35 * band(s.normal.y, 0.1) + 0.4 * rim);
    }
    // Oren-Nayar in the form of Fujii, which has no dark ring.
    let matte = 1.0 / (PI + (PI / 2.0 - 2.0 / 3.0) * s.roughness);
    let alpha = max(s.roughness * s.roughness, 0.02);
    let power = max(2.0 / (alpha * alpha) - 2.0, 1.0);
    let gloss = mix(vec3f(0.04), s.base, s.metallic) * (power + 8.0) / (8.0 * PI);

    let count = light_count();
    for (var i = 0; i < count; i++) {
        let light = incoming(i, s.world, s.shadows);
        let cosine = dot(s.normal, light.direction);
        let n_l = clamp(cosine, 0.0, 1.0);
        let n_h = clamp(dot(s.normal, normalize(light.direction + s.to_eye)), 0.0, 1.0);
        // No `switch`: Direct3D would compile it for minutes inside of a loop.
        var share = n_l / PI;
        var color = light.color;
        if kind == SHADING_MATTE {
            let side = dot(light.direction, s.to_eye) - n_l * n_v;
            let stretch = select(1.0, max(max(n_l, n_v), 1e-3), side > 0.0);
            share = n_l * matte * (1.0 + s.roughness * side / stretch);
        } else if kind == SHADING_PHONG {
            specular += gloss * pow(n_h, power) * color * n_l;
        } else if kind == SHADING_TOON {
            if scene.lights[i].position.w < 0.5 {
                let whole = scene.lights[i].color.rgb;
                color = whole * band(strongest(color) / max(strongest(whole), 1e-6), 0.5);
            }
            share = (0.5 * band(cosine, 0.05) + 0.5 * band(cosine, 0.5)) / PI;
            specular += 0.25 * color * (1.0 - s.roughness) * band(n_h, 0.985) * band(cosine, 0.05);
        }
        diffuse += body * color * share;
    }
    return Lit(diffuse, specular);
}

// Occlusion has half the size of the picture. Neighbors at another distance count little.
fn open_share(pixel: vec2f, depth: f32) -> f32 {
    if scene.style.y <= 0.0 {
        return 1.0;
    }
    let place = (pixel - 0.5) * 0.5;
    let corner = floor(place);
    let part = place - corner;
    let last = vec2i(textureDimensions(occlusion)) - 1;
    var sum = 0.0;
    var weights = 0.0;
    for (var i = 0u; i < 4u; i++) {
        let offset = vec2f(f32(i & 1u), f32(i >> 1u));
        let at = clamp(vec2i(corner + offset), vec2i(0), last);
        let there = textureLoad(geometry, at * 2, 0);
        let near = mix(1.0 - part, part, offset);
        let gap = abs(there.z + there.w - depth) / max(depth, 1e-3);
        let weight = (near.x * near.y + 1e-3) / (gap * 200.0 + 0.05);
        sum += weight * textureLoad(occlusion, at, 0).r;
        weights += weight;
    }
    return pow(sum / weights, scene.style.y);
}

struct Painted {
    @location(0) color: vec4f,
    // How much of the pixel hides the background, and the part of it that skips the tone map.
    @location(1) coverage: vec4f,
}

// A comparison, because `clamp` may return anything for NaN, and the glow would spread it.
fn finite(c: vec3f) -> vec3f {
    return select(vec3f(0.0), min(c, vec3f(30000.0)), c > vec3f(0.0));
}

fn painted(color: vec3f, opacity: f32) -> Painted {
    return Painted(vec4f(finite(color), 1.0) * opacity, vec4f(opacity, 0.0, 0.0, opacity));
}

// For colors of the screen in linear form.
fn painted_as_seen(color: vec3f, opacity: f32) -> Painted {
    return Painted(vec4f(finite(color), 1.0) * opacity, vec4f(opacity, opacity, 0.0, opacity));
}

fn light_surface(surface: Surface) -> Lit {
    var s = surface;
    s.shadows = vec3f(1.0);
    if shading() != SHADING_ENVIRONMENT {
        s.shadows = shadows_at(s.world, s.smooth_normal);
        s.shadows.x *= 1.0 - s.dark;
    }
    var lit: Lit;
    switch shading() {
        case SHADING_PBR, SHADING_CLAY, SHADING_ENVIRONMENT: {
            lit = shade_microfacets(s, shading() != SHADING_ENVIRONMENT);
        }
        default: {
            lit = shade_simply(s);
        }
    }
    lit.diffuse += s.emissive;
    return lit;
}

fn checkerboard(uv: vec2f) -> vec3f {
    let cell = floor(uv * 8.0);
    let odd = fract((cell.x + cell.y) * 0.5) > 0.25;
    let place = fract(uv);
    let color = vec3f(0.25 + 0.65 * place.x, 0.25 + 0.65 * place.y, 0.75 - 0.4 * place.x);
    return color * select(1.0, 0.55, odd);
}

fn shows_data() -> bool {
    let kind = shading();
    return kind >= SHADING_ALBEDO && kind <= SHADING_ID;
}

// Pictures of data skip the tone map, so these are display colors in linear form.
fn data_color(s: Surface, uv: vec2f, tint: vec3f) -> vec3f {
    let facing = abs(dot(s.normal, s.to_eye));
    switch shading() {
        case SHADING_ALBEDO: {
            return s.base;
        }
        case SHADING_NORMALS: {
            return to_linear(s.normal * 0.5 + 0.5);
        }
        case SHADING_DEPTH: {
            let share = distance_along_view(s.world) / max(view.forward.w, 1e-3);
            return to_linear(vec3f(exp2(-2.2 * max(share - 0.4, 0.0))));
        }
        case SHADING_ROUGHNESS: {
            return to_linear(vec3f(s.roughness));
        }
        case SHADING_METALLIC: {
            return to_linear(vec3f(s.metallic));
        }
        case SHADING_UV: {
            return to_linear(checkerboard(uv) * (0.65 + 0.35 * facing));
        }
        default: {
            return to_linear(to_srgb(tint) * (0.5 + 0.5 * facing));
        }
    }
}
