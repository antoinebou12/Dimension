// How one particle becomes two: the plane, and which triangle goes to which side.

import { View, colors, draggable, fade, mix } from "../view.js";
import { caption, controls, digits, legend, readouts, stage } from "../ui.js";

const [SIZE, SPACING] = [5, 1];
const MIDDLE = 12;
/** How far the hand of the direction is from the particle. */
const ARM = 1.35;
/** So far the two sides move apart, to show the tear. */
const GAP = 0.32;

export function mount(root, { TearLab }) {
  const canvas = stage(root, "Triangles around one particle, and the plane that shares them out. Drag the arrow to turn the pull.");
  legend(root, [["s1", "Stays with the old particle"], ["s2", "Goes to the new particle"]]);
  const bar = controls(root);
  const angle = bar.slider("Direction of the pull", { min: 0, max: 355, step: 5, value: 25, format: (v) => `${v}°` }, () => build());
  const split = bar.toggle("Split the particle", true, () => build());
  const numbers = readouts(root, { particles: "Particles", torn: "Torn edges", old: "Mass of the old particle", new: "Mass of the new particle", sum: "Sum of both" });
  const say = caption(root);
  const view = new View(canvas, { flat: true, fit: [2.5, 2.35] });
  let places = [];
  let triangles = [];
  let count = 0;

  const direction = () => [Math.cos((angle.value * Math.PI) / 180), Math.sin((angle.value * Math.PI) / 180)];

  function build() {
    // The sheet lies in the XZ plane. On the picture, z points up.
    const lab = new TearLab(SIZE, SIZE, SPACING, 0, false);
    const [x, y] = direction();
    if (split.checked) lab.splitAt(MIDDLE, x, 0, y);
    const flat = lab.positions();
    places = Array.from({ length: flat.length / 3 }, (_, i) => [flat[3 * i], flat[3 * i + 2], 0]);
    triangles = Array.from(lab.triangles());
    count = places.length;
    // Every triangle has the same mass, so counting them gives the mass of a particle.
    const each = (0.15 * SPACING * SPACING) / 2 / 3;
    const mass = (v) => each * triangles.filter((i) => i === v).length;
    const [old, fresh] = [mass(MIDDLE), split.checked ? mass(SIZE * SIZE) : 0];
    const grams = (m) => `${digits(1000 * m, 3)} g`;
    numbers.set({ particles: count, torn: lab.tornEdges(), old: grams(old), new: split.checked ? grams(fresh) : "none yet", sum: grams(old + fresh) });
    say(split.checked
      ? "Each triangle goes to the side where its middle is. The two particles are drawn apart here. In the cloth they start at the same place, and the pull opens the tear."
      : "The plane goes through the particle and is square to the pull. Split it to see who goes where.");
    lab.free();
    view.dirty = true;
  }

  draggable(view, () => {
    const [x, y] = direction();
    return [{
      at: [ARM * x, ARM * y, 0],
      move: ([px, py]) => {
        angle.value = (Math.round((Math.atan2(py, px) * 180) / Math.PI / 5) * 5 + 360) % 360;
        build();
      },
    }];
  });

  build();
  return {
    redraw() {
      view.clear();
      const [x, y] = direction();
      // The new particle got the triangles above the plane, or the ones below it.
      const middles = (v) => {
        const own = [];
        for (let t = 0; t < triangles.length; t += 3) {
          const corners = triangles.slice(t, t + 3);
          if (corners.includes(v)) own.push(...corners.map((i) => places[i][0] * x + places[i][1] * y));
        }
        return own.reduce((sum, d) => sum + d, 0);
      };
      const isSplit = count > SIZE * SIZE;
      const side = isSplit && middles(SIZE * SIZE) > 0 ? 1 : -1;
      const at = (i) => {
        if (!isSplit || (i !== MIDDLE && i !== SIZE * SIZE)) return places[i];
        const way = (i === MIDDLE ? -1 : 1) * side * 0.5 * GAP;
        return [places[i][0] + way * x, places[i][1] + way * y, 0];
      };
      for (let t = 0; t < triangles.length; t += 3) {
        const corners = triangles.slice(t, t + 3);
        const color = corners.includes(SIZE * SIZE) ? colors.s2 : corners.includes(MIDDLE) ? colors.s1 : null;
        view.polygon(corners.map(at), { fill: color ? fade(color, 0.4) : fade(colors.muted, 0.1), stroke: color ?? mix(colors.muted, colors.stage, 0.4), width: color ? 2 : 1 });
      }
      view.line([-2.3 * y, 2.3 * x, 0], [2.3 * y, -2.3 * x, 0], colors.ink, 1.5, { dash: [6, 5], lift: 10 });
      view.arrow([0.55 * x, 0.55 * y, 0], [(ARM - 0.55) * x, (ARM - 0.55) * y, 0], colors.ink, 2.5, 20);
      view.dot(at(MIDDLE), 7, colors.s1, { lift: 30 });
      if (isSplit) view.dot(at(SIZE * SIZE), 7, colors.s2, { lift: 30 });
      view.flush();
    },
    frame() {
      if (view.dirty) this.redraw();
      view.dirty = false;
    },
  };
}
