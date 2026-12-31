// Draws particles on the graphics card: first the things around them, and then all particles at once, as
// small pictures that turn to the eye.

import { PROJECT, look, program } from "./surface.js";

/** Pixels of one picture on the sheet. */
export const SIDE = 64;
/** The last places of each particle, for the trails. */
const PAST = 10;
const PER_PARTICLE = 32;
/** The fewest pixels, compared to the stage along each side. */
const LEAST = 0.2;
/** Milliseconds of a picture that the particles and the pixels may take on a slow device. */
const [TIME, FILL] = [28, 12];

const THINGS = [`${PROJECT}
in vec3 position, normal;
in float kind;
out vec3 place, facing;
flat out float material;
void main() {
  place = position;
  facing = normal;
  material = kind;
  gl_Position = project(position);
}`, `#version 300 es
precision highp float;
uniform vec3 sky, sun, lamp;  // colors
uniform vec3 lampPlace;
in vec3 place, facing;
flat in float material;
out vec4 pixel;
void main() {
  vec2 line = abs(fract(place.xz * 2.0) - 0.5);
  float tile = material < 0.5 ? 1.0 - 0.13 * smoothstep(0.46, 0.49, max(line.x, line.y)) : 1.0;
  vec3 paint = (material < 0.5 ? vec3(0.36, 0.37, 0.4) : material < 1.5 ? vec3(0.62, 0.6, 0.57) : vec3(0.5, 0.33, 0.19)) * tile;
  vec3 way = lampPlace - place;
  float near = max(dot(normalize(way), facing), 0.0) / (0.25 + dot(way, way));
  vec3 light = sky * (0.6 + 0.4 * facing.y) + sun * max(dot(facing, normalize(vec3(-0.4, 0.8, 0.45))), 0.0) + lamp * near;
  float far = smoothstep(2.4, 4.6, length(place.xz));
  pixel = vec4(mix(sqrt(paint * light), sqrt(sky * 0.5), far), 1.0);
}`];

const COVER = `#version 300 es
void main() { gl_Position = vec4(vec2(gl_VertexID & 1, gl_VertexID >> 1) * 4.0 - 1.0, 0.0, 1.0); }`;
const COPY = [COVER, `#version 300 es
precision highp float;
uniform sampler2D colors;
out vec4 pixel;
void main() { pixel = vec4(texelFetch(colors, ivec2(gl_FragCoord.xy), 0).rgb, 1.0); }`];

/** The color of a particle by its age: five steps of red, green, blue and opacity, and how much it glows. */
const AGING = `
uniform vec4 ramp[5];
uniform float glow[5];
uniform float ages;  // 0 if the look does not change
vec4 colorAt(float age) {
  float at = mix(0.35, clamp(age, 0.0, 1.0), ages) * 4.0;
  int i = min(int(at), 3);
  vec4 c = mix(ramp[i], ramp[i + 1], at - float(i));
  // What glows adds light and covers nothing.
  return vec4(c.rgb * c.a, c.a * (1.0 - mix(glow[i], glow[i + 1], at - float(i))));
}`;

