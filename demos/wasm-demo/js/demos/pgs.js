// Two unknowns that must not be negative: the search moves one of them at a time, and stops at walls.

import { colors, draggable, fade } from "../view.js";
import { strokePath } from "../fields.js";
import { Ground } from "../ground.js";
import { Bowl, drawBowl, note } from "../bowl.js";
import { caption, controls, digits, legend, player, readouts } from "../ui.js";

const MOVES = 24;
const [CENTER, FIT] = [[1.1, 0.75], [2.7, 1.95]];
const REACH = [CENTER[0] + FIT[0] - 0.15, CENTER[1] + FIT[1] - 0.15];

/** The part of a polygon where `side` is positive. */
function clip(points, side) {
  return points.flatMap((p, i) => {
    const q = points[(i + 1) % points.length];
    const [a, b] = [side(p), side(q)];
    const cut = a * b < 0 ? [[0, 1].map((k) => p[k] + ((q[k] - p[k]) * a) / (a - b))] : [];
    return a >= 0 ? [p, ...cut] : cut;
  });
}

export function mount(root, { BoundedLab }) {
  const view = new Ground(root, "A bowl with a wall on the left and one at the bottom. The search moves along one axis at a time.", { target: [...CENTER, 0], fit: FIT });
  legend(root, [["s1", "The search"], ["s3", "Lowest allowed point"], ["s2", "Lowest point without walls, and what is left of it after moving it back"]]);
  const say = caption(root);
  const steps = player(root, { label: "Move", interval: 0.6, onChange: () => explain() });
  const row = controls(root);
  const stretch = row.slider("How stretched the bowl is", { min: 1, max: 20, value: 7 }, () => change());
  const tilt = row.slider("Turned by", { min: -80, max: 80, step: 5, value: 40, format: (v) => `${v}°` }, () => change());
  const beyond = row.slider("Overshoot", { min: 1, max: 1.95, step: 0.05, value: 1 }, () => change());
  const together = row.toggle("Move both at the same time", false, () => change());
  const out = readouts(root, { found: "The search", best: "Lowest allowed point", moves: "Moves until it is 0.001 away" });

  let start = [0.6, 1.25];
  let bottom = [2.1, -0.6];
  let bowl = null;
  let places = [];
  let best = [0, 0];

  function change() {
    bowl = new Bowl(stretch.value, tilt.value, bottom);
    const lab = new BoundedLab(Float64Array.from(bowl.table), Float64Array.from(bowl.goal), new Float64Array(2), new Float64Array(2).fill(Infinity));
    best = Array.from(lab.solution());
    lab.setPlace(Float64Array.from(start));
    places = [[...start]];
    let reached = null;
    const near = ([x, y]) => Math.hypot(x - best[0], y - best[1]) < 1e-3;
    for (let i = 0; i < 2000 && (i < MOVES || reached === null); i++) {
      if (!together.checked) lab.relax(i % 2, beyond.value);
      else if (i % 2) lab.moveAll();
      const now = Array.from(lab.place());
      if (i < MOVES) places.push(now);
      if (reached === null && near(now)) reached = i + 1;
    }
    lab.free();
    beyond.input.disabled = together.checked;
    out.set({ best: `(${best.map((v) => digits(v)).join(", ")})`, moves: reached ?? "never" });
    steps.setMax(MOVES, Math.min(steps.step, MOVES));
    explain();
  }

  function explain() {
    view.dirty = true;
    if (!places.length) return;
    const step = steps.step;
    const now = places[step];
    out.set({ found: `(${now.map((v) => digits(v)).join(", ")})` });
    if (together.checked) {
      say("Both unknowns move at the same time, and none of them knows what the other one does. They get there later. With three unknowns or more, they may never arrive.");
      return;
    }
    if (step === 0) {
      say("The shaded side is not allowed. Drag the start, or drag the orange bottom of the bowl.");
      return;
    }
    const axis = (step - 1) % 2;
    const before = places[step - 1];
    const name = ["x", "y"][axis];
    if (Math.abs(now[axis] - before[axis]) < 5e-4) say(`${name} has nothing to gain here. The search has almost arrived.`);
    else if (now[axis] === 0) say(`${name} wants to go below 0, so it stops at the wall.`);
    else say(`Only ${name} moves, to the lowest point on its line. The line touches a height line there.`);
  }

  function draw() {
    view.clear();
    const [left, right, low, high] = [CENTER[0] - 9, CENTER[0] + 9, CENTER[1] - 6, CENTER[1] + 6];
    const shade = fade(colors.muted, 0.22);
    drawBowl(view, (p) => bowl.height(p), bottom, 1.3 * Math.max(bowl.height(start), bowl.height(best), 0.3));
    if (view.solid) {
      const rim = view.shape.ends.slice(1);
      const outside = [clip(rim, (p) => -p[0]), clip(clip(rim, (p) => p[0]), (p) => -p[1])];
      outside.filter((part) => part.length > 2).forEach((part) => view.polygon(part.map(([x, y]) => [x, y, 0]), { fill: fade(colors.muted, 0.5), lift: -20 }));
      view.fence([[0, 0], [0, high]], colors.ink, { lift: 3.5 });
      view.fence([[0, 0], [right, 0]], colors.ink, { lift: 3.5 });
    } else {
      view.polygon([[left, low, 0], [0, low, 0], [0, high, 0], [left, high, 0]], { fill: shade, lift: -20 });
      view.polygon([[0, low, 0], [right, low, 0], [right, 0, 0], [0, 0, 0]], { fill: shade, lift: -20 });
    }
    strokePath(view, [[0, 0], [0, high]], colors.ink, 2.5, { lift: -5, cut: true });
    strokePath(view, [[0, 0], [right, 0]], colors.ink, 2.5, { lift: -5, cut: true });

    const pushed = bottom.map((v) => Math.max(0, v));
    if (pushed.some((v, k) => v !== bottom[k])) {
      view.line([...bottom, 0], [...pushed, 0], colors.s2, 2, { dash: [5, 5], lift: 1 });
      view.dot([...pushed, 0], 5, colors.s2, { lift: 2 });
      const same = Math.hypot(pushed[0] - best[0], pushed[1] - best[1]) < 0.02;
      note(view, [...pushed, 0], same ? "Moved back: here it is right" : "Moved back: not the best", { dx: -9, dy: -10, color: colors.s2, lift: 9 });
    }
    view.dot([...bottom, 0], 7, colors.s2, { lift: 3 });
    note(view, [...bottom, 0], "Bottom of the bowl", { dx: 11, dy: 16, color: colors.s2, lift: 9 });

    const shown = places.slice(0, steps.step + 1).map((p) => [...p, 0]);
    strokePath(view, shown, colors.s1, 3, { lift: 4 });
    shown.slice(1).forEach((p) => view.dot(p, 3.5, colors.s1, { lift: 5 }));
    view.dot([...best, 0], 7, colors.s3, { lift: 6 });
    view.dot([...start, 0], 7, colors.ink, { lift: 7 });
    view.dot(shown.at(-1), 5, colors.s1, { lift: 8 });
    view.flush();
  }

  const clamp = (v, low, high) => Math.max(low, Math.min(high, v));
  draggable(view, () => [
    { at: [...start, 0], move: ([x, y]) => ((start = [clamp(x, 0, REACH[0]), clamp(y, 0, REACH[1])]), change()) },
    { at: [...bottom, 0], move: ([x, y]) => ((bottom = [clamp(x, 0.3 - FIT[0] + CENTER[0], REACH[0]), clamp(y, 0.3 - FIT[1] + CENTER[1], REACH[1])]), change()) },
  ]);

  change();
  return {
    redraw: () => (view.dirty = true),
    frame(dt) {
      steps.tick(dt);
      if (view.dirty) draw();
      view.dirty = false;
    },
  };
}
