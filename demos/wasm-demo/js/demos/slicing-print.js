// A whole filament print, move by move, with the commands that the printer reads.

import { View, colors, fade } from "../view.js";
import { caption, choice, controls, digits, h, legend, readouts, stage } from "../ui.js";
import { NozzlePath, PrintPainter, Sheet, drawNozzle, drawPlate, kindColor, label, sizeOf, unpackLines, unpackTriangles, upright } from "../slicer.js";
import { PARTS } from "./slicing.js";

/** Lines of G-code that are shown at once. */
const CODE = 7;
/** Grams in a cubic millimeter of PLA, a common plastic for printing. */
const PLA = 1.24e-3;
const THREAD = Math.PI * (1.75 / 2) ** 2;
/** Seconds that the finished part stays before it starts again. */
const PAUSE = 4;
const WHAT = ["The nozzle moves on without printing.", "It prints a support that is broken off later.", "It prints a wall along the outline.", "It prints the infill, a loose pattern on the inside."];
const clockText = (s) => (s < 60 ? `${Math.round(s)} s` : `${Math.floor(s / 60)} min ${String(Math.round(s % 60)).padStart(2, "0")} s`);

export function mount(root, { FilamentSlicer }) {
  const part = choice(root, "Part", PARTS, "arch", () => build());
  const [left, right] = [h("div"), h("div")];
  root.append(h("div", { class: "main-side print" }, left, right));
  const canvas = stage(left, "The part grows line by line below a moving nozzle. Drag to turn it.", "tall grab");
  legend(left, [["s1", "Walls"], ["s3", "Infill"], ["shape", "Supports"], ["s2", "Nozzle"]]);
  const flat = stage(right, "The print from above");
  const code = h("ol", { class: "code-steps gcode" }, ...Array.from({ length: CODE }, () => h("li")));
  right.append(code);

  const play = h("button", { type: "button", class: "play", onclick: () => toggle() }, "Pause");
  const slider = h("input", { id: "print-layer", type: "range", min: 1, max: 50, value: 1, oninput: () => jump(Number(slider.value)) });
  const shown = h("output", { for: "print-layer" });
  left.append(h("div", { class: "player" }, play, h("label", { for: "print-layer" }, "Layer ", shown), slider));
  const say = caption(left);
  const bar = controls(root);
  const speed = bar.slider("Speed", { min: 0, max: 5, value: 2, format: (v) => `${[1, 5, 20, 50, 100, 200][v]} ×` });
  const tilt = bar.slider("Turn the part over by", { min: 0, max: 180, step: 15, value: 0, format: (v) => `${v}°` }, () => build());
  const density = bar.slider("Filled", { min: 5, max: 60, step: 5, value: 15, format: (v) => `${v} %` }, () => build());
  const pattern = bar.select("Pattern", [["grid", "Grid"], ["lines", "Lines"], ["triangles", "Triangles"], ["gyroid", "Gyroid"]], "gyroid", () => build());
  const supports = bar.toggle("Print supports", true, () => build());
  const numbers = readouts(root, { time: "Time to print", filament: "Filament", weight: "Weight in PLA", support: "Of that, supports", travel: "Ways without printing" });

  const view = new View(canvas, { target: [0, 13, 0], fit: [29, 24], yaw: -0.6, pitch: 0.42 });
  const sheet = new Sheet(flat);
  const painter = new PrintPainter(view);
  const calm = matchMedia("(prefers-reduced-motion: reduce)").matches;
  let slicer = null;
  let path = null;
  let solid = [];
  let layer = -1;
  let time = 0;
  let playing = !calm;
  let dirty = true;

  function build() {
    slicer?.free();
    slicer = new FilamentSlicer(part.value, tilt.value, 2, pattern.value, density.value / 100, 45, supports.checked);
    path = new NozzlePath(slicer.moves(true), slicer.starts(true), slicer.lineWidth, slicer.thickness);
    const size = sizeOf(unpackTriangles(slicer.triangles()));
    view.target = [0, 0.48 * size[2], 0];
    sheet.fit(Math.max(12, size[0] + 3), Math.max(12, size[1] + 4));
    slider.max = slicer.count;
    let [held, travel] = [0, 0];
    for (let i = 0; i < path.count; i++) {
      if (path.kind(i) === 1) held += path.moves[6 * i + 4];
      if (path.kind(i) === 0) travel += path.moves[6 * i + 5];
    }
    const all = path.filament[path.count];
    numbers.set({
      time: clockText(path.seconds),
      filament: `${(all / 1000).toFixed(2)} m`,
      weight: `${digits(all * THREAD * PLA, 2)} g`,
      support: `${Math.round((100 * held) / all)} %`,
      travel: `${Math.round((100 * travel) / path.seconds)} % of the time`,
    });
    time = calm ? path.seconds : 0;
    layer = -1;
    dirty = true;
  }

  /** Goes to the end of a layer. */
  function jump(number) {
    time = path.times[path.first(number)] - 1e-6;
    playing = false;
    dirty = true;
  }

  function toggle() {
    playing = !playing;
    if (playing && time >= path.seconds) time = 0;
    dirty = true;
  }

  function draw() {
    const over = time >= path.seconds;
    const { move, share, place } = path.at(Math.min(time, path.seconds));
    const at = over ? path.count : move + share;
    const here = path.layerOf(move);
    if (here !== layer) {
      layer = here;
      solid = unpackLines(slicer.lines(layer, "solid"));
      slider.value = layer + 1;
    }
    shown.textContent = `${layer + 1} of ${slicer.count}`;
    play.textContent = playing ? "Pause" : "Play";
    say(over ? "Done. Turn the part over with the slider below: a flat side on the plate often needs no support at all." : WHAT[path.kind(move)]);

    view.clear();
    drawPlate(view, 25);
    painter.draw(path, at);
    const [x, y] = view.project(upright(place));
    if (!over) drawNozzle(view.context, x, y, Math.min(1.5, view.width / 440));
    label(view.context, `${(slicer.thickness * (layer + 1)).toFixed(1)} mm high after ${clockText(Math.min(time, path.seconds))}`, 12, 22);

    sheet.clear(`Layer ${layer + 1} from above`);
    sheet.fill(solid, fade(colors.shape, 0.25));
    const [first, last] = [path.first(layer) + 1, path.first(layer + 1)];
    for (const kind of [1, 3, 2]) {
      const [done, ahead] = [[], []];
      for (let i = first; i < last; i++) {
        if (path.kind(i) !== kind) continue;
        const from = path.from(i);
        if (i < at) done.push({ points: [from, path.between(i, Math.min(1, at - i))] });
        if (i + 1 > at) ahead.push({ points: [from, path.to(i)] });
      }
      sheet.stroke(ahead.map(({ points }) => ({ points: points.map((p) => p.slice(0, 2)) })), fade(kindColor(kind), 0.25), 1.2);
      sheet.stroke(done.map(({ points }) => ({ points: points.map((p) => p.slice(0, 2)) })), kindColor(kind), 0.85 * path.width, { real: true });
    }
    if (!over) {
      const [px, py] = sheet.at(place);
      drawNozzle(sheet.c, px, py, 0.7);
    }
    sheet.finish();
    listing(move);
  }

  /** The commands around the current one. */
  function listing(at) {
    const start = Math.max(0, at - Math.floor(CODE / 2));
    [...code.children].forEach((row, i) => {
      const text = slicer.line(true, start + i) || " ";
      if (row.textContent !== text) row.textContent = text;
      row.classList.toggle("on", start + i === at);
    });
    code.style.counterReset = `line ${start}`;
  }

  build();
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      if (playing) {
        const fast = [1, 5, 20, 50, 100, 200][speed.value];
        time += time >= path.seconds ? (dt / PAUSE) * fast : dt * fast;
        if (time >= path.seconds + fast) time = 0;
      }
      if (playing || dirty || view.dirty || sheet.view.dirty) draw();
      dirty = view.dirty = sheet.view.dirty = false;
    },
  };
}
