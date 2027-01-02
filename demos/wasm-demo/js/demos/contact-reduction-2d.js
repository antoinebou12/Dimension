// A plank that falls flat onto the floor: which four of its many contacts are kept, and why.

import { View, colors, fade, mix } from "../view.js";
import { caption, controls, h, legend, player, readouts, stage } from "../ui.js";
import { hull2d } from "../math.js";
import { percent } from "../mesh.js";
import { iconButton } from "../icons.js";
import { Pile } from "../piles.js";

const NAMES = ["s2", "s1", "s3", "low"];
/** The two rows of contacts are only 4 cm apart, so the view below stretches the thickness. */
const STRETCH = 6;
const WORDS = [
  "The plank touches the floor with every corner along its bottom edge, once at the front and once at the back.",
  "First, the deepest contact. Without it, the plank would sink in here.",
  "Then the contact farthest away from it. Now the plank can not tip along this line.",
  "Then the contact that makes the largest triangle. Now the plank stands on three legs.",
  "Last, the contact that adds the most area to the triangle. Four corners hold the whole plank.",
];

export function mount(root, { PileLab, areaAround }) {
  const row = root.appendChild(h("div", { class: "columns" }));
  const [left, right] = [0, 1].map(() => row.appendChild(h("div")));
  left.append(h("h3", {}, "The plank falls"));
  right.append(h("h3", {}, "Its contacts, seen from below"));
  const view = new View(stage(left, "A plank that falls flat onto the floor, with a mark at each contact."), { flat: true, target: [0, 0.17, 0], fit: [0.52, 0.32] });
  const below = new View(stage(right, "The contacts of the plank from below, with its thickness stretched, and the four that are kept."), { flat: true, fit: [0.52, 0.25] });
  legend(root, [["shape", "Contact"], ...NAMES.map((color, i) => [color, ["Deepest", "Farthest", "Largest triangle", "Most area"][i]])]);
  const steps = player(root, { label: "Step", interval: 1.6, onChange: () => {} });
  steps.setMax(4);
  const say = caption(root);
  const bar = controls(root);
  const corners = bar.slider("Corners along the bottom edge", { min: 2, max: 40, value: 16 }, () => start());
  iconButton(bar, "drop", "Let it fall again", () => start());
  const numbers = readouts(root, { found: "Contacts", kept: "For the solver", area: "Area that is left", weight: "Pushes of the kept ones", real: "Weight of the plank" });
  let pile;

  function start() {
    pile?.free();
    pile = new Pile(PileLab, "plank", corners.value, true);
    pile.lab.keep("four", 0, 0);
  }

  /** A place on the floor, seen from below with the thickness stretched. */
  const onFloor = ([x, , z]) => [x, z * STRETCH];

  function draw() {
    view.clear();
    view.line([-0.5, 0, 0], [0.5, 0, 0], colors.muted, 1.5);
    pile.drawFlat(view, () => mix(colors.shape, colors.s1, 0.35));
    const step = steps.step;
    for (const c of pile.contacts) {
      const chosen = c.order >= 0 && c.order < step;
      view.dot(c.place, chosen ? 5 : 2.5, chosen ? colors.s1 : colors.muted, { ring: chosen, lift: 1e3 });
    }
    view.flush();

    below.clear();
    const all = pile.contacts.map((c) => onFloor(c.place));
    if (all.length > 2) below.polygon(hull2d(all).map(([x, y]) => [x, y, 0]), { fill: fade(colors.shape, 0.25), stroke: colors.shape, lift: -2 });
    const chosen = pile.contacts.filter((c) => c.order >= 0 && c.order < step).sort((a, b) => a.order - b.order);
    if (chosen.length > 2) {
      const shape = hull2d(chosen.map((c) => onFloor(c.place))).map(([x, y]) => [x, y, 0]);
      below.polygon(shape, { fill: fade(colors.s1, 0.22), stroke: colors.s1, width: 2, lift: -1 });
    } else if (chosen.length === 2) {
      below.line([...onFloor(chosen[0].place), 0], [...onFloor(chosen[1].place), 0], colors.s1, 2);
    }
    for (const c of pile.contacts) if (!chosen.includes(c)) below.dot([...onFloor(c.place), 0], 3, colors.muted);
    for (const c of chosen) {
      const [x, z] = onFloor(c.place);
      // The dot is as large as the push.
      below.dot([x, z, 0], 6 + Math.min(8, Math.sqrt(c.push)), colors[NAMES[c.order]], { lift: 1 });
      // The numbers sit inside the plank, toward its middle.
      below.text([x * 0.84, z * 0.7, 0], String(c.order + 1), { dx: 0, dy: 4, align: "center" });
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
      const chosen = pile.contacts.filter((c) => c.order >= 0);
      const force = chosen.reduce((sum, c) => sum + c.push, 0);
      numbers.set({
        found,
        kept,
        area: found > 2 && whole > 0 ? percent(area(chosen) / whole) : "-",
        weight: `${force.toFixed(1)} N`,
        real: `${pile.lab.weight().toFixed(1)} N`,
      });
      say(WORDS[steps.step]);
      draw();
    },
  };
}
