// Many towers in space. The ones that nobody touches sleep and cost no time in the solver.

import { View } from "../view.js";
import { caption, controls, readouts, stage } from "../ui.js";
import { split } from "../mesh.js";
import { Solids } from "../solids.js";
import { iconButton } from "../icons.js";
import { IslandClock, Pile, firstHit, islandColor, onClick, throwFromEye } from "../piles.js";

export function mount(root, { PileLab }) {
  const { left, right } = split(root);
  const view = new View(stage(left, "Towers of boxes, colored by their island. Click to throw a ball, and drag to look from another side.", "tall"), { yaw: 0.6, pitch: 0.42 });
  const solids = new Solids(view);
  const say = caption(left);
  const bar = controls(right);
  const size = bar.slider("Towers", { min: 1, max: 25, value: 16 }, () => start());
  const sleep = bar.toggle("Calm islands sleep", true, () => rules());
  const floor = bar.toggle("The floor connects islands (a mistake)", false, () => rules());
  iconButton(bar, "throw", "Throw a ball", () => (first.stop(), hit()));
  iconButton(bar, "again", "Start again", () => start());
  const numbers = readouts(right, { islands: "Islands", awake: "Bodies awake", contacts: "Contacts for the solver", time: "Time of one step" });
  const clock = new IslandClock(stage(right, "The time of each step and the bodies that are awake", "low"));
  let pile;

  function start() {
    pile?.free();
    pile = new Pile(PileLab, "towers", size.value);
    pile.lab.keep("four", 0, 0);
    const wide = 0.75 * Math.ceil(Math.sqrt(size.value));
    Object.assign(view, { target: [0, 0.35, 0], fit: [0.62 * wide + 0.3, 0.4 * wide + 0.4] });
    view.resize();
    clock.clear();
    rules();
  }

  const rules = () => pile.lab.rules(sleep.checked, floor.checked);
  const hit = () => {
    const towers = pile.bodies.filter((b) => !b.radius);
    const [x, y, z] = towers[Math.floor(Math.random() * towers.length)].place;
    pile.throw([x + 0.5, y + 0.6, z + 1.8], [x, y, z]);
  };
  onClick(view, (event) => throwFromEye(pile, view, event));

  function draw() {
    view.clear();
    view.floor(2.25, 0.75);
    solids.draw(pile.items(islandColor), { shadows: true });
    view.flush();
    clock.draw();
  }

  const first = firstHit(view, 2.5, () => hit());
  start();
  return {
    redraw: draw,
    frame(dt) {
      first.tick(dt);
      if (pile.run(dt)) {
        clock.add(pile);
        numbers.set(clock.numbers(pile));
        if (floor.checked) say("All towers are one island because of the floor. As long as anything moves, all of them stay awake.");
        else if (!sleep.checked) say("Nothing may sleep. The solver holds up all towers again and again, although nothing happens.");
        else say("Click on a tower to throw a ball. Pale towers sleep, and only the one that was hit is computed.");
      }
      draw();
    },
  };
}
