// A live world in 2D: throw concave shapes around, and cut them all the way or only a part of it.

import { FlatScene } from "../flat-world.js";
import { caption, choice, controls, readouts } from "../ui.js";

const SCENES = [["letters", "Letters"], ["bridge", "Bridge"], ["towers", "Towers"]];
const HINTS = {
  throw: "Grab a shape and throw it.",
  cut: "Draw a line across the shapes. The blade goes all the way through.",
  slit: "Draw a line across a shape. The blade stops halfway, on the side where you start.",
};

export function mount(root, { FlatWorld }) {
  let running = true;
  const scene = choice(root, "Scene", SCENES, "letters", load);
  const tool = choice(root, "Tool", [["throw", "Throw"], ["cut", "Cut through"], ["slit", "Cut halfway"]], "cut", () => say(HINTS[tool.value]));
  const world = new FlatScene(root, {
    label: "Shapes that fall on a floor. Drag to throw or to cut them.",
    tool: () => ({ throw: "throw", cut: 1, slit: 0.5 })[tool.value],
    onCut: ({ apart, slits, hinges }) => {
      const parts = [
        apart && `${apart} ${apart === 1 ? "shape" : "shapes"} fell apart`,
        slits && `${slits} got a slit and stayed in one piece`,
        hinges && `${hinges} snapped`,
      ].filter(Boolean);
      say(parts.length ? `${parts.join(", ")}.` : "The line touched nothing that can be cut.");
    },
  });
  const say = caption(root);
  const row = controls(root);
  row.toggle("Convex parts", false, (on) => (world.parts = on));
  row.toggle("Contacts", false, (on) => (world.contacts = on));
  row.button("Start again", load);
  const pause = row.button("Pause", () => {
    running = !running;
    pause.textContent = running ? "Pause" : "Resume";
  });
  const out = readouts(root, { bodies: "Bodies", contacts: "Contact points", islands: "Islands", asleep: "Asleep" });

  function load() {
    world.load(new FlatWorld(scene.value));
    say(HINTS[tool.value]);
  }

  load();
  return {
    redraw: () => world.draw(),
    frame(dt) {
      if (running) world.step(dt);
      world.draw();
      out.set(world.numbers());
    },
  };
}
