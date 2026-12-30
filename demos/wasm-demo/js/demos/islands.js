// Towers, dominoes and a bridge from the side. Each island has a color, and gets pale when it sleeps.

import { View, colors, fade } from "../view.js";
import { caption, choice, controls, readouts, stage } from "../ui.js";
import { iconButton } from "../icons.js";
import { IslandClock, Pile, firstHit, islandColor, onClick } from "../piles.js";

const SCENES = {
  towers: { size: 4, view: { target: [0, 0.6, 0], fit: [1.75, 0.75] }, say: "Each tower is an island. Click on a tower to throw a ball: only this tower wakes up, until one of its boxes hits the next one." },
  bridge: { size: 3, view: { target: [0, 0.6, 0], fit: [1.75, 0.75] }, say: "The planks lie on two pillars each, so the whole bridge is one island. A hit at one end wakes the other end too." },
  dominoes: { size: 14, view: { target: [0, 0.6, 0], fit: [1.75, 0.75] }, say: "Dominoes that stand alone are islands of their own. While they fall on each other, the islands grow together." },
};

export function mount(root, { PileLab }) {
  const scene = choice(root, "Scene", [["towers", "Towers"], ["bridge", "Bridge"], ["dominoes", "Dominoes"]], "towers", () => start());
  const view = new View(stage(root, "Bodies in the plane, colored by their island. Click to throw a ball.", "tall"), { flat: true, ...SCENES.towers.view });
  const say = caption(root);
  const bar = controls(root);
  iconButton(bar, "throw", "Throw a ball", () => (first.stop(), hit()));
  iconButton(bar, "again", "Start again", () => start());
  const sleep = bar.toggle("Calm islands sleep", true, () => rules());
  const floor = bar.toggle("The floor connects islands (a mistake)", false, () => rules());
  const numbers = readouts(root, { islands: "Islands", awake: "Bodies awake", contacts: "Contacts for the solver", time: "Time of one step" });
  const clock = new IslandClock(stage(root, "The time of each step and the bodies that are awake", "low"));
  let pile;

  function start() {
    pile?.free();
    pile = new Pile(PileLab, scene.value, SCENES[scene.value].size, true);
    clock.clear();
    rules();
  }

  const rules = () => pile.lab.rules(sleep.checked, floor.checked);
  /** The ball comes from the side that is closer. */
  const throwAt = ([x, y]) => pile.throw([Math.sign(x || -1) * 1.65, Math.max(0.1, y), 0], [x, Math.max(0.09, y), 0], 7);
  const hit = () => throwAt(scene.value === "dominoes" ? [-1.3, 0.3] : [-1.1, 0.7]);
  onClick(view, (event) => throwAt(view.unproject(event)));

  function draw() {
    view.clear();
    view.line([-9, 0, 0], [9, 0, 0], colors.muted, 1.5);
    pile.drawFlat(view, islandColor);
    // The graph: a line for each pair that touches.
    const pairs = new Set();
    for (const { body, other } of pile.contacts) {
      if (other < 0 || pairs.has(`${body} ${other}`)) continue;
      pairs.add(`${body} ${other}`);
      view.line(pile.bodies[body].place, pile.bodies[other].place, fade(colors.ink, 0.55), 1.5, { lift: 1 });
    }
    for (const body of pile.bodies) view.dot(body.place, 2.5, colors.ink, { ring: false, lift: 1 });
    // One sign of sleep for each island, at its highest body.
    const top = new Map();
    for (const body of pile.bodies) if (body.asleep && !(top.get(body.island)?.place[1] > body.place[1])) top.set(body.island, body);
    for (const body of top.values()) view.text(body.place, "z z", { dx: 0, dy: -0.22 * view.scale, align: "center", color: colors.muted });
    view.flush();
    clock.draw();
  }

  const first = firstHit(view, 2, () => hit());
  start();
  return {
    redraw: draw,
    frame(dt) {
      first.tick(dt);
      if (pile.run(dt)) {
        clock.add(pile);
        numbers.set(clock.numbers(pile));
        say(floor.checked
          ? "The floor touches everything, so all is one island. As soon as one body moves, all of them have to be computed."
          : SCENES[scene.value].say);
      }
      draw();
    },
  };
}
