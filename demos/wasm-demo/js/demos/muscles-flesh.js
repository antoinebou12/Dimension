// A soft muscle that hangs from a bone and holds a weight. It bulges by itself.

import { View, colors, mix } from "../view.js";
import { caption, controls, legend, readouts, stage } from "../ui.js";
import { percent, split } from "../mesh.js";
import { cross, dot, normalize, sub } from "../math.js";
import { Skin, Solids } from "../solids.js";
import { ArmPicture, Tube, ball, bone, flesh, tendon } from "../muscle-arm.js";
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

  const view = new View(canvas, { target: [0, -0.14, 0], fit: [0.12, 0.185], yaw: 0.5, pitch: 0.08 });
  const solids = new Solids(view);
  const muscle = new MuscleFlesh(LENGTH, RADIUS, SLICES);
  const triangles = muscle.surface();
  // The skin at both ends, where the tendons start, gets their color.
  const slice = (i) => Math.floor(triangles[3 * i] / SLICE);
  const ends = Array.from({ length: triangles.length / 3 }, (_, i) => slice(i) < 2 || slice(i) >= SLICES - 2);
  const skin = new Skin(triangles, ends, muscle.points());
  const fibers = muscle.fibers();
  const beam = new Tube([[-0.09, 1e-5], [-0.088, 0.012], [-0.08, 0.016], [0.08, 0.016], [0.088, 0.012], [0.09, 1e-5]].map(([x, radius]) => ({ at: [x, 0.012, 0], radius })));
  const iron = new Tube(ball(1, 0, 14).map(([y, radius]) => ({ at: [0, y, 0], radius })), 24);
  let playing = !matchMedia("(prefers-reduced-motion: reduce)").matches;
  let clock = 0;
  let now = 0;

  function draw() {
    const points = muscle.points();
    const at = (i) => [points[3 * i], points[3 * i + 1], points[3 * i + 2]];
    const [length, thick, volume] = muscle.sizes();
    view.clear();
    skin.move(points);
    const items = [{ mesh: beam, color: bone() }, { mesh: skin, color: flesh(now), core: tendon() }];
    if (weight.value) {
      const radius = ArmPicture.size(weight.value);
      const top = at(SLICES * SLICE)[1];
      iron.move(ball(radius, 0, 14).map(([y, r]) => ({ at: [0, top - radius + 0.002 + y, 0], radius: r })));
      items.push({ mesh: iron, color: colors.s1 });
    }
    solids.draw(items);
    if (lines.checked) {
      // Only those on the side that you see.
      const eye = view.fromView([0, 0, 1]);
      for (let k = INSIDE; k < SLICE; k++) {
        const line = Array.from(fibers.subarray(k * (SLICES + 1), (k + 1) * (SLICES + 1)), at);
        line.forEach((p, i) => {
          if (!i) return;
          const middle = at(i * SLICE);
          const out = normalize(cross(cross(sub(p, line[i - 1]), sub(p, middle)), sub(p, line[i - 1])));
          if (Math.abs(dot(out, eye)) > 0.12 && dot(sub(p, middle), eye) > 0) view.line(line[i - 1], p, mix(flesh(1), "#000000", 0.3), 1.5, { lift: 100 });
        });
      }
    }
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
