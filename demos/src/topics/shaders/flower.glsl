uniform vec2 u_resolution;
uniform float u_time;

void main() {
  vec2 p = (2.0 * gl_FragCoord.xy - u_resolution) / u_resolution.y;
  // Angle and distance instead of x and y.
  float angle = atan(p.y, p.x) + 0.3 * u_time;
  float far = length(p);
  float petals = 0.55 + 0.25 * cos(7.0 * angle);
  float flower = 1.0 - smoothstep(petals - 0.02, petals, far);
  float middle = 1.0 - smoothstep(0.18, 0.2, far);
  vec3 color = mix(vec3(0.12, 0.3, 0.2), vec3(0.95, 0.4, 0.6), flower);
  color = mix(color, vec3(1.0, 0.85, 0.3), middle);
  gl_FragColor = vec4(color, 1.0);
}
