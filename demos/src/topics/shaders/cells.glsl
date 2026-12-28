uniform vec2 u_resolution;
uniform float u_time;

vec2 chance(vec2 cell) {
  vec2 a = vec2(dot(cell, vec2(12.7, 31.1)), dot(cell, vec2(26.9, 18.3)));
  return fract(sin(a) * 4375.5);
}

void main() {
  vec2 st = gl_FragCoord.xy / u_resolution.y * 4.0;
  vec2 cell = floor(st);
  vec2 inside = fract(st);
  float nearest = 9.0;
  // The closest point is in this tile or in one of its eight neighbors.
  for (int j = -1; j <= 1; j++) {
    for (int i = -1; i <= 1; i++) {
      vec2 other = vec2(float(i), float(j));
      vec2 point = 0.5 + 0.4 * sin(u_time + 6.28 * chance(cell + other));
      nearest = min(nearest, length(other + point - inside));
    }
  }
  vec3 color = mix(vec3(1.0, 0.95, 0.8), vec3(0.1, 0.35, 0.4), nearest);
  gl_FragColor = vec4(color, 1.0);
}
