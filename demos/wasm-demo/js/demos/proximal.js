// Both halves of a proximal step in the plane: down the slope, then to the best place nearby.

import { colors, draggable, fade } from "../view.js";
import { groups, strokePath } from "../fields.js";
import { Ground } from "../ground.js";
import { Bowl, drawBowl, note } from "../bowl.js";
import { caption, choice, controls, digits, legend, player, readouts } from "../ui.js";

const STEPS = 15;
const FIT = [4, 2.8];
const KINDS = {
  size: { name: "A price for size", label: "Price", amount: 1.2, max: 4 },
  box: { name: "A box", label: "Half width of the box", amount: 1.1, max: 2.4 },
  ball: { name: "A circle", label: "Radius of the circle", amount: 1.4, max: 2.4 },
};

export function mount(root, { proximalWalk }) {
  const kind = choice(root, "The second function", Object.entries(KINDS).map(([id, { name }]) => [id, name]), "size", (id) => load(id));
  const view = new Ground(root, "The sum of a bowl and a second function, with the steps of proximal gradient", { fit: FIT, yaw: 0.35 });
  legend(root, [["s2", "Down the slope of the bowl"], ["s3", "To the best place nearby for the second function"]]);
  const say = caption(root);
  const steps = player(root, { label: "Half step", interval: 0.7, onChange: () => explain() });
  const row = controls(root);
  const amount = row.slider("Amount", { min: 0, max: 4, step: 0.05, value: 1.2, format: (v) => digits(v) }, () => change());
  const length = row.slider("Length of a step, compared to the safe one", { min: 0.1, max: 2.2, step: 0.05, value: 0.6, format: (v) => `${Math.round(100 * v)}%` }, () => change());
  const stretch = row.slider("How stretched the bowl is", { min: 1, max: 10, value: 3 }, () => change());
  const out = readouts(root, { found: "The search", best: "Lowest point of the sum", bowl: "Lowest point of the bowl alone" });
  const name = amount.input.closest(".control").querySelector("label").firstChild;

  let start = [-3.2, 2.2];
  let bottom = [2.1, 0.5];
  let bowl = null;
  let places = [];
  let best = [0, 0];

  function load(id) {
    const { label, amount: value, max } = KINDS[id];
    name.textContent = label;
    amount.input.max = max;
    amount.value = value;
    change();
  }

  const extra = ([x, y]) => (kind.value === "size" ? amount.value * (Math.abs(x) + Math.abs(y)) : 0);
  const sum = (p) => bowl.height(p) + extra(p);

  function change() {
    bowl = new Bowl(stretch.value, 30, bottom);
    const safe = 1 / Math.max(1, stretch.value);
    const walk = (part, count) => groups(proximalWalk(bowl.table, bowl.goal, start, kind.value, amount.value, part * safe, count), 2);
    places = walk(length.value, STEPS);
    best = walk(1, 3000).at(-1);
    const text = (p) => `(${p.map((v) => digits(v)).join(", ")})`;
    out.set({ best: text(best), bowl: text(bottom) });
    steps.setMax(2 * STEPS, Math.min(steps.step, 2 * STEPS));
    explain();
  }

  function explain() {
    view.dirty = true;
    if (!places.length) return;
    const step = steps.step;
    const now = places[step];
    out.set({ found: `(${now.map((v) => digits(v)).join(", ")})` });
    const after = kind.value;
    if (length.value > 1.95 && step > 6) say("These steps are more than two times too long. Each one jumps over the bottom and ends higher on the other side.");
    else if (step === 0) say(after === "size" ? "The ground is folded where x or y is 0. Drag the start, or drag the orange bottom of the bowl." : "Only the inside is allowed. Drag the start, or drag the orange bottom of the bowl.");
    else if (step % 2) say("First half: down the slope of the bowl, as if the second function did not exist.");
    else if (after !== "size") say(Math.hypot(now[0] - places[step - 1][0], now[1] - places[step - 1][1]) < 1e-9 ? "Second half: this place is allowed, so nothing changes." : "Second half: back to the closest allowed point.");
    else if (now.some((v) => v === 0)) say(`Second half: both numbers move towards 0 by the price times the length. ${now[0] === 0 ? "x" : "y"} arrived there and is exactly 0.`);
    else say("Second half: both numbers move towards 0 by the price times the length.");
  }

  function draw() {
    view.clear();
    const lowest = kind.value === "size" ? best : bottom;
    drawBowl(view, sum, lowest, 1.25 * Math.max(sum(start) - sum(lowest), 0.3));
    // In 3D, these are the folds of the ground.
    const [color, width] = view.solid && kind.value === "size" ? [colors.ink, 1.6] : [colors.line, 1];
    strokePath(view, [[-9, 0], [9, 0]], color, width, { lift: -15, cut: true });
    strokePath(view, [[0, -9], [0, 9]], color, width, { lift: -15, cut: true });
    if (kind.value !== "size") {
      const r = amount.value;
      const wall = kind.value === "box" ? [[-r, -r, 0], [r, -r, 0], [r, r, 0], [-r, r, 0]] : Array.from({ length: 80 }, (_, i) => [r * Math.cos((Math.PI * i) / 40), r * Math.sin((Math.PI * i) / 40), 0]);
      view.polygon(wall, { fill: fade(colors.s3, view.solid ? 0.3 : 0.14), stroke: colors.ink, width: 2, lift: -12 });
      view.fence([...wall, wall[0]], colors.ink, { height: 0.45, alpha: 0.12, lift: 1 });
    }
    const shown = places.slice(0, steps.step + 1);
    for (let i = 1; i < shown.length; i++) {
      const first = i % 2 === 1;
      strokePath(view, [shown[i - 1], shown[i]], colors[first ? "s2" : "s3"], 3, { lift: 2 });
      view.dot([...shown[i], 0], first ? 3 : 4.5, colors[first ? "s2" : "s3"], { lift: 3 });
    }
    view.dot([...bottom, 0], 6, colors.s2, { lift: 4 });
    note(view, [...bottom, 0], "Bottom of the bowl", { dx: 10, dy: -10, color: colors.s2, lift: 9 });
    view.dot([...best, 0], 6, colors.ink, { lift: 6 });
    view.text([...best, 0], "Best", { dx: -10, dy: -9, align: "right", lift: 9 });
    view.dot([...start, 0], 7, colors.ink, { lift: 7 });
    view.flush();
  }

  const clamp = (v, most) => Math.max(-most, Math.min(most, v));
  const inside = ([x, y]) => [clamp(x, FIT[0] - 0.2), clamp(y, FIT[1] - 0.2)];
  draggable(view, () => [
    { at: [...start, 0], move: (p) => ((start = inside(p)), change()) },
    { at: [...bottom, 0], move: (p) => ((bottom = inside(p)), change()) },
  ]);

  load("size");
  return {
    redraw: () => (view.dirty = true),
    frame(dt) {
      steps.tick(dt);
      if (view.dirty) draw();
      view.dirty = false;
    },
  };
}
