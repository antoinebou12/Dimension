@fragment
fn fs_background(in: Screen) -> Painted {
    let place = (in.uv * 2.0 - 1.0) * vec2f(1.0, -1.0);
    var lens = view.lens.xy;
    if is_flat_view() {
        lens = vec2f(0.45 * view.size.x * view.size.w, 0.45);
    }
    let ray = normalize(
        view.forward.xyz + view.right.xyz * place.x * lens.x + view.up.xyz * place.y * lens.y);
    let level = scene.style.z * scene.environment.w;
    let direction = sky_direction(ray);
    let sharp = textureSampleLevel(sky, sky_sampler, sky_uv(direction), 0.0).rgb;
    var soft = vec3f(0.0);
    if level > 0.0 {
        // Four taps hide the coarse texels of the blurred levels.
        let width = 0.7 * exp2(level) / f32(textureDimensions(reflections).x);
        let side = normalize(cross(direction, vec3f(0.31, 0.87, 0.38)));
        let top = cross(side, direction);
        for (var i = 0u; i < 4u; i++) {
            let offset = vec2f(f32(i & 1u), f32(i >> 1u)) * 2.0 - 1.0;
            let tap = direction + (side * offset.x + top * offset.y) * width;
            soft += textureSampleLevel(reflections, smooth_sampler, tap, level).rgb * 0.25;
        }
    }
    let color = mix(sharp, soft, clamp(level, 0.0, 1.0)) * scene.environment.x;
    return Painted(vec4f(finite(color), 1.0), vec4f(1.0));
}