const CARDS = [`${PROJECT}
${AGING}
in vec4 a;  // place and age
in vec4 b;  // speed and a random number
uniform vec2 sizes;
uniform float turns, frames, moves;
out vec2 first, second, corner;
out float share, depth;
out vec4 tint;
vec2 onSheet(float frame, vec2 c) { return (vec2(mod(frame, 4.0), floor(frame / 4.0)) + 0.5 + vec2(0.49, -0.49) * c) / 4.0; }
void main() {
  corner = vec2(gl_VertexID & 1, gl_VertexID >> 1) * 2.0 - 1.0;
  float age = a.w, random = b.w;
  float size = mix(sizes.x, sizes.y, mix(0.4, sqrt(age), ages)) * (0.65 + 0.7 * random);
  float angle = 6.283 * random * 7.0 + (random - 0.5) * age * 2.5;
  vec2 c = mat2(cos(angle), sin(angle), -sin(angle), cos(angle)) * corner * size;
  // The rows of the matrix are the directions of the screen in the world.
  vec3 right = mix(vec3(1.0, 0.0, 0.0), transpose(look)[0], turns);
  vec3 up = mix(vec3(0.0, 1.0, 0.0), transpose(look)[1], turns);
  gl_Position = project(a.xyz + right * c.x + up * c.y);
  depth = gl_Position.w;
  float at = moves > 0.5 ? age * 15.0 : floor(fract(random * 13.0) * frames);
  first = onSheet(floor(at), corner);
  second = onSheet(min(floor(at) + 1.0, 15.0), corner);
  share = moves > 0.5 ? fract(at) : 0.0;
  tint = colorAt(age);
}`, `#version 300 es
precision highp float;
uniform sampler2D sheet;
uniform highp sampler2D depths;
uniform float pictures, soft, shaded;
in vec2 first, second, corner;
in float share, depth;
in vec4 tint;
out vec4 pixel;
void main() {
  // The same projection backwards: how far the thing behind this pixel is.
  float behind = 0.1017 / (2.0339 - 2.0 * texelFetch(depths, ivec2(gl_FragCoord.xy), 0).r);
  float gap = behind - depth;
  if (gap < 0.0) discard;
  vec2 s = mix(texture(sheet, first).rg, texture(sheet, second).rg, share);
  if (pictures < 0.5) s = vec2(0.55, 1.0);
  if (pictures > 1.5) s = vec2(pow(max(1.0 - dot(corner, corner), 0.0), 2.0), 1.0);
  float light = mix(1.0, 0.4 + 0.75 * s.g, shaded);
  pixel = vec4(tint.rgb * light, tint.a) * s.r;
  if (soft > 0.0) pixel *= clamp(gap / soft, 0.0, 1.0);
}`];

/** A strip between two places that a particle had one after the other. */
const TRAILS = [`${PROJECT}
${AGING}
in vec4 a, older;
uniform float width, part, piece;
out vec4 tint;
out float across, depth;
void main() {
  float end = float(gl_VertexID >> 1);
  across = float(gl_VertexID & 1) * 2.0 - 1.0;
  vec3 way = older.xyz - a.xyz;
  // The place in the pool has a new particle now, so there is nothing to connect.
  bool same = older.w <= a.w && dot(way, way) > 1e-10;
  vec3 side = normalize(cross(way + vec3(0.0, 1e-7, 0.0), transpose(look)[2]));
  float left = 1.0 - part - piece * end;
  vec3 p = mix(a.xyz, older.xyz, end) + side * across * width * (0.35 + 0.65 * left);
  gl_Position = same ? project(p) : vec4(2.0, 2.0, 2.0, 1.0);
  depth = gl_Position.w;
  tint = colorAt(a.w) * left * left;
}`, `#version 300 es
precision highp float;
uniform highp sampler2D depths;
in vec4 tint;
in float across, depth;
out vec4 pixel;
void main() {
  if (0.1017 / (2.0339 - 2.0 * texelFetch(depths, ivec2(gl_FragCoord.xy), 0).r) < depth) discard;
  pixel = tint * (1.0 - across * across);
}`];

/** Floor, ball and box as triangles with place, normal and material. */
function things([x, y, z, radius]) {
  const out = [];
  const quad = (a, b, c, d, n, kind) => {
    for (const p of [a, b, c, a, c, d]) out.push(...p, ...(n ?? p.map((v, k) => (v - [x, y, z][k]) / radius)), kind);
  };
  quad([-6, 0, -6], [-6, 0, 6], [6, 0, 6], [6, 0, -6], [0, 1, 0], 0);
  const [ROWS, COLUMNS] = [24, 40];
  const at = (i, j) => {
    const [up, round] = [(Math.PI * i) / ROWS, (2 * Math.PI * j) / COLUMNS];
    return [x + radius * Math.sin(up) * Math.cos(round), y + radius * Math.cos(up), z + radius * Math.sin(up) * Math.sin(round)];
  };
  for (let i = 0; i < ROWS; i++) for (let j = 0; j < COLUMNS; j++) quad(at(i, j), at(i, j + 1), at(i + 1, j + 1), at(i + 1, j), null, 1);
  const [low, high] = [[-1.6, 0, -0.45], [-0.95, 0.55, 0.2]];
  for (let axis = 0; axis < 3; axis++) {
    for (const end of [0, 1]) {
      const p = (u, v) => {
        const c = [0, 0, 0];
        c[axis] = end ? high[axis] : low[axis];
        [u, v].forEach((s, k) => (c[(axis + 1 + k) % 3] = s ? high[(axis + 1 + k) % 3] : low[(axis + 1 + k) % 3]));
        return c;
      };
      const n = [0, 0, 0];
      n[axis] = end ? 1 : -1;
      quad(p(0, 0), p(1, 0), p(1, 1), p(0, 1), n, 2);
    }
  }
  return new Float32Array(out);
}

