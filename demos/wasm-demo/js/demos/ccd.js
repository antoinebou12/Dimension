// Two rooms with the same balls. Only one program looks for walls on the way.

import { View, colors, fade, mix } from "../view.js";
import { controls, digits, h, readouts, stage } from "../ui.js";

const RADIUS = 0.04;
/** Seconds for a step in slow motion. */
const SLOW = 0.35;
const COUNT = 40;
/** Seconds from the escape of the last ball to a new start. */
const REST = 3;

export function mount(root, { CcdRooms }) {
  const pair = h("div", { class: "pair" });
  root.append(pair);
  const rooms = [[false, "Looks for walls after each step"], [true, "Goes from hit to hit"]].map(([along, title]) => {
    const half = h("div");
    pair.append(half);
    half.append(h("h3", {}, title));
    const view = new View(stage(half, `Balls in a room with thin walls. The program ${along ? "goes from hit to hit" : "looks for walls after each step"}.`, "low"), { flat: true, fit: [1.95, 1.3] });
    return { along, view, before: null };
  });
  const bar = controls(root);
  const speed = bar.slider("Speed", { min: 1, max: 60, value: 6, format: (v) => `${v} m/s` }, () => start());
  const rate = bar.select("Steps per second", [["30", "30"], ["60", "60"], ["240", "240"], ["960", "960"]], "60", () => start());
  const slow = bar.toggle("Slow motion", false, () => (wait = 0));
  bar.button("Start again", () => start());
  const numbers = readouts(root, { way: "Way in a step", lostAfter: "Escaped when looking after", lostAlong: "Escaped when going to hits", hits: "Hits found on the way" });
  let lab = null;
  let wait = 0;
  let empty = 0;
  let dirty = true;

  function start() {
    lab?.free();
    lab = new CcdRooms(COUNT, RADIUS, speed.value);
    rooms.forEach((room) => (room.before = null));
    wait = empty = 0;
    dirty = true;
  }

  function step() {
    for (const room of rooms) room.before = lab.balls(room.along);
    lab.step(1 / Number(rate.value));
    dirty = true;
  }

  function draw() {
    const walls = lab.walls();
    for (const { along, view, before } of rooms) {
      const balls = lab.balls(along);
      view.clear();
      view.polygon([[-1.5, -1, 0], [1.5, -1, 0], [1.5, 1, 0], [-1.5, 1, 0]], { fill: mix(colors.stage, colors.shape, 0.25), lift: -9 });
      for (let i = 0; i < walls.length; i += 4) view.line([walls[i], walls[i + 1], 0], [walls[i + 2], walls[i + 3], 0], colors.ink, 3);
      for (let i = 0; i < balls.length; i += 2) {
        const at = [balls[i], balls[i + 1], 0];
        const outside = Math.abs(at[0]) > 1.5 || Math.abs(at[1]) > 1;
        const color = outside ? colors.bad : along ? colors.s3 : colors.s1;
        if (before && slow.checked) view.line([before[i], before[i + 1], 0], at, fade(color, 0.45), 2, { lift: -1 });
        view.ball(at, RADIUS, color);
      }
      view.flush();
    }
    numbers.set({ way: `${digits((100 * speed.value) / Number(rate.value))} cm`, lostAfter: `${lab.lost(false)} of ${COUNT}`, lostAlong: `${lab.lost(true)} of ${COUNT}`, hits: lab.hits });
  }

  start();
  root.append(h("p", { class: "units" }, "The room is 3 meters wide, and the walls are thinner than a hair. In slow motion, lines show the last step of each ball."));
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      wait += dt;
      const time = slow.checked ? SLOW : 1 / Number(rate.value);
      // A slow computer skips steps instead of falling behind.
      for (let i = 0; i < 20 && wait >= time; i++) {
        wait -= time;
        step();
      }
      wait = Math.min(wait, time);
      empty = lab.lost(false) === COUNT ? empty + dt : 0;
      if (empty > REST) start();
      if (dirty || rooms.some(({ view }) => view.dirty)) draw();
      dirty = false;
      rooms.forEach(({ view }) => (view.dirty = false));
    },
  };
}
