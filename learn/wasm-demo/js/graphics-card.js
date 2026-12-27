// Runs a fragment shader on the real graphics card with WebGL, into a picture that is not on the page.

const CORNERS = "attribute vec2 corner; void main() { gl_Position = vec4(corner, 0.0, 1.0); }";

function part(gl, kind, text) {
  const shader = gl.createShader(kind);
  gl.shaderSource(shader, text);
  gl.compileShader(shader);
  if (!gl.getShaderParameter(shader, gl.COMPILE_STATUS)) throw new Error(gl.getShaderInfoLog(shader) || "the shader does not compile");
  return shader;
}

/** One shader on the graphics card. Throws an error if the browser has no WebGL or the text is wrong. */
export class GraphicsCard {
  constructor() {
    this.canvas = document.createElement("canvas");
    this.gl = this.canvas.getContext("webgl", { preserveDrawingBuffer: true, antialias: false });
    if (!this.gl) throw new Error("this browser has no WebGL");
    const { gl } = this;
    // Two triangles that cover the whole picture.
    gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer());
    gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 1, -1, -1, 1, 1, 1]), gl.STATIC_DRAW);
    this.program = null;
  }

  /** Takes the text of a fragment shader. */
  load(text) {
    const { gl } = this;
    const program = gl.createProgram();
    gl.attachShader(program, part(gl, gl.VERTEX_SHADER, CORNERS));
    gl.attachShader(program, part(gl, gl.FRAGMENT_SHADER, `precision highp float;\n${text}`));
    gl.linkProgram(program);
    if (!gl.getProgramParameter(program, gl.LINK_STATUS)) throw new Error(gl.getProgramInfoLog(program));
    if (this.program) gl.deleteProgram(this.program);
    this.program = program;
    gl.useProgram(program);
    const corner = gl.getAttribLocation(program, "corner");
    gl.enableVertexAttribArray(corner);
    gl.vertexAttribPointer(corner, 2, gl.FLOAT, false, 0, 0);
  }

  /** Draws and returns the canvas. The place of the pointer is in pixels of this picture. */
  draw(width, height, time, [x, y]) {
    const { gl, program, canvas } = this;
    if (canvas.width !== width || canvas.height !== height) [canvas.width, canvas.height] = [width, height];
    gl.viewport(0, 0, width, height);
    gl.uniform2f(gl.getUniformLocation(program, "u_resolution"), width, height);
    gl.uniform2f(gl.getUniformLocation(program, "u_mouse"), x, y);
    gl.uniform1f(gl.getUniformLocation(program, "u_time"), time);
    gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4);
    return canvas;
  }
}
