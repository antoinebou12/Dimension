uniform vec2 u_resolution;
uniform float u_time;

// Both functions say how far it is to the edge. Inside, the number is negative.
float circle(vec2 p, float radius) {
  return length(p) - radius;
}

float box(vec2 p, vec2 size) {
  vec2 q = abs(p) - size;
  return length(max(q, 0.0)) + min(max(q.x, q.y), 0.0);
}

void main() {
  vec2 p = (2.0 * gl_FragCoord.xy - u_resolution) / u_resolution.y;
  vec2 shift = vec2(0.45 * sin(u_time), 0.0);
  float a = circle(p - shift, 0.45);
  float b = box(p + shift, vec2(0.5, 0.3));
  // Closer to one or to the other: this joins both shapes.
  float d = min(a, b);
  float rings = 0.85 + 0.15 * cos(60.0 * d);
  vec3 color = d < 0.0 ? vec3(1.0, 0.6, 0.2) : vec3(0.25, 0.5, 0.8);
  color *= rings * (1.0 - exp(-12.0 * abs(d)));
  gl_FragColor = vec4(color, 1.0);
}
