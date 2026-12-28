uniform vec2 u_resolution;
uniform vec2 u_mouse;

void main() {
  vec2 p = (gl_FragCoord.xy - u_mouse) / u_resolution.y;
  float far = length(p);
  vec3 color;
  if (far < 0.45) {
    color = vec3(1.0, 0.7, 0.2);
  } else {
    color = vec3(0.1, 0.2, 0.4);
  }
  gl_FragColor = vec4(color, 1.0);
}
