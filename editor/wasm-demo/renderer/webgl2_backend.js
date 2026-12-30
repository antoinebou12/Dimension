// Zero-dependency WebGL2 renderer backend for Dimension Studio.
// Supports hardware 24-bit depth, polygon offset, triplanar procedural albedo + bump maps,
// and up to 4 placeable point lights.

const TRI_VS = `#version 300 es
precision highp float;
layout(location = 0) in vec3 a_pos;
layout(location = 1) in vec3 a_norm;
layout(location = 2) in vec3 a_col;
uniform mat4 u_vp;
out vec3 v_pos;
out vec3 v_norm;
out vec3 v_col;
void main() {
  v_pos = a_pos;
  v_norm = a_norm;
  v_col = a_col;
  gl_Position = u_vp * vec4(a_pos, 1.0);
}`;

const TRI_FS = `#version 300 es
precision highp float;
in vec3 v_pos;
in vec3 v_norm;
in vec3 v_col;
uniform vec3 u_light;
uniform vec3 u_eye;
uniform float u_ambient;
uniform int u_mode;
uniform float u_alpha;
uniform float u_bump_strength;
uniform sampler2D u_albedo_tex;
uniform sampler2D u_bump_tex;
uniform int u_extra_light_count;
uniform vec4 u_extra_light_pos[4];
uniform vec3 u_extra_light_col[4];
out vec4 o_color;
void main() {
  vec3 n = normalize(v_norm);
  if (!gl_FrontFacing) n = -n;

  vec3 an = abs(n);
  vec2 uv = (an.y >= an.x && an.y >= an.z) ? v_pos.xz * 0.45
          : (an.x >= an.z) ? v_pos.zy * 0.45 : v_pos.xy * 0.45;
  vec3 texA = texture(u_albedo_tex, uv).rgb;
  vec3 bumpN = texture(u_bump_tex, uv).xyz * 2.0 - 1.0;
  vec3 refUp = abs(n.y) > 0.9 ? vec3(1.0, 0.0, 0.0) : vec3(0.0, 1.0, 0.0);
  vec3 t = normalize(cross(refUp, n));
  vec3 b = cross(n, t);
  float bs = u_bump_strength * 0.34;
  n = normalize(n + t * (bumpN.x * bs) + b * (bumpN.y * bs));

  if (u_mode == 3) {
    o_color = vec4(n * 0.5 + 0.5, u_alpha);
    return;
  }
  vec3 base = v_col * mix(vec3(1.0), texA, clamp(u_bump_strength * 0.72, 0.0, 0.85));
  vec3 ldir = normalize(u_light);
  float ndl = max(dot(n, ldir), 0.0);
  vec3 viewDir = normalize(u_eye - v_pos);
  vec3 halfVec = normalize(ldir + viewDir);
  float spec = pow(max(dot(n, halfVec), 0.0), 38.0) * 0.24;
  float hemi = 0.72 + 0.28 * (0.5 + 0.5 * n.y);
  float rim = pow(1.0 - max(dot(n, viewDir), 0.0), 3.0) * 0.14;
  vec3 col;
  if (u_mode == 1) {
    col = base * (0.42 + 0.62 * ndl);
  } else {
    col = base * (u_ambient * hemi + (1.0 - u_ambient) * ndl * 0.92) + vec3(spec + rim);
    for (int i = 0; i < 4; i++) {
      if (i >= u_extra_light_count) break;
      vec3 toL = u_extra_light_pos[i].xyz - v_pos;
      float d = max(length(toL), 0.1);
      float range = max(u_extra_light_pos[i].w, 1.0);
      float att = clamp(1.0 - d / range, 0.0, 1.0);
      float pDiff = max(dot(n, toL / d), 0.0) * att * att * 0.65;
      col += base * u_extra_light_col[i] * pDiff;
    }
  }
  o_color = vec4(clamp(col, 0.0, 1.0), u_alpha);
}`;

const LINE_VS = `#version 300 es
precision highp float;
layout(location = 0) in vec3 a_pos;
layout(location = 1) in vec3 a_col;
uniform mat4 u_vp;
out vec3 v_col;
void main() {
  v_col = a_col;
  gl_Position = u_vp * vec4(a_pos, 1.0);
}`;

const LINE_FS = `#version 300 es
precision highp float;
in vec3 v_col;
uniform float u_alpha;
out vec4 o_color;
void main() {
  o_color = vec4(v_col, u_alpha);
}`;

