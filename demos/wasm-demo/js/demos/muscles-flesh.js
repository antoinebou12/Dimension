// A soft muscle that hangs from a bone and holds a weight. It bulges by itself.

import { View, colors } from "../view.js";
import { caption, controls, legend, readouts, stage } from "../ui.js";
import { percent, split } from "../mesh.js";
import { sub } from "../math.js";
import { Anatomy, BONE, Loft, MUSCLE, PLAIN, TENDON } from "../anatomy.js";
import { SoftBody, ironBall } from "../arm.js";
import { ball } from "../muscle-arm.js";
import { iconButton } from "../icons.js";

const LENGTH = 0.2;
const RADIUS = 0.025;
const SLICES = 14;
/** Points in a slice, and how many of them are inside. */
const SLICE = 17;
const INSIDE = 9;

export function mount(root, { MuscleFlesh, exciteMuscle }) {
  const { left, right } = split(root);
  const canvas = stage(left, "A muscle that hangs from a bone and holds an iron ball. Drag to look from another side.", "tall");
  legend(left, [["bad", "Muscle, darker when it is active"], ["s1", "Weight"]]);
  const bar = controls(right);
  const active = bar.slider("Activation", { min: 0, max: 100, value: 60, format: (v) => `${v} %` }, () => (playing = false));
  const weight = bar.slider("Weight", { min: 0, max: 20, value: 5, format: (v) => `${v} kg` });
  const water = bar.toggle("The muscle keeps its volume", true);
  const lines = bar.toggle("Show the fibers", true);
  iconButton(bar, "exercise", "Pull and rest", () => {
    playing = true;
    clock = 0;
  });
  const numbers = readouts(right, { length: "Length", thick: "Thickness", volume: "Volume" });
  const say = caption(right);

  const view = new View(canvas, { target: [0, -0.146, 0], fit: [0.12, 0.196], yaw: 0.5, pitch: 0.08 });
  const anatomy = new Anatomy(view);
  const muscle = new MuscleFlesh(LENGTH, RADIUS, SLICES);
  const body = new SoftBody(SLICES + 1);
  const white = (part) => Math.max(0, 1 - part / 0.13, 1 - (1 - part) / 0.13);
  /** Rings around a vertical line, or around one along x for the bone. */
  const turned = (loft, profile, x = false) => loft.rings(profile.map(([far, radius]) => (x
    ? { at: [far, 0.014, 0], front: [0, 0, 1], side: [0, 1, 0], a: radius, b: radius }
    : { at: [0, far, 0], front: [0, 0, 1], side: [1, 0, 0], a: radius, b: radius })));
  const shape = Array.from({ length: 41 }, (_, i) => {
    const x = (i - 20) / 20;
    return [0.095 * x, Math.max(1e-5, (0.0135 + 0.009 * Math.abs(x) ** 5) * Math.sqrt(Math.max(0, 1 - Math.abs(x) ** 18)))];
  });
  const beam = turned(new Loft(41, 24), shape.reverse(), true);
  const [iron, cord] = [new Loft(25, 32), new Loft(6, 14)];
  let playing = !matchMedia("(prefers-reduced-motion: reduce)").matches;
  let clock = 0;
  let now = 0;

  function draw() {
    const points = muscle.points();
    const at = (i) => [points[3 * i], points[3 * i + 1], points[3 * i + 2]];
    const [length, thick, volume] = muscle.sizes();
    view.clear();
    const items = [{ kind: BONE, loft: beam }, { kind: MUSCLE, loft: body.move(points, { white }), active: now, bundles: 18 }];
    if (weight.value) {
      const radius = ironBall(weight.value);
      const top = at(SLICES * SLICE)[1];
      const wide = Math.hypot(...sub(at(SLICES * SLICE + INSIDE), at(SLICES * SLICE)));
      turned(cord, [0.004, 0, -0.004, -0.008, -0.013, -0.018].map((y, i) => [top + y, wide * (1 - 0.06 * i)]).reverse());
      turned(iron, ball(radius, top - radius - 0.014, 24));
      items.push({ kind: TENDON, loft: cord, bundles: 7 }, { kind: PLAIN, loft: iron, color: colors.s1 });
    }
    anatomy.draw(items, { lines: lines.checked ? 1 : 0 });
    view.flush();
    numbers.set({ length: percent(length), thick: percent(thick), volume: percent(volume) });
    say(!water.checked
      ? "Now the muscle may lose volume, as if it were a sponge full of air. It gets shorter but hardly thicker. No real muscle looks like that."
      : now < 0.05 ? "Without a signal, the muscle is soft, and the weight pulls it longer. It gets thinner, because its volume stays the same."
        : length > 0.97 ? "The muscle pulls as hard as it can, but the weight is too heavy to lift it by much."
          : "The fibers get shorter and lift the weight. The flesh between them has to go somewhere, so the muscle gets thicker.");
  }

  draw();
  return {
    redraw: draw,
    frame(dt) {
      if (playing) {
        clock += dt;
        active.value = clock % 4 < 2.2 ? 60 : 0;
      }
      now = exciteMuscle(now, active.value / 100, dt);
      muscle.set(now, weight.value, water.checked);
      muscle.advance(dt);
      draw();
    },
  };
}
