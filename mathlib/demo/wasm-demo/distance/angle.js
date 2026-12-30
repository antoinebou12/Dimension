/** The cosine distance: both arrows get the length 1, and then only the angle between them is left. */
import { colors, fade } from "../../demos/js/view.js";
import { caption, choice, controls, h, readouts } from "../../demos/js/ui.js";
import { Space, blend, plus, size, times } from "../linear/space.js";
import { fixed, measures } from "./measure.js";

const PRESETS = {
  2: {
    "Any two": [[3, 1], [1, 2]],
    "Same direction": [[3, 1.5], [1.6, 0.8]],
    "Right angle": [[2.4, 0.8], [-0.7, 2.1]],
    Opposite: [[2.4, 1.2], [-1.6, -0.8]],
  },
  3: {
    "Any two": [[2, 0.5, 1], [-0.5, 1.5, 1.5]],
    "Same direction": [[2, 1, 1.5], [1.2, 0.6, 0.9]],
    "Right angle": [[2, 0, 1], [0, 2, 0]],
    Opposite: [[2, 1, 1], [-1.4, -0.7, -0.7]],
  },
};
const inner = (a, b) => a.reduce((sum, x, i) => sum + x * b[i], 0);

export function mount(root, lib) {
  const { minkowski, similarity, angular } = measures(lib);
  let [a, b] = PRESETS[2]["Any two"];
  let facts = {};

  const bar = h("div", { class: "distance-bar" });
  root.append(bar);
  const preset = choice(bar, "Examples", Object.keys(PRESETS[2]).map((name) => [name, name]), "Any two", pick);
  const dims = choice(bar, "Dimensions", [[2, "2D"], [3, "3D"]], 2, (n) => {
    space.flat = n === 2;
    pick(preset.value ?? "Any two");
  });
  const space = new Space(root, "Two arrows from the origin, and a circle with the radius 1. Drag the tips of the arrows.", {
    handles: () => [
      { at: a, move: (p) => move(p, b) },
      { at: b, move: (p) => move(a, p) },
    ],
  });
  const long = controls(root).slider("Length of a", { min: 0.5, max: 5, step: 0.1, value: 3, format: (x) => fixed(x, 1) }, (x) => {
    a = times(a, x / size(a));
    change();
  });
  const out = readouts(root, { similarity: "Cosine similarity", angular: "Cosine distance", angle: "Angle", straight: "Straight line between the tips" });
  const say = caption(root);

  function pick(name) {
    preset.value = name;
    [a, b] = PRESETS[dims.value][name];
    long.value = size(a);
    change();
  }

  function move(p, q) {
    if (size(p) < 0.3 || size(q) < 0.3) return;
    [a, b] = [p, q];
    preset.value = undefined;
    long.value = size(a);
    change();
  }

  function change() {
    const cos = similarity(a, b);
    const angle = Math.acos(cos);
    const degrees = Math.round((angle * 180) / Math.PI);
    facts = { cos, angle, ...circle(a, b) };
    out.set({ similarity: fixed(cos), angular: fixed(angular(a, b)), angle: `${degrees}°`, straight: fixed(minkowski(a, b, 2)) });
    const start = "Make both arrows 1 long, so that their tips lie on the circle. ";
    say(start + (
      degrees === 0 ? "They end at the same place. The similarity is 1 and the distance 0, although one arrow is longer than the other."
        : degrees === 90 ? "At a right angle, one throws no shadow on the other. The similarity is 0 and the distance 1: they have nothing in common."
          : degrees === 180 ? "They point against each other. The similarity is −1, and the distance 2 is the largest there is."
            : `The shadow of one on the other, the orange line, is the similarity ${fixed(cos)}. The distance is what is missing to 1: ${fixed(1 - cos)}. Make a longer: only the straight line between the tips changes.`
    ));
    space.aim([[-1, -1], [1, 1], a, b].map((p) => a.map((_, i) => p[i] ?? 0)), { least: 1.5 });
    draw();
  }

  /** Both arrows with the length 1, and the direction at a right angle to a in which b lies. */
  function circle(from, to) {
    const [u, w] = [times(from, 1 / size(from)), times(to, 1 / size(to))];
    let v = plus(w, u, -inner(w, u));
    if (size(v) < 1e-6) v = from.length === 2 ? [-u[1], u[0]] : plus([0, 0, 1], u, -u[2]);
    return { u, w, v: times(v, 1 / size(v)) };
  }

  function arc(angle, reach, color, width, options) {
    const steps = Math.max(2, Math.ceil(Math.abs(angle) * 14));
    const at = (t) => plus(times(facts.u, reach * Math.cos(t)), facts.v, reach * Math.sin(t));
    for (let i = 0; i < steps; i++) space.line(at((angle * i) / steps), at((angle * (i + 1)) / steps), color, width, options);
    return at(angle / 2);
  }

  function draw() {
    const { cos, angle, u, w } = facts;
    const zero = a.map(() => 0);
    space.start();
    space.ground({ reach: 2 });
    if (!space.flat) space.view.ball([0, 0, 0], 1, colors.s3, { alpha: 0.16 });
    arc(2 * Math.PI, 1, fade(colors.s3, 0.9), 2);
    const middle = arc(angle, 0.32, colors.ink, 2, { lift: 2 });
    space.label(space.pixel(times(middle, 1.75)), `${Math.round((angle * 180) / Math.PI)}°`, colors.ink);
    space.line(a, b, fade(colors.ink, 0.5), 1.5, { dash: [4, 5] });
    space.line(zero, times(u, cos), colors.s2, 6, { lift: 4 });
    if (Math.abs(cos) > 0.2 && Math.abs(cos) < 0.995) space.beside(zero, times(u, cos), fixed(cos), colors.s2, w);
    space.line(w, times(u, cos), fade(colors.muted, 0.9), 1.5, { dash: [3, 4], lift: 1 });
    for (const [tip, one, name, color] of [[a, u, "a", colors.s1], [b, w, "b", colors.s4]]) {
      space.arrow(zero, tip, fade(color, 0.45), { width: 2.4, lift: 2 });
      const [x, y] = space.pixel(tip);
      const [ox, oy] = space.pixel(zero);
      const long = Math.hypot(x - ox, y - oy) || 1;
      space.label([x + (24 * (x - ox)) / long, y + (24 * (y - oy)) / long], name, color);
      space.line(zero, one, color, 3.6, { lift: 3 });
      space.dot(one, color, { radius: 6, lift: 5 });
      space.handle(tip, color);
    }
    space.finish();
  }

  pick("Any two");
  return {
    frame(dt) {
      if (space.tick(dt)) draw();
    },
    redraw: draw,
  };
}
