// Error diffusion pixel by pixel: what one pixel loses goes to its neighbors.

import { colors, mix } from "../view.js";
import { caption, choice, controls, h, player, readouts } from "../ui.js";
import { box, head, letters, setHeight, sheet } from "../flat.js";

const [WIDTH, HEIGHT] = [8, 5];
/** The two inks, dark and bright. */
const INKS = ["#1f2a56", "#ffe9b8"];
const KERNELS = [["floyd", "Floyd-Steinberg"], ["jarvis", "Jarvis, Judice, Ninke"], ["atkinson", "Atkinson"]];
const percent = (v) => `${Math.round(100 * v)}%`.replace("-", "−");
const signed = (v) => `${v < 0 ? "−" : "+"}${Math.abs(100 * v).toFixed(1)}%`;
/** The number of a screen for an amount of light, as in algorithms::images::dithering::to_screen. */
const toScreen = (v) => (v <= 0.0031308 ? 12.92 * v : 1.055 * v ** (1 / 2.4) - 0.055);
const paint = (v) => mix(...INKS, toScreen(Math.max(0, Math.min(1, v))));

// A shade that gets brighter to the lower right.
const START = Float32Array.from({ length: WIDTH * HEIGHT }, (_, i) =>
  0.12 + 0.7 * ((i % WIDTH) / (WIDTH - 1)) * 0.75 + 0.175 * (Math.floor(i / WIDTH) / (HEIGHT - 1)));

