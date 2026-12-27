// A flat curtain of threads, moved by Verlet integration. The pointer pulls it or cuts it.

import { View, colors, draggable, mix } from "../view.js";
import { Stopwatch, caption, controls, digits, readouts, stage } from "../ui.js";

const [COLUMNS, ROWS, SPACING] = [37, 23, 0.04];
const FRAME = 1 / 60;
const STEPS = 4;
/** The hand moves at most this far in a picture, also when the pointer jumps. */
const HAND = 0.06;
/** Threads of about the same length are drawn together, because each change of the color takes time. */
const SHADES = 8;

export function mount(root, { CurtainLab }) {
  const canvas = stage(root, "A flat curtain of threads that hangs from a rod. Pull it or cut it with the pointer.");
  const say = caption(root);
  const bar = controls(root);
  const tool = bar.select("The pointer", [["pull", "pulls the curtain"], ["cut", "cuts the curtain"]], "pull", () => talk());
  const rounds = bar.slider("Rounds in a step", { min: 1, max: 20, value: 6 }, () => talk());
  const limit = bar.slider("A thread breaks at", { min: 1.2, max: 4, step: 0.1, value: 2, format: (v) => `${digits(v, 2)} times its length` }, () => talk());
  bar.button("New curtain", () => restart());
  const numbers = readouts(root, { threads: "Threads", gone: "Cut or broken", time: "Computing time for a picture" });
  const view = new View(canvas, { flat: true, target: [0, -0.52, 0], fit: [1.05, 0.62] });
  const watch = new Stopwatch();
  let lab = null;
  let positions = null;
  let all = 0;
  let held = null;
  let blade = null;

  function talk() {
    say(tool.value === "cut"
      ? "Draw a line across the threads. Time stands still until you let go."
      : rounds.value < 4 && limit.value < 1.6
      ? "With so few rounds, the weight of the curtain alone can stretch the upper threads until they break."
      : "Pull slowly, and the curtain follows. Pull far, and the threads near your hand break first, because each one hands on only a part of the pull.");
  }

  function restart() {
    lab?.free();
    lab = new CurtainLab(COLUMNS, ROWS, SPACING);
    positions = lab.positions();
    all = lab.threads().length / 2;
    held = blade = null;
    watch.value = 0;
    talk();
    view.dirty = true;
  }

  draggable(view, () => (tool.value === "cut" ? [] : Array.from({ length: positions.length / 3 }, (_, i) => ({
    at: [positions[3 * i], positions[3 * i + 1], 0],
    reach: 30,
    move: ([x, y]) => (held = { i, goal: [x, y], hand: held?.hand ?? [positions[3 * i], positions[3 * i + 1]] }),
  }))));
  canvas.addEventListener("pointerdown", (e) => {
    if (tool.value !== "cut") return;
    canvas.setPointerCapture(e.pointerId);
    blade = view.unproject(e);
  });
  canvas.addEventListener("pointermove", (e) => {
    if (!blade) return;
    const place = view.unproject(e);
    lab.cut(blade[0], blade[1], place[0], place[1]);
    blade = place;
  });
  const letGo = () => {
    lab.release();
    held = blade = null;
  };
  canvas.addEventListener("pointerup", letGo);
  canvas.addEventListener("pointercancel", letGo);

  function step() {
    if (held) {
      const way = held.goal.map((g, k) => g - held.hand[k]);
      const part = Math.min(1, HAND / Math.max(Math.hypot(...way), 1e-9));
      held.hand = held.hand.map((x, k) => x + part * way[k]);
      lab.grab(held.i, ...held.hand);
    }
    lab.step(FRAME / STEPS, STEPS, rounds.value, limit.value);
  }

  function draw() {
    const { context: c } = view;
    const threads = lab.threads();
    const longest = SPACING * limit.value;
    const groups = Array.from({ length: SHADES }, () => []);
    for (let i = 0; i < threads.length; i += 2) {
      const [a, b] = [3 * threads[i], 3 * threads[i + 1]];
      const length = Math.hypot(positions[b] - positions[a], positions[b + 1] - positions[a + 1]);
      const part = (length - SPACING) / (longest - SPACING);
      groups[Math.max(0, Math.min(SHADES - 1, Math.floor(SHADES * part)))].push(a, b);
    }
    view.clear();
    const at = (k) => view.project([positions[k], positions[k + 1], 0]);
    c.lineWidth = 1.3;
    groups.forEach((ends, shade) => {
      c.strokeStyle = mix(colors.s1, colors.s2, shade / (SHADES - 1));
      c.beginPath();
      for (let i = 0; i < ends.length; i += 2) {
        c.moveTo(...at(ends[i]));
        c.lineTo(...at(ends[i + 1]));
      }
      c.stroke();
    });
    const half = 0.5 * SPACING * (COLUMNS - 1);
    view.line([-half - 0.04, 0, 0], [half + 0.04, 0, 0], colors["ink-2"], 3);
    c.fillStyle = colors.ink;
    for (let i = 0; i < COLUMNS; i += 4) {
      c.beginPath();
      const [x, y] = at(3 * i);
      c.arc(x, y, 3.5, 0, 7);
      c.fill();
    }
    view.flush();
    numbers.set({ threads: threads.length / 2, gone: all - threads.length / 2, time: `${digits(watch.value, 2)} ms` });
  }

  restart();
  return {
    redraw: () => draw(),
    frame() {
      // A thread that swings could slip past the scissors, so nothing moves during a cut.
      if (!blade) watch.run(step);
      positions = lab.positions();
      draw();
      view.dirty = false;
    },
  };
}
