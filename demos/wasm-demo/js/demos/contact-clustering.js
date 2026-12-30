// Boxes that fall between slopes and on steps, seen from the side. Contacts that push the same way
// become one patch.

import { View, colors, mix } from "../view.js";
import { caption, choice, controls, legend, readouts, stage } from "../ui.js";
import { iconButton } from "../icons.js";
import { Pile, PALETTE, drawContact, paletteColor } from "../piles.js";

const SCENES = {
  trough: { size: 5, view: { target: [0, 0.62, 0], fit: [1.15, 0.66] } },
  steps: { size: 5, view: { target: [0.05, 0.85, 0], fit: [1.35, 0.85] } },
};

export function mount(root, { PileLab }) {
  const scene = choice(root, "Scene", [["trough", "Trough"], ["steps", "Stairs"]], "trough", () => start());
  const view = new View(stage(root, "Boxes that touch tiles and steps, with an arrow for each contact", "tall"), { flat: true, ...SCENES.trough.view });
  legend(root, [["shape", "Never moves"], ...PALETTE.slice(0, 3).map((color) => [color, "A patch"]), ["muted", "Left out"]]);
  const say = caption(root);
  const bar = controls(root);
  const angle = bar.slider("Normals differ by at most", { min: 5, max: 170, step: 5, value: 25, format: (v) => `${v}°` }, () => choose());
  const reach = bar.slider("Next contact within", { min: 1, max: 60, value: 30, format: (v) => `${v} cm` }, () => choose());
  iconButton(bar, "drop", "Let them fall again", () => start());
  const numbers = readouts(root, { contacts: "Contacts", patches: "Patches", kept: "For the solver", depth: "Sinks in", left: "Speed that is left" });
  let pile;

  function start() {
    pile?.free();
    const { size, view: look } = SCENES[scene.value];
    Object.assign(view, look);
    view.resize();
    pile = new Pile(PileLab, scene.value, size, true);
    choose();
  }

  const choose = () => pile.lab.keep("patches", reach.value / 100, (angle.value * Math.PI) / 180);

  function draw() {
    view.clear();
    view.line([-3, 0, 0], [3, 0, 0], colors.muted, 1.5);
    pile.drawFlat(view, (body) => (body.fixed ? colors.shape : mix(colors.shape, colors.stage, 0.55)));
    for (const c of pile.contacts) drawContact(view, c, c.order < 0 ? colors.muted : paletteColor(c.patch), { radius: c.order < 0 ? 3 : 5, long: c.order < 0 ? 0.06 : 0.13 });
    view.flush();
  }

  start();
  return {
    redraw: draw,
    frame(dt) {
      if (pile.run(dt)) {
        const [contacts, kept] = pile.lab.counts();
        const patches = new Set(pile.contacts.map((c) => c.patch)).size;
        const depth = Math.max(0, ...pile.contacts.map((c) => c.depth));
        numbers.set({ contacts, patches, kept, depth: `${(1000 * depth).toFixed(1)} mm`, left: `${(1000 * pile.lab.leftOver()).toFixed(1)} mm/s` });
        if (angle.value > 90) say("With such a wide angle, both faces of the box are one patch and share four contacts. They still hold this box, but nothing makes sure that each face gets one, and the area that is kept no longer means much.");
        else if (reach.value < 10) say("The reach is shorter than the gaps between the contacts, so each one is a patch of its own, and nothing is saved.");
        else say("Each face of a box is one patch, no matter how many tiles are below. Each dot stands for two contacts, one at the front and one at the back.");
      }
      draw();
    },
  };
}
