// One step of Adam after the other, with its numbers for both directions as bars.

import { colors, draggable } from "../view.js";
import { Ground } from "../ground.js";
import { Relief } from "../relief.js";
import { USUAL, drawGoal, drawWay, percent, plain, walk } from "../adam-walk.js";
import { algorithm, caption, controls, h, legend, player } from "../ui.js";

const STEPS = 40;
const LAND = { target: [-0.95, 0, 0], fit: [2.35, 1.65] };
/** Length of the arrow that only shows a direction. */
const DOWNHILL = 0.75;
const AXES = [["Along", "s1"], ["Across", "s2"]];

/** Two bars from a zero line in the middle, for along and across. */
function bars(id, name) {
  const rows = AXES.map(([axis, color]) => {
    const bar = h("i", { style: `background: var(--${color})` });
    const value = h("output", { "data-value": `${id}-${axis.toLowerCase()}` });
    return { bar, value, cells: [h("em", {}, axis), h("div", { class: "bar-track" }, h("u", { style: "left: 50%" }), bar), value] };
  });
  return {
    root: h("div", { class: "two-bars" }, h("strong", {}, name), ...rows.flatMap(({ cells }) => cells)),
    show(values, most) {
      rows.forEach(({ bar, value }, i) => {
        const part = 50 * Math.min(1, Math.abs(values[i]) / most);
        bar.className = values[i] < 0 ? "left" : "right";
        bar.style.left = `${values[i] < 0 ? 50 - part : 50}%`;
        bar.style.width = `${part}%`;
        value.textContent = plain(values[i]);
      });
    },
  };
}

export function mount(root, wasm) {
  const [left, side] = [h("div"), h("div")];
  root.append(h("div", { class: "main-side" }, left, side));
  const view = new Ground(left, "A long valley with a dot, the direction downhill, and the step that Adam takes. The start can be dragged", { className: "tall", yaw: 0.3, pitch: 1 });
  const relief = new Relief(view, wasm.landscapePicture);
  legend(left, [["muted", "Straight downhill"], ["s3", "Step of Adam"], ["s1", "Its part along the valley"], ["s2", "Its part across"]]);
  const say = caption(left);
  const steps = player(left, { label: "Step", interval: 0.55, onChange: () => explain() });
  const row = controls(left);
  const narrow = row.slider("The sides are steeper", { min: 1, max: 100, value: 10, format: (v) => `${v} times` }, () => change());
  const rate = row.slider("Step size α", { min: 0.05, max: 0.6, step: 0.05, value: 0.3, format: (v) => v.toFixed(2) }, () => change());

  const slope = bars("slope", "Slope here");
  const mean = bars("mean", "Average slope m");
  const size = bars("size", "Average size √v");
  const step = bars("step", "Step");
  algorithm(side, [
    [0, "g = slope here", slope.root],
    [0, "m = 0.9 · m + 0.1 · g", mean.root],
    [0, "v = 0.999 · v + 0.001 · g²", size.root],
    [0, "x = x − α · m / √v", step.root],
  ]);
  side.append(h("p", { class: "units" }, "The bars of m and √v are already corrected for the start, see the third picture."));

  let start = [-2.6, 1.25];
  let stops = [];
  let most = 1;

  function change() {
    stops = walk(wasm, { ...USUAL, narrow: narrow.value, start, rate: rate.value, steps: STEPS });
    most = Math.max(...stops.flatMap(({ slope: g, mean: m, size: s }) => [...g, ...m, ...s].map(Math.abs)));
    relief.show("valley", narrow.value, LAND);
    steps.setMax(STEPS, 0);
  }

  function explain() {
    view.dirty = true;
    if (!stops.length) return;
    const now = stops[steps.step];
    slope.show(now.slope, most);
    mean.show(now.mean, most);
    size.show(now.size, most);
    step.show(now.step, 1.25 * rate.value);
    say(sentence(now));
  }

  function sentence({ slope: g, mean: m, size: s, step: d }) {
    const [along, across] = m.map((v, i) => Math.abs(v) / Math.max(s[i], 1e-12));
    if (steps.step === 0) {
      const steeper = Math.abs(g[1]) / Math.max(1e-9, Math.abs(g[0]));
      const compare = steeper > 1.05 && steeper < 1e4 ? `The slope across the valley is ${plain(steeper)} times as large as the one along it. But so is its average size.` : "Each slope is divided by its own average size.";
      return `${compare} After dividing, both directions go by the same length: ${plain(rate.value)}.`;
    }
    if (steps.step === STEPS) return Math.hypot(...now(STEPS).place) < 0.1 ? "The dot is close to the lowest point now. Drag the start, or make the sides steeper: the way stays the same." : "Still on the way. Drag the start, or try a larger step size.";
    if (g[1] * m[1] < 0 && across > 0.12) return "The dot has crossed the floor of the valley, so the slope across points the other way now. The average m still holds the older slopes, and the dot rolls on for a while.";
    if (g[0] * m[0] < 0 && along > 0.12) return "Along the valley, the dot has passed the lowest point. The average m still holds the older slopes, so it only turns back after a while.";
    const least = d.every((v) => Math.abs(v) < 0.1 * rate.value) ? " The slopes in m cancel out more and more, so the steps get short." : "";
    return `Along the valley, m is ${percent(Math.round(100 * along) / 100)} of the size √v, and across it is ${percent(Math.round(100 * across) / 100)}. These are the parts of the step size that the dot goes.${least}`;
  }

  const now = (i) => stops[i];

  function draw() {
    view.clear();
    relief.draw();
    drawGoal(view);
    const { place, slope: g, step: [dx, dy] } = now(steps.step);
    drawWay(view, stops, steps.step, colors.ink, { lift: 2 });
    if (steps.step > 0) view.dot([...start, 0], 5, colors.ink, { lift: 6 });
    if (steps.step < STEPS) {
      const long = Math.max(1e-9, Math.hypot(...g));
      view.arrow([...place, 0], [...g.map((v) => (-DOWNHILL * v) / long), 0], colors.muted, 2.5, 10);
      view.line([...place, 0], [place[0] + dx, place[1], 0], colors.s1, 3, { lift: 11 });
      view.line([place[0] + dx, place[1], 0], [place[0] + dx, place[1] + dy, 0], colors.s2, 3, { lift: 11 });
      view.arrow([...place, 0], [dx, dy, 0], colors.s3, 4, 12);
      view.dot([...place, 0], 7, colors.ink, { lift: 13 });
    }
    view.flush();
  }

  draggable(view, () => [{
    at: [...start, 0],
    move: (to) => {
      start = relief.inside(to);
      change();
    },
  }]);
  change();
  return {
    redraw: draw,
    frame(dt) {
      steps.tick(dt);
      if (view.dirty) draw();
      view.dirty = false;
    },
  };
}
