// A scene that turns, drawn with a few colors only. On the left with bands, on the right with dots.

import { View, colors } from "../view.js";
import { caption, choice, controls, h, readouts, stage } from "../ui.js";
import { PROJECT, look, program } from "../surface.js";

const METHODS = [["bayer", "Bayer 8 × 8"], ["blue", "Blue noise"], ["gradient", "Gradient noise"], ["none", "All colors"]];
const WORDS = {
  bayer: "Each pixel compares its fraction with a threshold from a small table that repeats. You can see the pattern of the table.",
  blue: "The thresholds come from a tile of blue noise. It has no pattern that the eye can follow.",
  gradient: "The threshold comes from one short formula, so there is no table to read. Many games do it like that.",
  none: "This is what the graphics card computes before the colors get few.",
};
/** The side of the tile with blue noise. */
const TILE = 64;

// The same steps as in algorithms::images::dithering: from_screen, to_screen, between and dot.
const FINISH = `
uniform int method, levels, turn;
uniform float split;
uniform sampler2D tile;
out vec4 pixel;

vec3 fromScreen(vec3 v) { return mix(v / 12.92, pow((v + 0.055) / 1.055, vec3(2.4)), step(0.04045, v)); }
vec3 toScreen(vec3 v) { return mix(12.92 * v, 1.055 * pow(v, vec3(1.0 / 2.4)) - 0.055, step(0.0031308, v)); }

float bayer(ivec2 p) {
  int rank = 0;
  for (int bit = 0; bit < 3; bit++) {
    int a = p.x >> bit & 1, b = p.y >> bit & 1;
    rank = rank << 2 | (a ^ b) << 1 | b;
  }
  return (float(rank) + 0.5) / 64.0;
}
float gradientNoise(vec2 p) {
  p += 5.588238 * float(turn % 64);
  return fract(52.982918 * fract(dot(p, vec2(0.06711056, 0.00583715))));
}
void finish(vec3 light) {
  light = clamp(light, 0.0, 1.0);
  ivec2 p = ivec2(gl_FragCoord.xy);
  if (method == 3 && gl_FragCoord.x > split) {
    pixel = vec4(toScreen(light), 1.0);
    return;
  }
  float threshold = 0.5;
  if (gl_FragCoord.x > split) {
    threshold = method == 0 ? bayer(p)
      : method == 1 ? fract((255.0 * texelFetch(tile, p % ${TILE}, 0).r + 0.5) / 256.0 + 0.618034 * float(turn % 64))
      : gradientNoise(vec2(p));
  }
  float steps = float(levels - 1);
  vec3 below = min(floor(toScreen(light) * steps), steps - 1.0);
  vec3 low = fromScreen(below / steps), high = fromScreen((below + 1.0) / steps);
  vec3 part = (light - low) / (high - low);
  pixel = vec4((below + step(threshold, part)) / steps, 1.0);
}`;

const THINGS = [`${PROJECT}
in vec3 position, normal;
in float kind;
out vec3 world, facing;
flat out int what;
void main() {
  gl_Position = project(position);
  world = position;
  facing = normal;
  what = int(kind + 0.5);
}`, `#version 300 es
precision highp float;
in vec3 world, facing;
flat in int what;
uniform vec3 lamp;
${FINISH}
void main() {
  vec3 paint = what == 0 ? vec3(0.42, 0.5, 0.78) : what == 1 ? vec3(0.95, 0.62, 0.1) : what == 2 ? vec3(0.12, 0.5, 0.42) : vec3(0.75, 0.13, 0.2);
  vec3 way = lamp - world;
  float d = length(way);
  float light = max(dot(normalize(facing), way / d), 0.0) * 2.6 / (d * d);
  // Far away on the floor, it gets as dark as the background.
  float near = what == 0 ? 1.0 - smoothstep(1.0, 2.1, length(world.xz)) : 1.0;
  vec3 sky = vec3(0.06, 0.09, 0.2) * (0.6 + 0.4 * normalize(facing).y);
  finish(paint * (light * vec3(1.0, 0.9, 0.75) + sky) * near + vec3(0.012, 0.012, 0.03));
}`];
const NIGHT = [`#version 300 es
out vec2 at;
void main() {
  at = vec2(gl_VertexID & 1, gl_VertexID >> 1) * 4.0 - 1.0;
  gl_Position = vec4(at, 1.0, 1.0);
}`, `#version 300 es
precision highp float;
in vec2 at;
${FINISH}
void main() {
  float up = 0.5 + 0.5 * at.y;
  finish(mix(vec3(0.012, 0.012, 0.03), vec3(0.05, 0.1, 0.3), up * up));
}`];

