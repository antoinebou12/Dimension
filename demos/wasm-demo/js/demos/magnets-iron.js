// A magnet over soft iron. Each square of the iron is a small dipole that follows the field at its place.

import { View, colors, draggable, mix, sequential } from "../view.js";
import { caption, choice, controls, digits, legend, readouts, stage } from "../ui.js";
import { drawMagnet } from "../magnet.js";
import { groups, headInTheMiddle, strokePath } from "../fields.js";
import { clamp } from "../math.js";

const RADIUS = 0.5;
const HALF = 3 * RADIUS;
const DEGREE = Math.PI / 180;
const BORDER = 13;
/** Teslas at which the color is the strongest. */
const MOST = 0.15;
/** Columns, rows and depth in cubes of 1 cm. */
const PIECES = { plate: [16, 3, 8], rod: [14, 1, 1] };
const newtons = (f) => (Math.abs(f) >= 0.1 ? `${digits(f)} N` : `${digits(1000 * f)} mN`);

export function mount(root, { IronPiece }) {
  const shape = choice(root, "Iron", [["plate", "Thick plate"], ["rod", "Rod"]], "plate", () => make());
  const canvas = stage(root, "A bar magnet over a piece of iron. Arrows in the iron show how each part of it is magnetized", "wide");
  legend(root, [["seq-0", "Iron that is hardly a magnet"], ["seq-1", "Iron that is a strong magnet"], ["s3", "Pull on the magnet"], ["muted", "Field lines"]]);
  const numbers = readouts(root, { pull: "Pull of the iron", mirror: "Pull of a perfect mirror", field: "Strongest part of the iron" });
  const say = caption(root);
  const bar = controls(root);
  const angle = bar.slider("Turn the magnet", { min: 0, max: 360, step: 5, value: 90, format: (a) => `${a}°` }, () => move());
  const softness = bar.slider("Permeability", { min: 0, max: 3, step: 0.05, value: 2, format: (s) => `${digits(10 ** s)}` }, () => move());
  const lines = bar.toggle("Field lines", true, () => move());

  const view = new View(canvas, { flat: true, target: [0, 2, 0], fit: [12, 6.4] });
  let iron = null;
  let at = [-3, 4.6];
  let state = null;
  let dirty = true;

  function make() {
    iron?.free();
    iron = new IronPiece(...PIECES[shape.value], 1);
    move();
  }

  /** Keeps the bar above the iron. */
  const low = (turn) => RADIUS + HALF * Math.abs(Math.sin(turn)) + 0.02;
  const above = ([x, y], turn) => [clamp(x, -10, 10), clamp(y, low(turn), 7.6)];

  function move() {
    const turn = angle.value * DEGREE;
    at = above(at, turn);
    const mu = 10 ** softness.value;
    const [fx, fy, , mirror, strongest] = iron.put(...at, turn, mu);
    const cells = groups(iron.grains(), 4);
    const paths = [];
    if (lines.checked) {
      // Lines leave from both ends of the bar, and each one is followed both ways.
      const [c, s] = [Math.cos(turn), Math.sin(turn)];
      for (const [end, back] of [[1, false], [-1, true]]) {
        for (let k = -4; k <= 4; k++) {
          const way = turn + (end < 0 ? Math.PI : 0) + 0.33 * k;
          const from = [at[0] + end * HALF * c + 1.04 * RADIUS * Math.cos(way), at[1] + end * HALF * s + 1.04 * RADIUS * Math.sin(way)];
          const line = groups(iron.line(...from, back, BORDER), 2);
          paths.push(back ? line.reverse() : line);
        }
      }
    }
    const pull = Math.hypot(fx, fy);
    state = { turn, fx, fy, pull, cells, paths };
    numbers.set({ pull: newtons(pull), mirror: shape.value === "plate" ? newtons(-mirror) : "Only for a plate", field: `${digits(strongest)} T` });
    say(mu < 1.05 ? "With a permeability of 1, the iron is as good as air, and nothing pulls."
      : at[1] - low(turn) < 1 ? "So close, the squares are too coarse. Real iron would pull up to three times as hard here."
      : shape.value === "rod" ? "A thin rod turns into a bar magnet with two poles of its own."
      : "Turn the magnet around. The arrows in the iron turn too, so it always pulls and never pushes.");
    dirty = true;
  }

  draggable(view, () => [{ at: [...at, 0], reach: 60, move: ([x, y]) => { at = [x, y]; move(); } }]);

  function draw() {
    const { turn, fx, fy, pull, cells, paths } = state;
    view.clear();
    for (const [x, y, mx, my] of cells) {
      const size = Math.hypot(mx, my);
      const share = Math.min(1, Math.sqrt(size / MOST));
      const r = 0.48;
      view.polygon([[x - r, y - r, 0], [x + r, y - r, 0], [x + r, y + r, 0], [x - r, y + r, 0]], { fill: sequential(share), lift: -1 });
      if (size < 1e-9) continue;
      const long = 0.2 + 0.55 * share;
      const [ux, uy] = [(long * mx) / size, (long * my) / size];
      view.arrow([x - ux / 2, y - uy / 2, 0], [ux, uy, 0], share > 0.55 ? colors.stage : colors.ink, 1.6, 1);
    }
    view.flush();
    const gray = mix(colors.muted, colors.stage, 0.25);
    for (const path of paths.filter((p) => p.length > 1)) {
      strokePath(view, path, gray, 1.2);
      headInTheMiddle(view, path, gray, 8);
    }
    drawMagnet(view, at, turn, RADIUS, HALF);
    if (pull > 1e-5) {
      const long = clamp(1.2 + 0.9 * Math.log10(pull / 1e-3), 0.4, 4.5) / pull;
      view.arrow([...at, 0], [long * fx, long * fy, 0], colors.s3, 3.5, 3);
    }
    view.flush();
  }

  make();
  return {
    redraw: () => (dirty = true),
    frame() {
      if (dirty || view.dirty) draw();
      dirty = view.dirty = false;
    },
  };
}
