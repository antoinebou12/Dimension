// A plate of copper in real time. The pointer is a flame or a piece of ice. In 3D, hot is high.

import { Ground, MovingBlock } from "../ground.js";
import { caption, choice, controls, digits, h, readouts } from "../ui.js";
import { Pixels } from "../pixels.js";
import { glow } from "../fields.js";

/** The plate in millimeters, with one cell for each. */
const [W, H] = [120, 75];
const FLAME = 7;

export function mount(root, { CopperPlate }) {
  const method = choice(root, "Method", [["explicit", "Explicit steps"], ["implicit", "Implicit steps"]], "explicit", () => start());
  const view = new Ground(root, "Temperature of a copper plate. The brighter, the hotter", { className: "photo paint", fit: [W / 2, H / 2], tall: 0.75, yaw: 0.45, pitch: 0.7 });
  const { canvas } = view;
  root.append(h("p", { class: "heat-scale" }, "0 °C", h("i"), "100 °C"));
  const numbers = readouts(root, { low: "Coldest", mean: "Mean", high: "Hottest", rate: "Rate per step", limit: "Explicit steps allow", solver: "Iterations per step" });
  const say = caption(root);
  const bar = controls(root);
  const step = bar.slider("Length of a step", { min: 0.5, max: 10, step: 0.25, value: 2, format: (t) => `${t.toFixed(2)} ms` }, () => start());
  const tool = bar.select("Pointer", [["100", "Flame, 100 °C"], ["0", "Ice, 0 °C"]], "100");
  const walls = bar.toggle("Hot wall on the left, cold wall on the right", false, () => start());
  const wander = bar.toggle("A flame moves around by itself", true);
  bar.button("Start again", () => start());

  const block = new MovingBlock([-W / 2, -H / 2, W / 2, H / 2], W, H);
  view.setShape("plate", () => block);
  const pixels = new Pixels(W, H);
  const plate = new CopperPlate(W, H);
  let pointer = null;
  let clock = 0;
  let wait = 0;
  let count = 0;
  let broken = false;
  let dirty = true;

  function start() {
    plate.reset(20);
    if (walls.checked) plate.walls(100, 0);
    [clock, wait, count, broken] = [0, 0, 0, false];
    const safe = step.value <= plate.limit;
    numbers.set({ rate: digits((0.25 * step.value) / plate.limit), limit: `at most ${digits(plate.limit)} ms` });
    say(method.value === "implicit"
      ? "An implicit step asks which temperatures would lead back to the old ones. The answer needs a solver, but the step may be as long as you like."
      : safe
        ? "Each cell moves towards the mean of its four neighbors. Hold the pointer on the plate to heat it, and then make the steps longer than 2.25 ms."
        : "This step is too long. Each cell jumps past the mean of its neighbors, and next time even farther back. The film is slow now, so that you can see it.");
    dirty = true;
  }

  const move = (e) => {
    const [x, y] = view.unproject(e, [0, 0, 0]);
    pointer = [x + W / 2, H / 2 - y];
  };
  canvas.addEventListener("pointerdown", (e) => {
    // Beside the plate, the pointer turns the picture.
    if (!view.meets(e)) return;
    view.busy = true;
    canvas.setPointerCapture(e.pointerId);
    move(e);
  });
  canvas.addEventListener("pointermove", (e) => pointer && move(e));
  for (const end of ["pointerup", "pointercancel"]) canvas.addEventListener(end, () => {
    pointer = null;
    view.busy = false;
  });

  function advance(dt) {
    clock += dt;
    if (pointer) plate.paint(...pointer, FLAME, Number(tool.value));
    else if (wander.checked) plate.paint(W / 2 + 36 * Math.cos(1.3 * clock), H / 2 + 20 * Math.sin(2.1 * clock), FLAME, 100);
    const implicit = method.value === "implicit";
    // Steps that are too long destroy the picture in a moment, so they come one by one.
    const slow = !implicit && step.value > plate.limit;
    wait = Math.min(slow ? 1 : 60, wait + (slow ? 12 * dt : (1000 * dt) / step.value));
    const steps = Math.floor(wait);
    wait -= steps;
    if (!steps) return;
    const iterations = plate.advance(steps, step.value, implicit);
    count += steps;
    const [low, mean, high] = plate.range();
    const degrees = (t) => `${Math.abs(t) < 1e4 ? t.toFixed(1) : digits(t, 2)} °C`.replace("-", "−");
    numbers.set({ low: degrees(low), mean: degrees(mean), high: degrees(high), solver: implicit ? iterations.toFixed(0) : "none" });
    if (!(high < 1e5 && low > -1e5)) {
      broken = true;
      say(`After ${count} steps, a cell has more than 100,000 degrees. Make the steps shorter, or take implicit steps.`);
    }
    dirty = true;
  }

  function draw() {
    view.clear();
    if (view.solid) {
      block.set(plate.heights());
      view.drawShape(glow());
    } else pixels.rgba(plate.picture(glow())).draw(view.context, 0, 0, view.width, view.height, { smooth: !broken && step.value <= plate.limit });
    view.flush();
  }

  start();
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      if (!broken) advance(Math.min(dt, 0.05));
      if (dirty || view.dirty) draw();
      dirty = view.dirty = false;
    },
  };
}