export function mount(root, { blueThresholds, edgeScene }) {
  const method = choice(root, "Where the thresholds come from", METHODS, "blue", () => explain());
  const canvas = stage(root, "A duck, a box and a ring in the light of a lamp, with few colors. Drag to turn, and drag the line to compare.", "tall");
  const view = new View(canvas, { target: [0, 0.07, 0.1], fit: [2.1, 1.5], yaw: 0.5, pitch: 0.32 });
  const say = caption(root);
  const bar = controls(root);
  const levels = bar.slider("Levels per color", { min: 2, max: 32, value: 4 }, () => explain());
  const pixel = bar.slider("Size of a pixel", { min: 1, max: 6, value: 2 }, () => (dirty = count = true));
  const changing = bar.toggle("New noise in every frame", false, () => (dirty = true));
  const turning = bar.toggle("Keep turning", !matchMedia("(prefers-reduced-motion: reduce)").matches);
  const out = readouts(root, { speed: "Pictures per second", pixels: "Pixels", colors: "Different colors on the right" });

  const surface = document.createElement("canvas");
  const gl = surface.getContext("webgl2", { antialias: false, alpha: false, preserveDrawingBuffer: false });
  if (!gl) throw new Error("this browser has no WebGL 2, which this demo needs");
  let lost = false;
  surface.addEventListener("webglcontextlost", () => (lost = true));
  const [things, night] = [program(gl, THINGS, ["position", "normal", "kind"]), program(gl, NIGHT, [])];
  const corners = edgeScene(64);
  const scene = gl.createVertexArray();
  gl.bindVertexArray(scene);
  gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer());
  gl.bufferData(gl.ARRAY_BUFFER, corners, gl.STATIC_DRAW);
  [[3, 0], [3, 12], [1, 24]].forEach(([size, offset], slot) => {
    gl.enableVertexAttribArray(slot);
    gl.vertexAttribPointer(slot, size, gl.FLOAT, false, 28, offset);
  });
  const nothing = gl.createVertexArray();
  gl.bindTexture(gl.TEXTURE_2D, gl.createTexture());
  gl.pixelStorei(gl.UNPACK_ALIGNMENT, 1);
  gl.texImage2D(gl.TEXTURE_2D, 0, gl.R8, TILE, TILE, 0, gl.RED, gl.UNSIGNED_BYTE, blueThresholds(TILE));
  for (const side of [gl.TEXTURE_MIN_FILTER, gl.TEXTURE_MAG_FILTER]) gl.texParameteri(gl.TEXTURE_2D, side, gl.NEAREST);

  /** The place of the line between both halves, as a part of the width. */
  let split = 0.5;
  let frame = 0;
  let frames = 0;
  let lamp = 0.6;
  let time = 1 / 60;
  let count = true;
  let dirty = true;

  function explain() {
    dirty = count = true;
    say(`${WORDS[method.value]} On the left, each pixel takes the closest of ${levels.value} levels, and the light falls into bands.`);
  }

  function render(scale) {
    const [width, height] = [canvas.width, canvas.height].map((v) => Math.ceil(v / scale));
    if (surface.width !== width || surface.height !== height) [surface.width, surface.height] = [width, height];
    gl.viewport(0, 0, width, height);
    gl.enable(gl.DEPTH_TEST);
    gl.depthFunc(gl.LEQUAL);
    gl.clear(gl.DEPTH_BUFFER_BIT);
    for (const used of [night, things]) {
      if (used === things) look(gl, things, view);
      else gl.useProgram(night.program);
      const { at } = used;
      gl.uniform1i(at.method, METHODS.findIndex(([key]) => key === method.value));
      gl.uniform1i(at.levels, levels.value);
      gl.uniform1i(at.turn, frame);
      gl.uniform1i(at.tile, 0);
      gl.uniform1f(at.split, split * width);
      gl.uniform3f(at.lamp ?? null, 1.5 * Math.cos(lamp), 1.7, 1.5 * Math.sin(lamp));
      gl.bindVertexArray(used === things ? scene : nothing);
      gl.drawArrays(gl.TRIANGLES, 0, used === things ? corners.length / 7 : 3);
    }
  }

  /** The different colors on the right side. */
  function countColors() {
    const { width, height } = surface;
    const from = Math.min(width - 1, Math.ceil(split * width) + 1);
    const bytes = new Uint8Array(4 * (width - from) * height);
    gl.readPixels(from, 0, width - from, height, gl.RGBA, gl.UNSIGNED_BYTE, bytes);
    return new Set(new Uint32Array(bytes.buffer)).size;
  }

  function draw() {
    dirty = view.dirty = false;
    if (lost) return;
    const scale = Math.max(1, Math.round((pixel.value * canvas.width) / view.width));
    render(scale);
    if (count) {
      count = false;
      out.set({ colors: countColors(), pixels: `${surface.width} × ${surface.height}` });
    }
    view.clear();
    const { context: c } = view;
    c.save();
    c.setTransform(1, 0, 0, 1, 0, 0);
    c.imageSmoothingEnabled = false;
    // The rows of WebGL start at the bottom, so the pixels are cut off at the top.
    c.drawImage(surface, 0, canvas.height - surface.height * scale, surface.width * scale, surface.height * scale);
    c.restore();
    const x = split * view.width;
    c.fillStyle = colors.s2;
    c.fillRect(x - 1.5, 0, 3, view.height);
    c.beginPath();
    c.arc(x, view.height / 2, 11, 0, 7);
    c.fill();
    c.fillStyle = colors.stage;
    for (const side of [-1, 1]) {
      c.beginPath();
      c.moveTo(x + 7 * side, view.height / 2);
      c.lineTo(x + 2.5 * side, view.height / 2 - 4);
      c.lineTo(x + 2.5 * side, view.height / 2 + 4);
      c.fill();
    }
    view.flush();
  }

  // The line is moved in the pixels of the canvas, not in the scene. This runs before the view turns.
  let held = false;
  const place = (event) => (event.clientX - canvas.getBoundingClientRect().left) / view.width;
  canvas.addEventListener("pointerdown", (event) => {
    held = Math.abs(place(event) - split) * view.width < 18;
    view.busy = held;
    if (held) canvas.setPointerCapture(event.pointerId);
  }, { capture: true });
  canvas.addEventListener("pointermove", (event) => {
    if (!held) return;
    split = Math.max(0.03, Math.min(0.97, place(event)));
    dirty = true;
  });
  for (const end of ["pointerup", "pointercancel"]) canvas.addEventListener(end, () => ((held = view.busy = false), (count = true)));

  explain();
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      if (turning.checked && !canvas.matches(":active")) {
        view.turn(0.25 * Math.min(dt, 0.1), 0);
        lamp += 0.4 * Math.min(dt, 0.1);
      }
      if (changing.checked) {
        frame += 1;
        dirty = true;
      }
      if (!dirty && !view.dirty) return;
      draw();
      time += 0.05 * (dt - time);
      if (++frames % 20 === 0) out.set({ speed: Math.round(1 / Math.max(time, 1e-3)) });
    },
  };
}
