// Smoke in space that blows around a ball, from three rows of nozzles.

import { View, colors, draggable, mix } from "../view.js";
import { Stopwatch, caption, controls, readouts, stage } from "../ui.js";
import { count } from "../mesh.js";

const COUNT = 7500;
const ROWS = ["s1", "s2", "s3"];

export function mount(root, { CurlSmoke }) {
  const smoke = new CurlSmoke(COUNT);
  const half = smoke.size();
  const view = new View(stage(root, "Smoke in space that blows from the left around a ball. Drag the ball to move it.", "tall"), { fit: [4.4, 2.7], yaw: 0.45, pitch: 0.28 });
  const say = caption(root);
  const row = controls(root);
  const wind = row.slider("Wind", { min: 0, max: 3, step: 0.1, value: 1.2, format: (v) => v.toFixed(1) }, () => tell());
  const swirls = row.slider("Swirls", { min: 0, max: 2, step: 0.05, value: 0.55, format: (v) => v.toFixed(2) }, () => tell());
  const layers = row.slider("Sizes of swirls", { min: 1, max: 4, value: 2 }, () => tell());
  const out = readouts(root, { count: "Particles", time: "Time for one step" });
  const watch = new Stopwatch();
  out.set({ count: count(COUNT) });
  let shown = 0;

  function tell() {
    if (swirls.value === 0) say(wind.value === 0 ? "No wind and no swirls: the smoke stands still." : "Only the steady wind: the smoke parts in front of the ball and closes behind it.");
    else if (wind.value === 0) say("Without a wind, the smoke stays near the nozzles and swirls around.");
    else say("The steady wind and the curl noise are added. Neither of them blows through the surface of the ball.");
  }

  function draw() {
    view.clear();
    view.wireBox([-half[0], -half[1], -half[2]], half, colors.line, 1, { lift: -1e3 });
    const [bx, by, bz, radius] = smoke.ball();
    view.ball([bx, by, bz], radius, colors.shape);
    const trails = smoke.trails();
    const middle = view.toView([bx, by, bz])[2];
    // First what is behind the middle of the ball, then the ball, then what is in front of it.
    const parts = [0, 1].map(() => ROWS.map(() => new Path2D()));
    for (let i = 0; i < trails.length; i += 6) {
      const p = view.project([trails[i], trails[i + 1], trails[i + 2]]);
      const q = view.project([trails[i + 3], trails[i + 4], trails[i + 5]]);
      const path = parts[p[2] > middle ? 1 : 0][(i / 6) % 3];
      // Twice as long as the way of one step, and at least a dot.
      path.moveTo(p[0], p[1]);
      path.lineTo(2 * q[0] - p[0] + 0.6, 2 * q[1] - p[1]);
    }
    parts.forEach((paths, front) => view.push(middle + (front ? 1e-3 : -1e-3), (c) => {
      c.lineWidth = front ? 1.7 : 1.3;
      c.lineCap = "round";
      paths.forEach((path, k) => {
        c.strokeStyle = mix(colors[ROWS[k]], colors.stage, front ? 0.12 : 0.4);
        c.stroke(path);
      });
    }));
    view.flush();
  }

  draggable(view, () => {
    const [x, y, z, radius] = smoke.ball();
    return [{ at: [x, y, z], reach: radius * view.scale, move: (to) => smoke.moveBall(...to) }];
  });
  tell();
  return {
    redraw: draw,
    frame(dt) {
      watch.run(() => smoke.step(dt, wind.value, swirls.value, layers.value));
      shown += dt;
      if (shown > 0.4) {
        shown = 0;
        out.set({ time: `${watch.value.toFixed(1)} ms` });
      }
      draw();
    },
  };
}
