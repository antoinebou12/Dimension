// A plate that falls on a floor of glass: which four of its contacts are kept, and why.

import { View, colors, fade, mix } from "../view.js";
import { caption, controls, h, legend, player, readouts, stage } from "../ui.js";
import { hull2d } from "../math.js";
import { percent } from "../mesh.js";
import { Solids } from "../solids.js";
import { iconButton } from "../icons.js";
import { Pile } from "../piles.js";

const NAMES = ["s2", "s1", "s3", "low"];
const WORDS = [
  "The plate touches the floor in all these points. If the solver gets all of them, it does the same work many times.",
  "First, the deepest point. Without it, the plate would sink in here.",
  "Then the point that is farthest away from it. Now the plate can not tip over along this line.",
  "Then the point that makes the largest triangle. Now the plate stands on three legs.",
  "Last, the point that adds the most area to the triangle. The other points hardly help, so they are left out.",
];

export function mount(root, { PileLab, areaAround }) {
  const row = root.appendChild(h("div", { class: "columns" }));
  const [left, right] = [0, 1].map(() => row.appendChild(h("div")));
  left.append(h("h3", {}, "The plate falls"));
  right.append(h("h3", {}, "Its contacts, seen through the floor"));
  const view = new View(stage(left, "A plate that falls on the floor. Drag to look from another side."), { target: [0, 0.14, 0], fit: [0.36, 0.26], yaw: 0.5, pitch: 0.3 });
  const below = new View(stage(right, "The contacts of the plate from below, and the four that are kept"), { flat: true, fit: [0.29, 0.25] });
  const solids = new Solids(view);
  legend(root, [["shape", "Contact"], ...NAMES.map((color, i) => [color, ["Deepest", "Farthest", "Largest triangle", "Most area"][i]])]);
  const steps = player(root, { label: "Step", interval: 1.6, onChange: () => {} });
  steps.setMax(4);
  const say = caption(root);
  const bar = controls(root);
  const corners = bar.slider("Corners of the plate", { min: 5, max: 40, value: 16 }, () => start());
  iconButton(bar, "drop", "Let it fall again", () => start());
  const numbers = readouts(root, { found: "Contacts", kept: "For the solver", area: "Area that is left", weight: "Pushes of the kept ones", real: "Weight of the plate" });
  let pile;

  function start() {
    pile?.free();
    pile = new Pile(PileLab, "plate", corners.value);
    pile.lab.keep("four", 0, 0);
  }

  function draw() {
    view.clear();
    view.floor(0.5, 0.1);
    solids.draw(pile.items(() => mix(colors.shape, colors.s1, 0.35)), { shadows: true });
    const step = steps.step;
    for (const c of pile.contacts) {
      const chosen = c.order >= 0 && c.order < step;
      view.dot(c.place, chosen ? 5 : 2.5, chosen ? colors[NAMES[c.order]] : colors.muted, { ring: chosen, lift: 1e3 });
    }
    view.flush();

    below.clear();
    // Seen from below: x to the right, and the front of the plate at the top.
    const flat = ([x, , z]) => [x, z, 0];
    const [body] = pile.bodies;
    const rim = [-1, 1].flatMap((side) => body.outline.map(([x, y]) => flat(pile.at(body, [x, y, side * body.half]))));
    below.polygon(hull2d(rim).map(([x, y]) => [x, y, 0]), { fill: fade(colors.shape, 0.35), stroke: colors.shape, lift: -3 });
    const all = pile.contacts.map((c) => flat(c.place));
    if (all.length > 2) below.polygon(hull2d(all).map(([x, y]) => [x, y, 0]), { fill: fade(colors.muted, 0.14), lift: -2 });
    const chosen = pile.contacts.filter((c) => c.order >= 0 && c.order < step).sort((a, b) => a.order - b.order);
    if (chosen.length > 2) {
      const shape = hull2d(chosen.map((c) => flat(c.place))).map(([x, y]) => [x, y, 0]);
      below.polygon(shape, { fill: fade(colors.s1, 0.22), stroke: colors.s1, width: 2, lift: -1 });
    } else if (chosen.length === 2) {
      below.line(flat(chosen[0].place), flat(chosen[1].place), colors.s1, 2);
    }
    for (const c of pile.contacts) if (!chosen.includes(c)) below.dot(flat(c.place), 4, colors.muted);
    for (const c of chosen) {
      const [x, y] = flat(c.place);
      const far = Math.hypot(x, y) || 1;
      // The dot is as large as the push.
      below.dot([x, y, 0], 6 + Math.min(8, Math.sqrt(c.push)), colors[NAMES[c.order]], { lift: 1 });
      below.text([x + (0.028 * x) / far, y + (0.028 * y) / far, 0], String(c.order + 1), { dx: 0, dy: 5, align: "center" });
    }
    if (!pile.contacts.length) below.text([0, 0, 0], "No contact yet", { dx: 0, align: "center", color: colors.muted });
    below.flush();
  }

  start();
  return {
    redraw: draw,
    frame(dt) {
      steps.tick(dt);
      pile.run(dt);
      const [found, kept] = pile.lab.counts();
      const area = (list) => areaAround(Float64Array.from(list.flatMap((c) => [c.place[0], c.place[2]])));
      const whole = area(pile.contacts);
      const force = pile.contacts.reduce((sum, c) => sum + c.push, 0);
      numbers.set({
        found,
        kept,
        area: found > 2 && whole > 0 ? percent(area(pile.contacts.filter((c) => c.order >= 0)) / whole) : "–",
        weight: `${force.toFixed(1)} N`,
        real: `${pile.lab.weight().toFixed(1)} N`,
      });
      say(WORDS[steps.step]);
      draw();
    },
  };
}
