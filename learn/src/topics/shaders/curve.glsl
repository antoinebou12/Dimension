uniform vec2 u_resolution;
uniform float u_time;

float shape(float x) {
  return pow(x, 2.5 + 1.5 * sin(u_time));
}

void main() {
  vec2 st = gl_FragCoord.xy / u_resolution;
  float y = shape(st.x);
  // Close to 1 where the pixel is near the curve.
  float line = 1.0 - smoothstep(0.0, 0.02, abs(st.y - y));
  vec3 color = mix(vec3(y), vec3(1.0, 0.45, 0.1), line);
  gl_FragColor = vec4(color, 1.0);
}
