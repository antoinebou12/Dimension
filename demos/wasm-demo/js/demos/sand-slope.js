// A thin slice of sand from the side. Columns that are too steep next to each other pass sand on.

import { View, colors, mix } from "../view.js";
import { caption, controls, readouts, stage } from "../ui.js";
import { iconButton } from "../icons.js";
import { lineChart } from "../chart.js";
import { clamp } from "../math.js";

const [COLUMNS, SPACING, DEPTH] = [60, 0.005, 0.024];
const WIDTH = COLUMNS * SPACING;
const FINGER = 0.011;
/** Rounds per second while it plays. */
const PACE = 12;
const degrees = (slope) => (Math.atan(slope) * 180) / Math.PI;

export function mount(root, { SandLab }) {
  const canvas = stage(root, "A slice of sand. Drag through it to move the sand", "paint");
  const view = new View(canvas, { flat: true, target: [WIDTH / 2, 0.058, 0], fit: [0.158, 0.066] });
  const bar = controls(root);
  const angle = bar.slider("Angle of rest", { min: 15, max: 55, value: 32, format: (v) => `${v}°` }, (v) => lab.setAngle(v));
  const buttons = {
    play: iconButton(bar, "pause", "Pause", () => run(!running)),
    next: iconButton(bar, "next", "One round", () => {
      run(false);
      round();
    }),
    pour: iconButton(bar, "pour", "Drop a block of sand", () => tower(0.25 + 0.5 * Math.random())),
    again: iconButton(bar, "again", "Start again", () => start()),
  };
  const numbers = readouts(root, { steepest: "Steepest slope", pairs: "Pairs that are too steep", rounds: "Rounds", volume: "Sand in the slice" });
  const say = caption(root);
  const chart = lineChart(root, { title: "How fast it comes to rest", x: "Rounds", y: "Steepest slope in degrees", height: 190, format: (v) => `${Math.round(v)}°` });
  let lab, heights, running, wait, rounds, history, finger;

  function run(on) {
    running = on;
    const words = on ? "Pause" : "Play";
    buttons.play.title = words;
    buttons.play.setAttribute("aria-label", words);
    buttons.play.querySelector("path").setAttribute("d", on ? "M7 4.5v11M13 4.5v11" : "M6.5 4 15 10l-8.5 6z");
  }

  function start() {
    lab?.free();
    lab = new SandLab(COLUMNS, 1, SPACING, DEPTH);
    lab.setAngle(angle.value);
    [wait, finger] = [0, null];
    tower(0.5);
    run(true);
  }

  /** A block of sand with walls that no sand can keep. */
  function tower(share) {
    const middle = Math.round(clamp(share, 0.15, 0.85) * COLUMNS);
    for (let i = middle - 4; i < middle + 4; i++) lab.pour((i + 0.5) * SPACING, 0.5 * SPACING, 0.4 * SPACING, 0.062 * SPACING * SPACING);
    heights = lab.heights();
    [rounds, history] = [0, [[0, lab.steepest()]]];
  }

  function round() {
    const moved = lab.slide();
    heights = lab.heights();
    if (moved <= 0) return;
    rounds += 1;
    history.push([rounds, lab.steepest()]);
  }

  const place = (event) => {
    const [x, y] = view.unproject(event);
    return [clamp(x, FINGER, WIDTH - FINGER), clamp(y, 0.004, 0.13)];
  };
  canvas.addEventListener("pointerdown", (e) => {
    canvas.setPointerCapture(e.pointerId);
    finger = place(e);
    [rounds, history] = [0, []];
  });
  canvas.addEventListener("pointermove", (e) => {
    if (!finger) return;
    const [x, y] = place(e);
    lab.rake(new Float64Array([finger[0], 0.5 * SPACING, x + 1e-6, 0.5 * SPACING]), FINGER, y - FINGER, 1, 0);
    heights = lab.heights();
    finger = [x, y];
  });
  for (const name of ["pointerup", "pointercancel"]) canvas.addEventListener(name, () => (finger = null));

  /** The pairs of columns that are steeper than sand can hold, as the number of the upper and the lower one. */
  function steepPairs() {
    const most = Math.tan(((angle.value + 2) * Math.PI) / 180) * SPACING;
    return Array.from({ length: COLUMNS - 1 }, (_, i) => (heights[i] > heights[i + 1] ? [i, i + 1] : [i + 1, i])).filter(([a, b]) => heights[a] - heights[b] > most);
  }

  function draw() {
    const pairs = steepPairs();
    const sand = mix("#d9b36c", colors.stage, 0.08);
    const upper = new Set(pairs.map(([a]) => a));
    view.clear();
    for (let i = 0; i < COLUMNS; i++) {
      const [x, y] = [i * SPACING, heights[i]];
      const fill = upper.has(i) ? mix(colors.s2, sand, 0.45) : sand;
      view.polygon([[x, 0, 0], [x + SPACING, 0, 0], [x + SPACING, y, 0], [x, y, 0]], { fill, stroke: mix(sand, "#000000", 0.18) });
    }
    view.line([0, 0, 0], [WIDTH, 0, 0], colors.ink, 2, { lift: 1 });
    const top = (i) => [(i + 0.5) * SPACING, heights[i], 1];
    view.path(Array.from({ length: COLUMNS }, (_, i) => top(i)), colors.ink, 1.5, { lift: 1 });
    for (const [a, b] of pairs) view.arrow(add(top(a), 0.002), top(b).map((v, k) => v - top(a)[k]), colors.s2, 2.5, 3);
    rule();
    if (finger) view.ball([...finger, 2], FINGER, colors.s1);
    view.flush();
    return pairs;
  }

  const add = ([x, y, z], up) => [x, y + up, z];

  /** The angle of rest as a triangle in the corner. */
  function rule() {
    const [x, y, long] = [0.006, 0.098, 0.034];
    const slope = Math.tan((angle.value * Math.PI) / 180);
    const run = Math.min(long, 0.022 / slope);
    view.polygon([[x, y, 5], [x + run, y, 5], [x + run, y + run * slope, 5]], { fill: mix(colors.s3, colors.stage, 0.7), stroke: colors.s3, width: 1.5, lift: 1 });
    view.text([x + run, y, 5], `Angle of rest: ${angle.value}°`, { dx: 8, dy: -4 });
  }

  function report(pairs) {
    const steepest = lab.steepest();
    numbers.set({ steepest: `${steepest.toFixed(1)}°`, pairs: pairs.length, rounds, volume: `${(1e6 * lab.volume()).toFixed(1)} cm³` });
    if (finger) say("The finger pushes sand to both sides. None of it gets lost.");
    else if (pairs.length) say(`Orange columns are steeper than ${angle.value + 2}° on one side. Half of what is too much slides over the edge, so both columns end at ${angle.value}°.`);
    else if (rounds) say(`At rest after ${rounds} rounds. The steepest place has ${steepest.toFixed(1)}°, and there is as much sand as before.`);
    else say("Nothing is too steep, so nothing moves. Drag through the sand or drop a block.");
    if (history.length > 1) {
      const last = history.at(-1)[0];
      const limit = angle.value + 2;
      chart.update({ series: [{ name: "Steepest", color: "s2", points: history }, { name: "Limit", color: "s3", points: [[0, limit], [last, limit]] }] });
    }
  }

  start();
  return {
    redraw: draw,
    frame(dt) {
      wait += dt;
      if (running && wait > 1 / PACE) {
        wait = 0;
        round();
      }
      report(draw());
    },
  };
}
