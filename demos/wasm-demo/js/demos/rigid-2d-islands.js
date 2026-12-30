// Bodies that touch share a color. An island at rest gets pale and costs nothing until it is hit.

import { FlatScene } from "../flat-world.js";
import { caption, controls, readouts } from "../ui.js";

export function mount(root, { FlatWorld }) {
  const world = new FlatScene(root, {
    label: "Three towers and a ball. Each group of touching bodies has its own color.",
    tool: () => "throw",
  });
  world.islands = true;
  const say = caption(root);
  const row = controls(root);
  row.toggle("Contacts", true, (on) => (world.contacts = on));
  row.button("Start again", load);
  const out = readouts(root, { islands: "Islands", bodies: "Bodies", asleep: "Asleep" });
  world.contacts = true;

  function load() {
    world.load(new FlatWorld("towers"));
  }

  load();
  return {
    redraw: () => world.draw(),
    frame(dt) {
      world.step(dt);
      world.draw();
      const numbers = world.numbers();
      out.set({ islands: numbers.islands, bodies: numbers.bodies, asleep: numbers.asleep });
      say(numbers.asleep === numbers.bodies
        ? "Everything sleeps. Throw the ball at a tower: only what it hits wakes up."
        : "Strong colors are awake. An island falls asleep when all of its bodies rest for half a second.");
    },
  };
}