export class ParticleCard {
  constructor(view, ball) {
    this.view = view;
    this.canvas = document.createElement("canvas");
    const gl = this.canvas.getContext("webgl2", { antialias: false, alpha: false, preserveDrawingBuffer: true });
    if (!gl) throw new Error("this browser has no WebGL 2");
    this.gl = gl;
    this.things = program(gl, THINGS, ["position", "normal", "kind"]);
    this.copy = program(gl, COPY, []);
    this.cards = program(gl, CARDS, ["a", "b"]);
    this.trails = program(gl, TRAILS, ["a", "older"]);

    const mesh = things(ball);
    this.corners = mesh.length / 7;
    this.solid = gl.createVertexArray();
    gl.bindVertexArray(this.solid);
    gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer());
    gl.bufferData(gl.ARRAY_BUFFER, mesh, gl.STATIC_DRAW);
    [[3, 0], [3, 12], [1, 24]].forEach(([size, at], i) => {
      gl.enableVertexAttribArray(i);
      gl.vertexAttribPointer(i, size, gl.FLOAT, false, 28, at);
    });

    this.past = Array.from({ length: PAST }, () => ({ buffer: gl.createBuffer(), count: 0 }));
    this.now = 0;
    this.moving = gl.createVertexArray();
    this.single = gl.createVertexArray();
    this.sheet = gl.createTexture();
    [this.color, this.depth] = [gl.createTexture(), gl.createTexture()];
    this.frame = gl.createFramebuffer();
    this.timer = gl.getExtension("EXT_disjoint_timer_query_webgl2");
    this.waiting = [];
    /** Milliseconds on the graphics card, or null if the browser does not tell. */
    this.spent = null;
    /** Pixels of the picture per pixel of the stage. Slow graphics cards get fewer. */
    this.detail = 1;
    this.rest = 0;
    /** Milliseconds for the pixels of a picture with all details, as far as we know. */
    this.fill = Infinity;
  }

  /**
   * Draws a few particles to find out what takes the time on this device: with a weak graphics card it is
   * the pixels, and without one it is the number of particles.
   *
   * It picks the number of pixels, and returns how many particles still move smoothly.
   */
  measure(kind, stages, data, scale) {
    const { gl } = this;
    const all = data.length / 8;
    const time = (count, detail) => {
      this.detail = detail;
      this.forget();
      for (let i = 0; i < PAST; i++) this.send(data.subarray(0, 8 * count), true);
      const start = performance.now();
      this.draw(kind, stages, scale);
      gl.readPixels(0, 0, 1, 1, gl.RGBA, gl.UNSIGNED_BYTE, new Uint8Array(4));
      return performance.now() - start;
    };
    // The first picture takes longer, because the shaders are not ready yet.
    time(1, LEAST);
    const few = time(1, LEAST);
    const many = Math.min(time(all, LEAST), time(all, LEAST));
    this.fill = Math.max(0, time(all, 1) - many);
    this.detail = Math.max(LEAST, Math.min(1, Math.sqrt(FILL / this.fill)));
    this.forget();
    return (all * TIME) / Math.max(1e-6, many - few);
  }

  /**
   * Takes the milliseconds of one picture, and changes the number of pixels if it was slow or very fast.
   * `late` is the number of pictures that are still on their way with the old number.
   */
  judge(spent, late = 0) {
    if (this.rest-- > 0 || (spent > 5 && spent < 22)) return;
    // Fewer pixels do not help if something else takes the time.
    if (spent > 22 && this.fill * this.detail ** 2 < 0.4 * spent) return;
    // The time grows with the number of pixels, which is the square of this number.
    const wanted = Math.max(LEAST, Math.min(1, this.detail * Math.max(0.3, Math.min(1.2, Math.sqrt(12 / spent)))));
    if (wanted === this.detail) return;
    this.detail = wanted;
    this.rest = late;
  }

  /** Takes a sheet of 4 × 4 pictures. */
  pictures(bytes) {
    const { gl } = this;
    gl.bindTexture(gl.TEXTURE_2D, this.sheet);
    gl.pixelStorei(gl.UNPACK_ALIGNMENT, 1);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RG8, 4 * SIDE, 4 * SIDE, 0, gl.RG, gl.UNSIGNED_BYTE, bytes);
    // Smaller copies would mix neighbors on the sheet, so only the first two are used.
    gl.generateMipmap(gl.TEXTURE_2D);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAX_LEVEL, 2);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR_MIPMAP_LINEAR);
  }

  resize() {
    const { gl, canvas, view } = this;
    const [width, height] = [view.canvas.width, view.canvas.height].map((v) => Math.max(1, Math.round(this.detail * v)));
    if (canvas.width === width && canvas.height === height && this.ready) return;
    [canvas.width, canvas.height] = [width, height];
    this.ready = true;
    for (const [texture, inside, format, type] of [[this.color, gl.RGBA8, gl.RGBA, gl.UNSIGNED_BYTE], [this.depth, gl.DEPTH_COMPONENT24, gl.DEPTH_COMPONENT, gl.UNSIGNED_INT]]) {
      gl.bindTexture(gl.TEXTURE_2D, texture);
      gl.texImage2D(gl.TEXTURE_2D, 0, inside, width, height, 0, format, type, null);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.NEAREST);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.NEAREST);
    }
    gl.bindFramebuffer(gl.FRAMEBUFFER, this.frame);
    gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, this.color, 0);
    gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.DEPTH_ATTACHMENT, gl.TEXTURE_2D, this.depth, 0);
  }

  /** Forgets where the particles were. */
  forget() {
    for (const slot of this.past) slot.count = 0;
  }

  /** Takes the numbers of `ParticlePool.data`. `next` keeps the old ones for the trails. */
  send(data, next) {
    const { gl } = this;
    if (next) this.now = (this.now + 1) % PAST;
    const slot = this.past[this.now];
    slot.count = data.length / 8;
    this.latest = data;
    gl.bindBuffer(gl.ARRAY_BUFFER, slot.buffer);
    gl.bufferData(gl.ARRAY_BUFFER, data, gl.STREAM_DRAW);
  }

  /** Draws everything and returns the number of calls for the particles. */
  draw(kind, stages, scale) {
    this.resize();
    const { gl, canvas } = this;
    const start = performance.now();
    this.startTimer();
    gl.bindFramebuffer(gl.FRAMEBUFFER, this.frame);
    gl.viewport(0, 0, canvas.width, canvas.height);
    gl.clearColor(...kind.sky.map((v) => Math.sqrt(0.5 * v)), 1);
    gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
    gl.enable(gl.DEPTH_TEST);
    gl.disable(gl.BLEND);
    look(gl, this.things, this.view);
    const { at } = this.things;
    gl.uniform1f(at.lift, 0);
    gl.uniform3fv(at.sky, kind.sky);
    gl.uniform3fv(at.sun, kind.sun);
    gl.uniform3fv(at.lamp, kind.lamp);
    gl.uniform3fv(at.lampPlace, kind.lampPlace);
    gl.bindVertexArray(this.solid);
    gl.drawArrays(gl.TRIANGLES, 0, this.corners);

    gl.bindFramebuffer(gl.FRAMEBUFFER, null);
    gl.disable(gl.DEPTH_TEST);
    [this.color, this.depth, this.sheet].forEach((texture, i) => {
      gl.activeTexture(gl.TEXTURE0 + i);
      gl.bindTexture(gl.TEXTURE_2D, texture);
    });
    gl.useProgram(this.copy.program);
    gl.uniform1i(this.copy.at.colors, 0);
    gl.drawArrays(gl.TRIANGLES, 0, 3);

    gl.enable(gl.BLEND);
    // The colors are already multiplied by the opacity. So one rule covers glowing and covering.
    gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA);
    let calls = 0;
    if (stages.trails) calls += this.drawTrails(kind, stages, scale);
    calls += this.drawCards(kind, stages, scale);
    gl.activeTexture(gl.TEXTURE0);
    this.stopTimer();
    if (this.spent === null) {
      // Without a timer, reading a pixel waits until the picture is ready.
      gl.readPixels(0, 0, 1, 1, gl.RGBA, gl.UNSIGNED_BYTE, new Uint8Array(4));
      this.judge(performance.now() - start);
    }
    this.view.context.drawImage(canvas, 0, 0, this.view.width, this.view.height);
    return calls;
  }

  aging({ at }, kind, stages) {
    const { gl } = this;
    gl.uniform1f(at.lift, 0);
    gl.uniform4fv(at["ramp[0]"], kind.ramp.flat());
    gl.uniform1fv(at["glow[0]"], kind.glow);
    gl.uniform1f(at.ages, stages.ages ? 1 : 0);
    gl.uniform1i(at.depths, 1);
  }

  drawCards(kind, stages, scale) {
    const { gl } = this;
    const { at } = this.cards;
    look(gl, this.cards, this.view);
    this.aging(this.cards, kind, stages);
    gl.uniform2f(at.sizes, kind.sizes[0] * scale, kind.sizes[1] * scale);
    gl.uniform1f(at.turns, stages.faces ? 1 : 0);
    gl.uniform1f(at.frames, kind.sheet === "flakes" || !stages.moves ? 16 : 1);
    gl.uniform1f(at.moves, stages.moves && kind.sheet === "puffs" ? 1 : 0);
    gl.uniform1f(at.pictures, !stages.pictures ? 0 : kind.sheet ? 1 : 2);
    gl.uniform1f(at.shaded, kind.shaded);
    gl.uniform1f(at.soft, stages.soft ? kind.soft / this.view.far : 0);
    gl.uniform1i(at.sheet, 2);
    const slot = this.past[this.now];
    if (stages.together) {
      gl.bindVertexArray(this.moving);
      gl.bindBuffer(gl.ARRAY_BUFFER, slot.buffer);
      for (const i of [0, 1]) this.input(i, 16 * i);
      gl.drawArraysInstanced(gl.TRIANGLE_STRIP, 0, 4, slot.count);
      return 1;
    }
    gl.bindVertexArray(this.single);
    for (let i = 0; i < this.latest.length; i += 8) {
      gl.vertexAttrib4f(0, this.latest[i], this.latest[i + 1], this.latest[i + 2], this.latest[i + 3]);
      gl.vertexAttrib4f(1, this.latest[i + 4], this.latest[i + 5], this.latest[i + 6], this.latest[i + 7]);
      gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4);
    }
    return slot.count;
  }

  drawTrails(kind, stages, scale) {
    const { gl } = this;
    const { at } = this.trails;
    look(gl, this.trails, this.view);
    this.aging(this.trails, kind, stages);
    gl.uniform1f(at.width, 0.55 * kind.sizes[0] * scale);
    gl.uniform1f(at.piece, 1 / (PAST - 1));
    gl.bindVertexArray(this.moving);
    let calls = 0;
    for (let k = 0; k < PAST - 1; k++) {
      const [newer, older] = [k, k + 1].map((back) => this.past[(this.now - back + PAST) % PAST]);
      if (older.count !== newer.count) break;
      gl.uniform1f(at.part, k / (PAST - 1));
      [newer, older].forEach(({ buffer }, i) => {
        gl.bindBuffer(gl.ARRAY_BUFFER, buffer);
        this.input(i, 0);
      });
      gl.drawArraysInstanced(gl.TRIANGLE_STRIP, 0, 4, newer.count);
      calls++;
    }
    return calls;
  }

  /** One value of four numbers for each particle instead of each corner. */
  input(i, offset) {
    const { gl } = this;
    gl.enableVertexAttribArray(i);
    gl.vertexAttribPointer(i, 4, gl.FLOAT, false, PER_PARTICLE, offset);
    gl.vertexAttribDivisor(i, 1);
  }

  startTimer() {
    const { gl, timer } = this;
    if (!timer) return;
    // The answers come some pictures later.
    while (this.waiting.length && gl.getQueryParameter(this.waiting[0], gl.QUERY_RESULT_AVAILABLE)) {
      const query = this.waiting.shift();
      if (!gl.getParameter(timer.GPU_DISJOINT_EXT)) {
        const now = gl.getQueryParameter(query, gl.QUERY_RESULT) / 1e6;
        this.spent = this.spent === null ? now : this.spent + 0.08 * (now - this.spent);
        this.judge(now, 8);
      }
      gl.deleteQuery(query);
    }
    this.running = this.waiting.length < 6 ? gl.createQuery() : null;
    if (this.running) gl.beginQuery(timer.TIME_ELAPSED_EXT, this.running);
  }

  stopTimer() {
    if (!this.running) return;
    this.gl.endQuery(this.timer.TIME_ELAPSED_EXT);
    this.waiting.push(this.running);
    this.running = null;
  }
}