export function mount(root, { diffusionSteps, diffusionKernel }) {
  const kind = choice(root, "Who gets the fraction", KERNELS, "floyd", () => restart());
  const columns = h("div", { class: "main-side" });
  root.append(columns);
  const [left, right] = [h("div"), h("div")];
  columns.append(left, right);
  left.append(h("h3", {}, "The picture"));
  const grid = sheet(left, "Pixels with their amount of light. Finished ones have one of two colors.");
  right.append(h("h3", {}, "Where the fraction goes"));
  const parts = sheet(right, "The parts of the error that each neighbor gets", "small");
  const out = readouts(right, { wanted: "It wants", chosen: "It gets", error: "Left over", start: "Light at the start", now: "Light now" });
  const say = caption(left);
  const steps = player(left, { label: "Pixel", onChange: () => compute(), interval: 0.55 });
  const zigzag = controls(left).toggle("Every second row backward", false, () => restart());

  let values = START;
  let last = null;
  let kernel = { parts: [], of: 1 };
  let dirty = true;

  function restart() {
    const flat = diffusionKernel(kind.value);
    kernel = { parts: [], of: flat.at(-1) };
    for (let i = 0; i + 2 < flat.length; i += 3) kernel.parts.push([...flat.slice(i, i + 3)]);
    steps.setMax(WIDTH * HEIGHT);
  }

  function compute() {
    const flat = diffusionSteps(START, WIDTH, kind.value, zigzag.checked, steps.step);
    values = flat.subarray(0, START.length);
    const [x, y, wanted, chosen, forward] = flat.subarray(START.length);
    last = steps.step ? { x, y, wanted, chosen, forward, error: wanted - chosen } : null;
    const sum = (list) => list.reduce((s, v) => s + v, 0);
    out.set({
      wanted: last ? percent(wanted) : "–",
      chosen: last ? percent(chosen) : "–",
      error: last ? signed(last.error) : "–",
      start: `${sum(START).toFixed(2)} pixels`,
      now: `${sum(values).toFixed(2)} pixels`,
    });
    say(words());
    dirty = true;
  }

  function words() {
    if (!last) return "Each number is an amount of light. But there are only two colors, dark with 0% and bright with 100%.";
    const { wanted, chosen, error } = last;
    const first = `This pixel wants ${percent(wanted)} light. The closest color is ${chosen ? "bright" : "dark"} with ${percent(chosen)}. `;
    const [, , weight] = kernel.parts[0];
    const rest = error < 0
      ? `So it is ${percent(-error)} too bright, and its neighbors get darker by that amount in total.`
      : `So ${percent(error)} are lost here, and its neighbors get them.`;
    const next = ` The next one gets ${weight}/${kernel.of} of it, which is ${signed((error * weight) / kernel.of)}.`;
    return first + rest + (kind.value === "atkinson" ? " Atkinson hands on only six eighths. The rest is dropped." : next);
  }

  /** The neighbor of the last pixel for a part of the kernel, or nothing if it is outside. */
  function neighbor([right, down]) {
    const [x, y] = [last.x + right * last.forward, last.y + down];
    return x >= 0 && x < WIDTH && y < HEIGHT ? [x, y] : null;
  }

  function drawGrid() {
    grid.clear();
    const { context: c, width, height } = grid;
    const size = Math.min((width - 16) / WIDTH, 78);
    setHeight(grid, size * HEIGHT + 18);
    const [ox, oy] = [(width - size * WIDTH) / 2, (height - size * HEIGHT) / 2];
    const corner = (x, y) => [ox + x * size, oy + y * size];
    const middle = (x, y) => [ox + (x + 0.5) * size, oy + (y + 0.5) * size];
    const done = (x, y) => {
      const place = zigzag.checked && y % 2 ? WIDTH - 1 - x : x;
      return y * WIDTH + place < steps.step;
    };
    const letter = Math.max(9, Math.min(15, 0.27 * size));
    values.forEach((v, i) => {
      const [x, y] = [i % WIDTH, Math.floor(i / WIDTH)];
      c.fillStyle = paint(v);
      c.fillRect(...corner(x, y), size - 1, size - 1);
      if (!done(x, y)) letters(c, percent(v), ...middle(x, y), { size: letter, color: v > 0.3 ? INKS[0] : INKS[1], weight: 500 });
    });
    if (last) {
      for (const part of kernel.parts) {
        const at = neighbor(part);
        if (!at) continue;
        box(c, ...corner(...at).map((v) => v + 1), size - 3, size - 3, { stroke: colors.s1, line: 2.5, radius: 3 });
        // On a phone, there is only room for these numbers in the picture of the kernel.
        if (size < 48) continue;
        const [cx, cy] = middle(...at);
        letters(c, signed((last.error * part[2]) / kernel.of), cx, cy + 0.3 * size, { size: 0.82 * letter, color: values[at[1] * WIDTH + at[0]] > 0.3 ? INKS[0] : INKS[1], weight: 700 });
      }
      const from = middle(last.x, last.y);
      for (const part of kernel.parts) {
        const at = neighbor(part);
        if (!at || Math.max(Math.abs(part[0]), part[1]) > 1) continue;
        const to = middle(...at);
        const between = (t) => [from[0] + t * (to[0] - from[0]), from[1] + t * (to[1] - from[1])];
        head(c, from, between(0.6), colors.s1, 0.2 * size);
      }
      box(c, ...corner(last.x, last.y).map((v) => v - 1), size + 1, size + 1, { stroke: colors.s2, line: 3.5, radius: 4 });
    }
    grid.flush();
  }

  function drawParts() {
    parts.clear();
    const { context: c, width, height } = parts;
    const size = Math.min((width - 12) / 5, (height - 12) / 3);
    const [ox, oy] = [(width - 5 * size) / 2, (height - 3 * size) / 2];
    const forward = last?.forward ?? 1;
    const largest = Math.max(...kernel.parts.map((p) => p[2]));
    const cell = (right, down, look) => box(c, ox + (2 + right * forward) * size + 1, oy + down * size + 1, size - 3, size - 3, { radius: 5, ...look });
    const text = (words, right, down, look, y = 0.5) => letters(c, words, ox + (2.5 + right * forward) * size, oy + (down + y) * size, look);
    for (let down = 0; down < 3; down++) for (let right = down ? -2 : 1; right < 3; right++) cell(right, down, { stroke: colors.line, line: 1 });
    cell(0, 0, { fill: colors.s2 });
    text(forward > 0 ? "→" : "←", 0, 0, { size: 0.42 * size, color: colors.stage });
    for (const [right, down, weight] of kernel.parts) {
      cell(right, down, { fill: mix(colors.stage, colors.s1, 0.12 + (0.33 * weight) / largest), stroke: colors.s1 });
      text(`${weight}/${kernel.of}`, right, down, { size: Math.min(16, 0.3 * size) }, last ? 0.36 : 0.5);
      if (last) text(signed((last.error * weight) / kernel.of), right, down, { size: Math.min(13, 0.23 * size), color: colors["ink-2"] }, 0.72);
    }
    parts.flush();
  }

  restart();
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      steps.tick(dt);
      if (!dirty && !grid.dirty && !parts.dirty) return;
      dirty = grid.dirty = parts.dirty = false;
      drawGrid();
      drawParts();
    },
  };
}
