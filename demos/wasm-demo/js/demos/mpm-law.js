// One piece of material that is pressed and pulled, and the stress with which it answers.

import { View, colors, fade } from "../view.js";
import { INKS } from "../materials.js";
import { Plot } from "../plot.js";
import { box, letters, stroke } from "../flat.js";
import { caption, choice, controls, digits, readouts, stage } from "../ui.js";

const KINDS = {
  jelly: ["Jelly", "Jelly goes up and down on the same curve. It always remembers its first size, so nothing is lost."],
  snow: ["Snow", "Snow only springs back from tiny changes. The rest stays: the dashed size follows. Pressed snow gets harder, so the next round needs more force."],
  sand: ["Sand", "Sand answers when it is pressed, and not at all when it is pulled. After pulling, there is room between the grains, and this room has to close before it answers again."],
  paste: ["Toothpaste", "Paste is solid up to a limit. Above it, it flows, and forgets how it looked. With the same volume, the stress never gets much larger than twice its limit."],
  water: ["Water", "Water has no size that it wants to go back to. It only answers when its volume gets smaller. With the same volume, there is nearly no force."],
};

export function mount(root, { StretchTest }) {
  let [dirty, test, phase, trail, now] = [true, null, 0, [], null];
  const kind = choice(root, "Material", Object.entries(KINDS).map(([id, [name]]) => [id, name]), "snow", () => restart());
  const canvas = stage(root, "Left: a square of material that is pressed and pulled. Right: the stress for each width.");
  const view = new View(canvas, { flat: true });
  const say = caption(root);
  const numbers = readouts(root, { width: "Width now", rest: "Width that it goes back to", stress: "Stress to the side" });
  const bar = controls(root);
  const width = bar.slider("Width", { min: 0.8, max: 1.2, step: 0.005, value: 1, format: (v) => `${Math.round(1000 * v) / 10} %` }, (v) => {
    alone.checked = false;
    pull(v);
  });
  const alone = bar.toggle("Press and pull by itself", !matchMedia("(prefers-reduced-motion: reduce)").matches);
  const same = bar.toggle("Same volume: it gets taller", false, () => restart());
  bar.button("Start again", () => restart());

  function pull(to) {
    // In small parts, so that the curve has no corners.
    const from = now?.width ?? 1;
    const parts = Math.max(1, Math.ceil(Math.abs(to - from) / 0.004));
    for (let i = 1; i <= parts; i++) {
      const w = from + ((to - from) * i) / parts;
      const h = same.checked ? 1 / w : 1;
      const [x] = test.pullTo(w, h);
      now = { width: w, height: h, stress: x, kept: test.remembered() };
      trail.push([w, x]);
    }
    if (trail.length > 1500) trail.splice(0, trail.length - 1500);
    dirty = true;
  }

  function restart() {
    test?.free();
    test = new StretchTest(kind.value);
    [phase, trail, now] = [0, [], null];
    say(KINDS[kind.value][1]);
    pull(1);
    width.value = 1;
  }

  function draw() {
    view.clear();
    const { context: c } = view;
    const wide = view.width > 560;
    const side = wide ? Math.min(0.42 * view.width, view.height) : 0.5 * view.height;
    const [cx, cy] = [wide ? side / 2 + 8 : view.width / 2, side / 2 + (wide ? (view.height - side) / 2 : 0)];
    const unit = 0.56 * side;
    const { width: w, height: h, stress, kept } = now;
    box(c, cx - (w * unit) / 2, cy - (h * unit) / 2, w * unit, h * unit, { fill: fade(colors[INKS[kind.value]], 0.75), stroke: colors.ink, radius: 3 });
    // The size at which the material would be content.
    const [rw, rh] = [(w / kept[0]) * unit, (h / kept[1]) * unit];
    const water = kind.value === "water";
    if (!water) stroke(c, [[cx - rw / 2, cy - rh / 2], [cx + rw / 2, cy - rh / 2], [cx + rw / 2, cy + rh / 2], [cx - rw / 2, cy + rh / 2], [cx - rw / 2, cy - rh / 2]], colors.ink, 1.5, { dash: [5, 4] });
    // Arrows show how the material pushes or pulls the hands at its sides.
    const reach = largest();
    const long = Math.max(-1, Math.min(1, stress / reach)) * 0.16 * side;
    if (Math.abs(long) > 2) {
      for (const sign of [-1, 1]) {
        const x = cx + sign * ((w * unit) / 2 + 5);
        const far = x + sign * Math.abs(long);
        stroke(c, long < 0 ? [[x, cy], [far, cy]] : [[far, cy], [x, cy]], colors.s2, 3, { arrow: true });
      }
    }
    letters(c, water ? "no first size" : "dashed: goes back to this", cx, cy + 0.44 * side, { color: colors.muted, size: 12, weight: 400 });

    const plot = new Plot(view, {
      x: [0.78, 1.22],
      y: [-reach, reach],
      box: wide ? [side + 74, 26, -14, -42] : [58, side + 24, -14, -42],
    });
    plot.axes({ x: "width", y: "stress in kPa (above 0: it pulls back)", formatX: (v) => `${Math.round(100 * v)} %`, formatY: (v) => digits(v / 1000, 2) });
    plot.line([[0.78, 0], [1.22, 0]], colors.muted, 1);
    plot.line([[1, -reach], [1, reach]], colors.line, 1);
    plot.line(trail, colors[INKS[kind.value]] === colors.shape ? colors.s1 : colors[INKS[kind.value]], 2);
    plot.dot([w, stress], 5, colors.ink);
    numbers.set({
      width: `${digits(100 * w, 3)} %`,
      rest: water ? "none" : `${digits((100 * w) / kept[0], 3)} %`,
      stress: `${digits(stress / 1000, 2)} kPa`,
    });
  }

  function largest() {
    let most = 200;
    for (const [, s] of trail) most = Math.max(most, Math.abs(s));
    const base = 10 ** Math.floor(Math.log10(most));
    return [1, 2, 5, 10].map((m) => 1.1 * m * base).find((v) => v >= most * 1.05) ?? 11 * base;
  }

  restart();
  return {
    redraw: draw,
    frame(dt) {
      if (alone.checked) {
        phase += Math.min(dt, 0.05);
        // Down, back, up and back, a little farther in each round.
        const far = Math.min(0.18, 0.06 + 0.012 * phase);
        const to = 1 - far * Math.sin(1.4 * phase);
        width.value = to;
        pull(to);
      }
      if (dirty || view.dirty) draw();
      dirty = view.dirty = false;
    },
  };
}
