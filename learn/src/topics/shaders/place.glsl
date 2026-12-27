uniform vec2 u_resolution;
uniform float u_time;

void main() {
  // The place of the pixel, from 0 to 1 in both directions.
  vec2 st = gl_FragCoord.xy / u_resolution;
  float blue = 0.5 + 0.5 * sin(u_time);
  gl_FragColor = vec4(st.x, st.y, blue, 1.0);
}