function compileProgram(gl, vsSrc, fsSrc) {
  const mk = (type, src) => {
    const sh = gl.createShader(type);
    gl.shaderSource(sh, src);
    gl.compileShader(sh);
    if (!gl.getShaderParameter(sh, gl.COMPILE_STATUS)) {
      throw new Error(gl.getShaderInfoLog(sh) || "shader compile error");
    }
    return sh;
  };
  const prog = gl.createProgram();
  gl.attachShader(prog, mk(gl.VERTEX_SHADER, vsSrc));
  gl.attachShader(prog, mk(gl.FRAGMENT_SHADER, fsSrc));
  gl.linkProgram(prog);
  if (!gl.getProgramParameter(prog, gl.LINK_STATUS)) {
    throw new Error(gl.getProgramInfoLog(prog) || "shader link error");
  }
  return prog;
}

export class WebGl2Backend {
  constructor(gl) {
    this.gl = gl;
    this.triProg = compileProgram(gl, TRI_VS, TRI_FS);
    this.triLoc = {
      vp: gl.getUniformLocation(this.triProg, "u_vp"),
      light: gl.getUniformLocation(this.triProg, "u_light"),
      eye: gl.getUniformLocation(this.triProg, "u_eye"),
      ambient: gl.getUniformLocation(this.triProg, "u_ambient"),
      mode: gl.getUniformLocation(this.triProg, "u_mode"),
      alpha: gl.getUniformLocation(this.triProg, "u_alpha"),
      bumpStrength: gl.getUniformLocation(this.triProg, "u_bump_strength"),
      albedoTex: gl.getUniformLocation(this.triProg, "u_albedo_tex"),
      bumpTex: gl.getUniformLocation(this.triProg, "u_bump_tex"),
      extraCount: gl.getUniformLocation(this.triProg, "u_extra_light_count"),
      extraPos: gl.getUniformLocation(this.triProg, "u_extra_light_pos"),
      extraCol: gl.getUniformLocation(this.triProg, "u_extra_light_col"),
    };
    this.triVao = gl.createVertexArray();
    this.triBuf = gl.createBuffer();
    gl.bindVertexArray(this.triVao);
    gl.bindBuffer(gl.ARRAY_BUFFER, this.triBuf);
    const triStride = 9 * 4;
    gl.enableVertexAttribArray(0);
    gl.vertexAttribPointer(0, 3, gl.FLOAT, false, triStride, 0);
    gl.enableVertexAttribArray(1);
    gl.vertexAttribPointer(1, 3, gl.FLOAT, false, triStride, 12);
    gl.enableVertexAttribArray(2);
    gl.vertexAttribPointer(2, 3, gl.FLOAT, false, triStride, 24);

    this.albedoTex = this.createTex(2, new Uint8Array(16).fill(255));
    this.bumpTex = this.createTex(2, new Uint8Array([128, 128, 255, 255, 128, 128, 255, 255, 128, 128, 255, 255, 128, 128, 255, 255]));

    this.lineProg = compileProgram(gl, LINE_VS, LINE_FS);
    this.lineLoc = {
      vp: gl.getUniformLocation(this.lineProg, "u_vp"),
      alpha: gl.getUniformLocation(this.lineProg, "u_alpha"),
    };
    this.lineVao = gl.createVertexArray();
    this.lineBuf = gl.createBuffer();
    gl.bindVertexArray(this.lineVao);
    gl.bindBuffer(gl.ARRAY_BUFFER, this.lineBuf);
    const lineStride = 6 * 4;
    gl.enableVertexAttribArray(0);
    gl.vertexAttribPointer(0, 3, gl.FLOAT, false, lineStride, 0);
    gl.enableVertexAttribArray(1);
    gl.vertexAttribPointer(1, 3, gl.FLOAT, false, lineStride, 12);
    gl.bindVertexArray(null);
  }

