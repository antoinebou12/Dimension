uniform vec2 u_resolution;
uniform float u_time;

mat2 turn(float angle) {
  float c = cos(angle);
  float s = sin(angle);
  return mat2(c, s, -s, c);
}

void main() {
  vec2 p = (2.0 * gl_FragCoord.xy - u_resolution) / u_resolution.y;
  // Turning the place turns the picture the other way.
  p = turn(-u_time) * p;
  vec2 q = abs(p);
  float arm = step(q.x, 0.6) * step(q.y, 0.12);
  float both = max(arm, step(q.x, 0.12) * step(q.y, 0.6));
  vec3 color = mix(vec3(0.1, 0.12, 0.2), vec3(0.3, 0.8, 0.75), both);
  gl_FragColor = vec4(color, 1.0);
}
