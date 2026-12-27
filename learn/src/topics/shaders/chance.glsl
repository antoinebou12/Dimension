uniform vec2 u_resolution;
uniform float u_time;

// The same place always gives the same number, but nobody sees a pattern.
float chance(vec2 cell) {
  return fract(sin(dot(cell, vec2(12.7, 78.2))) * 4375.5);
}

void main() {
  vec2 st = gl_FragCoord.xy / u_resolution.y * 12.0;
  vec2 cell = floor(st);
  float number = chance(cell);
  float light = 0.5 + 0.5 * sin(u_time * (1.0 + 2.0 * number) + 6.28 * number);
  vec3 color = mix(vec3(0.1, 0.1, 0.25), vec3(1.0, 0.8, 0.4), light * light);
  gl_FragColor = vec4(color, 1.0);
}
