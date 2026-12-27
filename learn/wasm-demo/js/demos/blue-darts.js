// Points that fill a square one by one, each with some space of its own.

import { View, colors, fade, mix } from "../view.js";
import { split } from "../mesh.js";
import { caption, controls, readouts, stage } from "../ui.js";

export function mount(root, { BlueDarts }) {
  const { left, right } = split(root);
  const view = new View(stage(left, "A square that fills with points, and the ring in which the last places were tried", "square"), { flat: true, target: [0.5, 0.5, 0], fit: [0.5, 0.5] });
  const say = caption(right);
  const row = controls(right);
  const distance = row.slider("Smallest distance", { min: 0.03, max: 0.2, step: 0.005, value: 0.085, format: (v) => v.toFixed(3) }, () => start());
  const speed = row.slider("Steps per second", { min: 1, max: 200, value: 12 }, () => {});
  const circles = row.toggle("Show the space of each point", true, () => (view.dirty = true));
  const run = row.button("Stop", () => go(!running));
  row.button("One step", () => {
    go(false);
    step(1);
  });
  row.button("Start again", () => {
    seed += 1;
    start();
    go(true);
  });
  const out = readouts(right, { points: "Points", active: "Still active", thrown: "Places tried" });
  let seed = 1;
  let darts = null;
  let running = true;
  let wait = 0;
  let done = false;

  function go(on) {
    running = on;
    run.textContent = on ? "Stop" : "Go on";
  }

  function start() {
    darts?.free();
    darts = new BlueDarts(distance.value, seed);
    done = false;
    tell();
  }

  function step(times) {
    done = !darts.step(times);
    if (done) go(false);
    tell();
  }

  function tell() {
    const points = darts.points().length / 2;
    out.set({ points, active: darts.active().length, thrown: darts.thrown });
    const tries = darts.tries();
    const count = tries.length / 3;
    if (done) say("No point is active any more, so the square is full.");
    else if (!count) say("The first point is somewhere by chance.");
    else if (tries.at(-1)) say(count === 1 ? "The first try next to the marked point was free." : `Try number ${count} next to the marked point was free. The red ones were too close to another point.`);
    else say("30 tries next to the marked point, and all were too close to others. So this point is finished.");
    view.dirty = true;
  }

  function draw() {
    view.clear();
    const { context: c, scale } = view;
    const r = distance.value;
    const points = darts.points();
    const active = new Set(darts.active());
    const place = (x, y) => view.project([x, y, 0]);
    // What sticks out on one side comes back on the other.
    const copies = (x, y, far, paint) => {
      for (const i of [-1, 0, 1]) for (const j of [-1, 0, 1]) if (x + i > -far && x + i < 1 + far && y + j > -far && y + j < 1 + far) paint(place(x + i, y + j));
    };
    if (circles.checked) {
      c.beginPath();
      for (let i = 0; i < points.length; i += 2)
        copies(points[i], points[i + 1], r / 2, ([x, y]) => {
          c.moveTo(x + (r / 2) * scale, y);
          c.arc(x, y, (r / 2) * scale, 0, 7);
        });
      c.fillStyle = mix(colors.stage, colors.s1, 0.2);
      c.fill();
    }
    const from = darts.from();
    const tries = darts.tries();
    if (from >= 0 && !done) {
      copies(points[2 * from], points[2 * from + 1], 2 * r, ([x, y]) => {
        c.beginPath();
        c.arc(x, y, 2 * r * scale, 0, 7);
        c.arc(x, y, r * scale, 0, 7, true);
        c.fillStyle = fade(colors.s2, 0.16);
        c.fill();
        c.beginPath();
        c.arc(x, y, 9, 0, 7);
        c.strokeStyle = colors.s2;
        c.lineWidth = 2.5;
        c.stroke();
      });
      for (let i = 0; i < tries.length; i += 3) {
        const [x, y] = place(tries[i], tries[i + 1]);
        c.beginPath();
        c.arc(x, y, tries[i + 2] ? 8 : 3, 0, 7);
        c.fillStyle = tries[i + 2] ? colors.good : colors.bad;
        c.fill();
      }
    }
    const size = Math.max(1.5, Math.min(4.5, 0.16 * r * scale));
    for (let i = 0; i < points.length; i += 2) {
      const [x, y] = place(points[i], points[i + 1]);
      c.beginPath();
      c.arc(x, y, size, 0, 7);
      c.fillStyle = active.has(i / 2) ? colors.s2 : colors.ink;
      c.fill();
    }
  }

  start();
  return {
    redraw: draw,
    frame(dt) {
      if (running) {
        wait += dt * speed.value;
        if (wait >= 1) step(Math.floor(wait));
        wait %= 1;
      }
      if (view.dirty) draw();
      view.dirty = false;
    },
  };
}
