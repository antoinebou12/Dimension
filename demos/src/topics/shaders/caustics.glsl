uniform vec2 u_resolution;
uniform float u_time;

vec2 hash22(vec2 p) {
  vec2 a = vec2(dot(p, vec2(127.1, 311.7)), dot(p, vec2(269.5, 183.3)));
  return fract(sin(a) * 4375.5);
}

float cellDist(vec2 st, float shift) {
  vec2 i = floor(st);
  vec2 f = fract(st);
  float d = 8.0;
  for (int y = -1; y <= 1; y++) {
    for (int x = -1; x <= 1; x++) {
      vec2 o = vec2(float(x), float(y));
      vec2 pt = 0.5 + 0.42 * sin(u_time + shift + 6.28 * hash22(i + o));
      d = min(d, length(o + pt - f));
    }
  }
  return d;
}

void main() {
  vec2 st = gl_FragCoord.xy / u_resolution.y * 5.0;
  float a = cellDist(st, 0.0);
  float b = cellDist(st * 1.35 + vec2(2.4, -1.3), 1.9);
  float web = pow(clamp(0.55 * (a + b), 0.0, 1.0), 3.0);
  vec3 water = vec3(0.04, 0.32, 0.52);
  vec3 glow = vec3(0.85, 0.98, 1.0);
  gl_FragColor = vec4(mix(water, glow, web * 1.5), 1.0);
}
