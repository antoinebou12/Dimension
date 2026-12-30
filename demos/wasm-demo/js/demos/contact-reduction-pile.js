// The same pile twice: on the left the solver gets all contacts, on the right four for each pair.

import { View, colors, mix } from "../view.js";
import { barChart } from "../chart.js";
import { caption, choice, controls, legend, readouts, stage } from "../ui.js";
import { percent, split } from "../mesh.js";
import { Solids } from "../solids.js";
import { iconButton } from "../icons.js";
import { Pile, firstHit, onClick, throwFromEye } from "../piles.js";
import { sub } from "../math.js";

const SIDES = [["all", "All contacts", "s2"], ["four", "Four for each pair", "s1"]];
/** How the scenes start, and how far both piles are from the middle. */
const SCENES = { tower: { size: 8, max: 12, apart: 0.55 }, heap: { size: 24, max: 45, apart: 0.9 } };

export function mount(root, { PileLab }) {
  const { left, right } = split(root);
  const scene = choice(left, "Scene", [["tower", "Tower"], ["heap", "Heap"]], "tower", () => {
    size.input.max = SCENES[scene.value].max;
    size.value = SCENES[scene.value].size;
    start();
  });
  const view = new View(stage(left, "Two equal piles of drums. Click to throw a ball at both, and drag to look from another side.", "tall"), { target: [0, 0.6, 0], fit: [1.5, 0.95], yaw: 0.15, pitch: 0.25 });
  const solids = new Solids(view);
  legend(left, [...SIDES.map(([, name, color]) => [color, name]), ["muted", "Contact that is left out"]]);
  const say = caption(left);
  const bar = controls(right);
  const size = bar.slider("Bodies in each pile", { min: 1, max: 12, value: 8 }, () => start());
  const rounds = bar.slider("Parts of a step", { min: 1, max: 30, value: 8 }, () => piles.forEach((pile) => pile.lab.rounds(rounds.value)));
  iconButton(bar, "throw", "Throw a ball", () => (first.stop(), hit()));
  iconButton(bar, "again", "Start again", () => start());
  const contacts = barChart(right, { title: "Contacts for the solver", format: String });
  const times = barChart(right, { title: "Time of the solver for one step", format: (v) => `${v.toFixed(2)} ms` });
  const numbers = readouts(right, { area: "Area that is left", all: "Sinks in: all", four: "Sinks in: four" });
  let piles = [];

  function start() {
    piles.forEach((pile) => pile.free());
    piles = SIDES.map(([keep]) => {
      const pile = new Pile(PileLab, scene.value, size.value);
      pile.lab.keep(keep, 0, 0);
      pile.lab.rounds(rounds.value);
      return pile;
    });
  }

  const shift = (i) => [(2 * i - 1) * SCENES[scene.value].apart, 0, 0];
  const hit = () => {
    const goal = [0, Math.max(0.2, 0.6 * height(piles[1])), 0];
    piles.forEach((pile) => pile.throw([0.35, goal[1] + 0.1, 1.6], goal));
  };
  onClick(view, (event) => {
    // The ray hits one pile, and the other one gets the same ball.
    const { goal } = piles[0].under(view.ray(event));
    const side = goal[0] < 0 ? 0 : 1;
    const seen = { ray: (e) => ({ ...view.ray(e), origin: sub(view.ray(e).origin, shift(side)) }) };
    piles.forEach((pile) => throwFromEye(pile, seen, event));
  });

  function draw() {
    view.clear();
    view.floor(1.75, 0.25);
    const items = piles.flatMap((pile, i) => pile.items((body) => {
      const color = body.fixed || body.radius ? colors.shape : mix(colors[SIDES[i][2]], colors.stage, 0.25);
      return body.asleep ? mix(color, colors.stage, 0.45) : color;
    }, shift(i)));
    solids.draw(items, { shadows: true });
    piles.forEach((pile, i) => {
      for (const c of pile.contacts) {
        const at = [0, 1, 2].map((k) => c.place[k] + shift(i)[k]);
        view.dot(at, c.order >= 0 ? 2.6 : 1.4, c.order >= 0 ? colors[SIDES[i][2]] : colors.muted, { ring: false, lift: 1e3 });
      }
      view.text([shift(i)[0], 0, 0.62], SIDES[i][1], { dx: 0, dy: 18, align: "center" });
    });
    view.flush();
  }

  const first = firstHit(view, 3.5, () => hit());
  start();
  return {
    redraw: draw,
    frame(dt) {
      first.tick(dt);
      if (piles.map((pile) => pile.run(dt)).some(Boolean)) {
        const counts = piles.map((pile) => pile.lab.counts());
        const rows = (values) => ({ values, rows: SIDES.map(([, name, color], i) => ({ name, color, value: values[i] })) });
        contacts.update(rows(counts.map((count) => count[1])).rows);
        times.update(rows(piles.map((pile) => pile.watches.solve.value)).rows);
        const [whole, kept] = piles[1].lab.areas();
        numbers.set({
          area: whole > 0 ? percent(kept / whole) : "–",
          all: sunk(piles[0]),
          four: sunk(piles[1]),
        });
      }
      const [one, two] = piles.map(height);
      if (piles.every((pile) => pile.bodies.every((b) => b.asleep || b.fixed))) say("Both piles sleep now, and cost no time at all. Click on one to throw a ball at both.");
      else if (scene.value === "tower" && Math.min(one, two) > 0.16 * size.value - 0.12) say("Both towers stand. The four contacts on the rim of each drum hold it like all of them. Click on a tower to throw a ball.");
      else say("Two piles never fall in the same way, because a tiny difference grows with each hit. What counts is that both come to rest.");
      draw();
    },
  };
}

/** The height of the highest body that is not a ball. */
const height = (pile) => Math.max(0, ...pile.bodies.filter((b) => !b.radius && !b.fixed).map((b) => b.place[1]));
const sunk = (pile) => `${(1000 * Math.max(0, ...pile.contacts.map((c) => c.depth))).toFixed(1)} mm`;
