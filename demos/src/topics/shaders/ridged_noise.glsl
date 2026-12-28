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

void main() {
  vec2 p = gl_FragCoord.xy / u_resolution.y * 4.5 + vec2(0.15 * u_time, 0.0);
  float sum = 0.0;
  float amp = 0.55;
  for (int i = 0; i < 4; i++) {
    float r = 1.0 - abs(vnoise(p) * 2.0 - 1.0);
    sum += amp * r * r;
    p *= 2.07;
    amp *= 0.48;
  }
  vec3 low = vec3(0.08, 0.12, 0.22);
  vec3 peak = vec3(0.98, 0.68, 0.32);
  gl_FragColor = vec4(mix(low, peak, clamp(sum, 0.0, 1.0)), 1.0);
}
