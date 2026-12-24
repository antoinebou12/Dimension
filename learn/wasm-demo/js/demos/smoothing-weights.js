// One point and its neighbors in a flat sheet: where does each kind of average pull it?

import { View, colors, draggable, fade } from "../view.js";
import { caption, legend, readouts, stage } from "../ui.js";
import { clamp, length, sub } from "../math.js";

const RING = [[0.8, 0.15], [0.55, 0.7], [-0.75, 0.95], [-1.55, 0.1], [-0.8, -0.95], [0.5, -0.7]];

export function mount(root, { fan }) {
  const view = new View(stage(root, "A point with six neighbors that you can drag", "low grab"), { flat: true, fit: [2.6, 1.15] });
  legend(root, [["s2", "Plain average"], ["s3", "Cotangent weights"]]);
  const numbers = readouts(root, { uniform: "Plain average moves it by", cotangent: "Cotangent weights move it by" });
  const say = caption(root);
  const middle = [0.2, -0.05, 0];
  const ring = RING.map(([x, y]) => [x, y, 0]);

  draggable(view, () => [
    { at: middle, move: ([x, y]) => {
      const k = Math.min(1, 0.3 / (Math.hypot(x, y) || 1));
      [middle[0], middle[1]] = [k * x, k * y];
    } },
    ...ring.map((at, i) => ({
      at,
      // Neighbors keep their order around the middle, or the triangles would overlap.
      move: ([x, y]) => {
        const home = Math.atan2(RING[i][1], RING[i][0]);
        const turn = Math.atan2(y, x) - home;
        const angle = home + clamp(Math.atan2(Math.sin(turn), Math.cos(turn)), -0.3, 0.3);
        const r = clamp(Math.hypot(x, y), 0.6, 1.6);
        [at[0], at[1]] = [r * Math.cos(angle), Math.min(1.05, Math.max(-1.05, r * Math.sin(angle)))];
      },
    })),
  ]);

  function target(method) {
    const sheet = fan(middle[0], middle[1], ring.flatMap(([x, y]) => [x, y]));
    const smooth = sheet.smooth(method, 1, 1);
    const p = [...smooth.positions.subarray(0, 3)];
    sheet.free();
    smooth.free();
    return p;
  }

  function draw() {
    view.clear();
    ring.forEach((p, i) => {
      view.polygon([middle, p, ring[(i + 1) % ring.length]], { fill: fade(colors.shape, 0.35), stroke: colors["ink-2"], width: 1, lift: -10 });
      view.dot(p, 6, colors["ink-2"]);
    });
    const [plain, weighted] = ["uniform", "cotangent"].map(target);
    view.arrow(middle, sub(plain, middle), colors.s2, 3.5, 5);
    view.dot(plain, 5, colors.s2, { lift: 6 });
    view.dot(middle, 7, colors.ink, { lift: 2 });
    view.dot(weighted, 4, colors.s3, { lift: 8 });
    view.flush();
    const by = (p) => {
      const d = length(sub(p, middle));
      return d < 5e-4 ? "0" : d.toFixed(2);
    };
    numbers.set({ uniform: by(plain), cotangent: by(weighted) });
    say(length(sub(plain, middle)) > 0.02
      ? "The sheet is flat already, so nothing should move. The plain average still pulls the point to the side; the weights keep it where it is."
      : "The point is exactly in the middle, so both averages leave it alone. Drag a neighbor away.");
  }

  let dirty = true;
  return {
    redraw: () => (dirty = true),
    frame() {
      if (dirty || view.dirty) draw();
      dirty = view.dirty = false;
    },
  };
}