  createTex(size, bytes) {
    const gl = this.gl;
    const tex = gl.createTexture();
    gl.bindTexture(gl.TEXTURE_2D, tex);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, size, size, 0, gl.RGBA, gl.UNSIGNED_BYTE, bytes);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.REPEAT);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.REPEAT);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR);
    return tex;
  }

  uploadProceduralMaps(albedoBytes, bumpBytes, size) {
    const gl = this.gl;
    gl.bindTexture(gl.TEXTURE_2D, this.albedoTex);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, size, size, 0, gl.RGBA, gl.UNSIGNED_BYTE, albedoBytes);
    gl.bindTexture(gl.TEXTURE_2D, this.bumpTex);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, size, size, 0, gl.RGBA, gl.UNSIGNED_BYTE, bumpBytes);
  }

  resize(pw, ph) {
    this.gl.viewport(0, 0, pw, ph);
  }

  clear(bg) {
    const gl = this.gl;
    gl.clearColor(bg[0], bg[1], bg[2], 1.0);
    gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
  }

  renderFrame({ bg, vp, lightDir, eye, ambient, algo, modeInt, bumpStrength, pointLights, geom }) {
    const gl = this.gl;
    gl.clearColor(bg[0], bg[1], bg[2], 1.0);
    gl.clearDepth(1.0);
    gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
    gl.enable(gl.DEPTH_TEST);
    gl.depthFunc(gl.LEQUAL);
    gl.enable(gl.BLEND);
    gl.blendFunc(gl.SRC_ALPHA, gl.ONE_MINUS_SRC_ALPHA);

    const drawTris = (arr, alpha, offsetFill, modeOverride, useBump) => {
      if (!arr.length) return;
      gl.useProgram(this.triProg);
      gl.uniformMatrix4fv(this.triLoc.vp, false, vp);
      gl.uniform3fv(this.triLoc.light, lightDir);
      gl.uniform3fv(this.triLoc.eye, eye);
      gl.uniform1f(this.triLoc.ambient, ambient);
      gl.uniform1i(this.triLoc.mode, modeOverride ?? modeInt);
      gl.uniform1f(this.triLoc.alpha, alpha);
      gl.uniform1f(this.triLoc.bumpStrength, useBump ? bumpStrength : 0.0);
      gl.uniform1i(this.triLoc.extraCount, pointLights.count);
      gl.uniform4fv(this.triLoc.extraPos, pointLights.posArr);
      gl.uniform3fv(this.triLoc.extraCol, pointLights.col3Arr);
      gl.activeTexture(gl.TEXTURE0);
      gl.bindTexture(gl.TEXTURE_2D, this.albedoTex);
      gl.uniform1i(this.triLoc.albedoTex, 0);
      gl.activeTexture(gl.TEXTURE1);
      gl.bindTexture(gl.TEXTURE_2D, this.bumpTex);
      gl.uniform1i(this.triLoc.bumpTex, 1);

      if (offsetFill) {
        gl.enable(gl.POLYGON_OFFSET_FILL);
        gl.polygonOffset(1.6, 1.6);
      }
      gl.bindVertexArray(this.triVao);
      gl.bindBuffer(gl.ARRAY_BUFFER, this.triBuf);
      gl.bufferData(gl.ARRAY_BUFFER, new Float32Array(arr), gl.DYNAMIC_DRAW);
      gl.drawArrays(gl.TRIANGLES, 0, arr.length / 9);
      if (offsetFill) gl.disable(gl.POLYGON_OFFSET_FILL);
    };

    const drawLines = (arr, alpha) => {
      if (!arr.length) return;
      gl.useProgram(this.lineProg);
      gl.uniformMatrix4fv(this.lineLoc.vp, false, vp);
      gl.uniform1f(this.lineLoc.alpha, alpha);
      gl.depthMask(false);
      gl.bindVertexArray(this.lineVao);
      gl.bindBuffer(gl.ARRAY_BUFFER, this.lineBuf);
      gl.bufferData(gl.ARRAY_BUFFER, new Float32Array(arr), gl.DYNAMIC_DRAW);
      gl.drawArrays(gl.LINES, 0, arr.length / 6);
      gl.depthMask(true);
    };

    drawTris(geom.floorVerts, 1.0, true, 0, false);
    drawLines(geom.gridLines, 0.85);
    if (algo !== "wireframe") {
      drawTris(geom.solidVerts, algo === "tet-wireframe" ? 0.52 : 1.0, true, undefined, true);
      drawTris(geom.softVerts, algo === "tet-wireframe" ? 0.42 : 0.94, true, undefined, true);
    }
    drawLines(geom.wireVerts, 0.95);
    drawLines(geom.tetVerts, algo === "tet-wireframe" ? 0.92 : 0.65);
  }
}
