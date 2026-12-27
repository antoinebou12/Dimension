uniform vec2 u_resolution;
uniform float u_time;

float chance(vec2 cell) {
  return fract(sin(dot(cell, vec2(12.7, 78.2))) * 4375.5);
}

// One number per corner of a grid, and a soft change in between.
float noise(vec2 st) {
  vec2 cell = floor(st);
  vec2 t = fract(st);
  t = t * t * (3.0 - 2.0 * t);
  float low = mix(chance(cell), chance(cell + vec2(1.0, 0.0)), t.x);
  float high = mix(chance(cell + vec2(0.0, 1.0)), chance(cell + vec2(1.0, 1.0)), t.x);
  return mix(low, high, t.y);
}

void main() {
  vec2 st = gl_FragCoord.xy / u_resolution.y * 3.0;
  st.x += 0.2 * u_time;
  float sum = 0.0;
  float size = 0.5;
  for (int i = 0; i < 4; i++) {
    sum += size * noise(st);
    // The next layer is twice as fine and half as strong.
    st *= 2.0;
    size *= 0.5;
  }
  float cloud = smoothstep(0.35, 0.75, sum);
  vec3 color = mix(vec3(0.25, 0.5, 0.85), vec3(1.0), cloud);
  gl_FragColor = vec4(color, 1.0);
}
