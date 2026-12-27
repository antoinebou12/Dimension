uniform vec2 u_resolution;
uniform float u_time;

void main() {
  // From pixels to a square around the middle, with the height from -1 to 1.
  vec2 p = (2.0 * gl_FragCoord.xy - u_resolution) / u_resolution.y;
  p.y -= 0.35 * sin(0.6 * u_time);

  float far = length(p);
  float sun = 1.0 - smoothstep(0.38, 0.4, far);
  float glow = 0.12 / max(far, 0.01);

  float height = gl_FragCoord.y / u_resolution.y;
  vec3 sky = mix(vec3(0.95, 0.45, 0.25), vec3(0.1, 0.15, 0.45), height);
  vec3 color = mix(sky + glow, vec3(1.0, 0.9, 0.6), sun);
  gl_FragColor = vec4(color, 1.0);
}
