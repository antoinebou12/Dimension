uniform vec2 u_resolution;
uniform float u_time;

vec2 hash22(vec2 p) {
  vec2 a = vec2(dot(p, vec2(127.1, 311.7)), dot(p, vec2(269.5, 183.3)));
  return fract(sin(a) * 4375.5);
}

void main() {
  vec2 st = gl_FragCoord.xy / u_resolution.y * 4.5;
  vec2 i = floor(st);
  vec2 f = fract(st);
  float d1 = 9.0;
  float d2 = 9.0;
  for (int y = -1; y <= 1; y++) {
    for (int x = -1; x <= 1; x++) {
      vec2 o = vec2(float(x), float(y));
      vec2 pt = 0.5 + 0.38 * sin(u_time * 0.8 + 6.28 * hash22(i + o));
      float d = length(o + pt - f);
      if (d < d1) { d2 = d1; d1 = d; }
      else if (d < d2) { d2 = d; }
    }
  }
  float edge = smoothstep(0.02, 0.14, d2 - d1);
  vec3 stone = mix(vec3(0.14, 0.16, 0.2), vec3(0.82, 0.72, 0.58), edge);
  gl_FragColor = vec4(stone, 1.0);
}
