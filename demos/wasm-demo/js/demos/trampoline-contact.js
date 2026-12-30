// One overlap of the ball with a particle of the cloth, and the way that each of them takes.

import { View, colors, draggable, fade } from "../view.js";
import { caption, controls, readouts, stage } from "../ui.js";

/** Millimeters from the middle of the ball to a particle that just touches. */
const REACH = 140;

export function mount(root, { separateBall }) {
  let place = [25, -60];
  let dirty = true;
  const redraw = () => (dirty = true);

  const pushes = controls(root).toggle("The cloth pushes back", true, redraw);
  const canvas = stage(root, "A ball and one particle of the cloth inside of it. Drag the particle.");
  const say = caption(root);
  const bar = controls(root);
  const heavier = bar.slider("Mass of the ball", { min: 1, max: 20, value: 2, format: (v) => `${v} × the particle` }, redraw);
  const numbers = readouts(root, { particle: "Particle: mass × way", ball: "Ball: mass × way" });
  const view = new View(canvas, { flat: true, target: [0, -10, 0], fit: [260, 185] });

  draggable(view, () => [{
    at: [...place, 0],
    reach: 40,
    move: ([x, y]) => {
      const size = Math.hypot(x, y) || 1;
      const shorter = Math.min(1, 170 / size);
      place = [x * shorter, y * shorter];
      redraw();
    },
  }]);

  function draw() {
    const [px, py, bx, by] = separateBall(...place, REACH, heavier.value, pushes.checked);
    const [x, y] = place;
    const touches = Math.hypot(px, py) > 0;
    view.clear();
    const circle = ([cx, cy], style) => {
      const [sx, sy] = view.project([cx, cy, 0]);
      view.push(0, (c) => {
        c.beginPath();
        c.arc(sx, sy, REACH * view.scale, 0, 2 * Math.PI);
        c.setLineDash(style.dash ?? []);
        if (style.fill) {
          c.fillStyle = style.fill;
          c.fill();
        }
        c.strokeStyle = style.stroke;
        c.lineWidth = 2;
        c.stroke();
        c.setLineDash([]);
      });
    };
    circle([bx, by], { fill: fade(colors.s2, 0.16), stroke: colors.s2 });
    if (bx || by) circle([0, 0], { stroke: fade(colors.s2, 0.5), dash: [5, 5] });
    if (touches) {
      view.arrow([x, y, 0], [px, py, 0], colors.s1, 3, 2);
      if (bx || by) view.arrow([0, 0, 0], [bx, by, 0], colors.s2, 3, 2);
      view.dot([x + px, y + py, 0], 7, colors.s1, { lift: 3 });
    }
    view.dot([x, y, 0], 7, touches ? fade(colors.s1, 0.45) : colors.s1, { lift: 1 });
    view.flush();

    const [particle, ball] = [Math.hypot(px, py), Math.hypot(bx, by)];
    const product = (m, way) => `${m} × ${way.toFixed(1)} mm = ${(m * way).toFixed(1)}`;
    numbers.set({ particle: product(1, particle), ball: product(heavier.value, ball) });
    say(!touches
      ? "They do not touch, so nothing happens."
      : pushes.checked
        ? "Both products are equal, and the arrows point away from each other. So no momentum gets lost."
        : "Only the particle moves. Its momentum comes from nowhere.");
  }

  return {
    redraw,
    frame() {
      if (dirty || view.dirty) draw();
      dirty = view.dirty = false;
    },
  };
}
