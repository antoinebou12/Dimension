uniform vec2 u_resolution;
uniform float u_time;

void main() {
  vec2 st = gl_FragCoord.xy / u_resolution.y * 5.0;
  // Every other row moves by half a tile.
  float row = floor(st.y);
  st.x += 0.5 * mod(row, 2.0) + 0.2 * u_time;
  // The part after the point starts again in each tile.
  vec2 p = fract(st) - 0.5;
  float spot = 1.0 - smoothstep(0.3, 0.33, length(p));
  vec3 color = mix(vec3(0.95, 0.9, 0.8), vec3(0.8, 0.25, 0.2), spot);
  gl_FragColor = vec4(color, 1.0);
}
