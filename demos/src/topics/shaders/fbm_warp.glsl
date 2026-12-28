uniform vec2 u_resolution;
uniform float u_time;
float hash2(vec2 p) {
  return fract(sin(dot(p, vec2(127.1, 311.7))) * 4375.5);
}
float vnoise(vec2 p) {
  vec2 i = floor(p);
  vec2 f = fract(p);
  f = f * f * (3.0 - 2.0 * f);
  float a = mix(hash2(i), hash2(i + vec2(1.0, 0.0)), f.x);
  float b = mix(hash2(i + vec2(0.0, 1.0)), hash2(i + vec2(1.0, 1.0)), f.x);
  return mix(a, b, f.y);
}
float fbm(vec2 p) {
  float sum = 0.0;
  float amp = 0.5;
  for (int i = 0; i < 4; i++) {
    sum += amp * vnoise(p);
    p *= 2.03;
    amp *= 0.5;
  }
  return sum;
}
void main() {
  vec2 p = gl_FragCoord.xy / u_resolution.y * 3.5;
  vec2 q = vec2(fbm(p + vec2(0.2 * u_time, 0.0)), fbm(p + vec2(5.2, 1.3)));
  vec3 c = mix(vec3(0.08, 0.16, 0.34), vec3(0.95, 0.85, 0.65), fbm(p + 2.2 * q));
  gl_FragColor = vec4(c, 1.0);
}
