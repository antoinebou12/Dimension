// A bridge with a weight on its deck. Every bar shows how strongly it is pulled or pushed.

import { View, colors, draggable, fade } from "../view.js";
import { caption, choice, controls, legend, readouts, stage } from "../ui.js";

const PANELS = 6;
const PANEL = 4;
const DECK = PANELS + 1;
const NAMES = {
  warren: "Warren: a zigzag without vertical bars. The diagonals are pulled and pushed in turns.",
  pratt: "Pratt: with the weight near the middle, the inner diagonals are pulled. That is good for steel, because a long and thin bar bends away when you push it.",
  howe: "Howe: with the weight near the middle, the inner diagonals are pushed. That was good for thick wood, which is easier to push than to pull at its joints.",
};

/** Kilonewtons without a minus sign, because the color says the direction. */
const force = (f) => `${Math.abs(f).toFixed(0)}`;

export function mount(root, { TrussModel }) {
  const kind = choice(root, "Bridge", [["warren", "Warren"], ["pratt", "Pratt"], ["howe", "Howe"]], "pratt", () => build());
  const canvas = stage(root, "A bridge with a weight. The color and the width of each bar show the force in it");
  legend(root, [["s1", "Pulled (tension), in kN"], ["s2", "Pushed (compression), in kN"], ["s3", "Force of the ground"]]);
  const numbers = readouts(root, {
    left: "Left support", right: "Right support", pull: "Strongest pull", push: "Strongest push", count: "Unknown forces / equations",
  });
  const say = caption(root);
  const bar = controls(root);
  const place = bar.slider("Place of the weight", { min: 0, max: PANELS * PANEL, step: 0.5, value: 10, format: (x) => `${x} m` }, () => solve());
  const weight = bar.slider("Weight", { min: 10, max: 500, step: 10, value: 100, format: (x) => `${x} kN` }, () => solve());
  const height = bar.slider("Height", { min: 1, max: 6, step: 0.5, value: 4, format: (x) => `${x} m` }, () => build());
  const without = bar.toggle("Take out a diagonal", false, () => build());
  const extra = bar.toggle("Add a bar", false, () => build());
  bar.button("Joints back", () => build());

  const view = new View(canvas, { flat: true, target: [12, 1.4, 0], fit: [14, 5.3] });
  let model;
  let state = {};
  let time = 0;
  let dirty = true;

  function build() {
    model = TrussModel.bridge(kind.value, PANELS, PANEL, height.value);
    // The diagonals are the last bars, from left to right.
    const zigzag = kind.value === "warren";
    const count = model.bars().length / 2;
    if (extra.checked) {
      // The other diagonal of a panel that already has one.
      if (zigzag) model.addBar(3, DECK + 4);
      else if (model.bars()[2 * count - 2] < DECK) model.addBar(PANELS + 4, 5);
      else model.addBar(4, PANELS + 5);
    }
    if (without.checked) model.removeBar(zigzag ? count - 9 : count - 3);
    solve();
  }

  function solve() {
    model.setWeight(DECK, place.value, weight.value);
    const result = model.solve();
    const joints = pairs(model.joints());
    const bars = pairs(model.bars());
    const forces = [...model.barForces()];
    const [, left, , right] = model.reactions();
    state = { result, joints, bars, forces, left, right, steps: result === "stands" ? [] : pairs(model.collapse()) };
    const stands = result === "stands";
    const kn = (f) => (stands ? `${Math.max(0, f).toFixed(1)} kN` : "–");
    numbers.set({
      left: kn(left),
      right: kn(right),
      pull: kn(Math.max(...forces)),
      push: kn(-Math.min(...forces)),
      count: `${bars.length + 3} / ${2 * joints.length}`,
    });
    say({
      stands: NAMES[kind.value],
      loose: "One bar is missing, so there are fewer unknown forces than equations. Nothing can hold this load, and the bridge folds.",
      unstable: "The number of bars is right, but one is at the wrong place. One panel has two diagonals and another has none, so the bridge folds there.",
      overdetermined: "Now there is one unknown force too many. Both diagonals of a panel share the load, and equilibrium alone cannot say how. That depends on how stiff each bar is.",
    }[result]);
    dirty = true;
  }

  /** The place on the deck at a distance from the left end, also while the bridge swings. */
  function onDeck(x, joints = state.joints) {
    const i = state.joints.slice(1, DECK - 1).filter((j) => j[0] <= x).length;
    const [from, to] = [state.joints[i][0], state.joints[i + 1][0]];
    const t = Math.min(1, Math.max(0, (x - from) / (to - from)));
    return [0, 1].map((k) => joints[i][k] + t * (joints[i + 1][k] - joints[i][k]));
  }

  draggable(view, () => {
    const at = onDeck(place.value);
    const load = {
      at: [at[0], at[1] + 0.9, 0],
      reach: 34,
      move: ([x]) => {
        place.value = Math.round(2 * x) / 2;
        solve();
      },
    };
    const joint = ([x, y], i) => ({
      at: [x, y, 0],
      reach: 22,
      move: ([a, b]) => {
        // Neighbors on the deck and on the top must not change their order.
        const [low, high] = i < DECK ? [-1.5, 2] : [0.8, 6.5];
        const center = i < DECK ? i * PANEL : (kind.value === "warren" ? i - DECK + 0.5 : i - DECK + 1) * PANEL;
        model.moveJoint(i, Math.min(center + 1.5, Math.max(center - 1.5, a)), Math.min(high, Math.max(low, b)));
        solve();
      },
    });
    return [load, ...state.joints.map(joint)];
  });

  function draw() {
    const { result, joints, bars, forces, steps } = state;
    const stands = result === "stands";
    const narrow = view.width < 560;
    // A loose bridge swings along its first movement.
    const swing = steps.length ? 0.55 * (1 - Math.cos(2.2 * time)) : 0;
    const at = joints.map(([x, y], i) => [x + swing * (steps[i]?.[0] ?? 0), y + swing * (steps[i]?.[1] ?? 0), 0]);
    const strongest = Math.max(1, ...forces.map(Math.abs));
    view.clear();
    if (steps.length) bars.forEach(([a, b]) => view.line([...joints[a], 0], [...joints[b], 0], fade(colors.shape, 0.5), 2, { lift: -4 }));
    const labels = [];
    bars.forEach(([a, b], i) => {
      const f = forces[i] ?? 0;
      const quiet = !stands || Math.abs(f) < 1e-6 * weight.value;
      const color = quiet ? colors.shape : f > 0 ? colors.s1 : colors.s2;
      view.line(at[a], at[b], color, quiet ? 3 : 3 + (9 * Math.abs(f)) / strongest, { lift: -2 });
      if (stands && !quiet) labels.push({ a: at[a], b: at[b], f, color });
    });
    at.forEach((p) => view.dot(p, narrow ? 4 : 5, stands ? colors.ink : colors.bad, { lift: 1 }));
    // On a phone, only the forces that matter most have a number.
    const shown = labels.sort((p, q) => Math.abs(q.f) - Math.abs(p.f)).slice(0, narrow ? 7 : labels.length);
    for (const { a, b, f } of shown) {
      const m = [0, 1].map((k) => a[k] + 0.5 * (b[k] - a[k]));
      view.text([m[0], m[1], 0], force(f), { dx: 0, dy: 4, align: "center" });
    }

    const feet = [[at[0], state.left], [at[DECK - 1], state.right]];
    feet.forEach(([p, reaction], i) => {
      const [x, y] = p;
      const r = 0.55;
      if (i === 0) view.polygon([[x, y, 0], [x - r, y - 1.6 * r, 0], [x + r, y - 1.6 * r, 0]], { fill: colors.shape, lift: -3 });
      else for (const d of [-0.5, 0.5]) view.polygon(circle(x + d * r, y - r, 0.45 * r), { fill: colors.shape, lift: -3 });
      if (!stands) return;
      const size = 0.6 + (1.6 * reaction) / weight.value;
      view.arrow([x, y - 1.3 - size, 0], [0, size, 0], colors.s3, 4, 5);
      view.text([x, y - 1.3 - size, 0], `${reaction.toFixed(0)} kN`, { dx: 0, dy: 17, color: colors.s3, align: "center" });
    });

    const w = onDeck(place.value, at);
    const half = 0.55 + 0.35 * Math.cbrt(weight.value / 500);
    view.polygon([[w[0] - half, w[1] + 0.25, 0], [w[0] + half, w[1] + 0.25, 0], [w[0] + half, w[1] + 0.25 + 1.3 * half, 0], [w[0] - half, w[1] + 0.25 + 1.3 * half, 0]],
      { fill: colors.ink, stroke: colors.stage, width: 2, lift: 6 });
    view.arrow([w[0], w[1] - 0.15, 0], [0, -1.5, 0], colors.ink, 4, 6);
    view.text([w[0], w[1] - 1.65, 0], `${weight.value} kN`, { dx: 0, dy: 16, align: "center" });
    view.flush();
  }

  build();
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      time += dt;
      if (state.steps.length) dirty = true;
      if (dirty || view.dirty) draw();
      dirty = view.dirty = false;
    },
  };
}

const pairs = (flat) => Array.from({ length: flat.length / 2 }, (_, i) => [flat[2 * i], flat[2 * i + 1]]);

const circle = (x, y, r) => Array.from({ length: 20 }, (_, i) => [x + r * Math.cos(i * 0.314159), y + r * Math.sin(i * 0.314159), 0]);
