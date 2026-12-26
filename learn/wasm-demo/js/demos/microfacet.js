// A ball whose material you can change, next to a table of balls to compare.

import { View, colors } from "../view.js";
import { controls, h, readouts, stage } from "../ui.js";
import { Pixels } from "../pixels.js";

const SIDE = 260;
const SMALL = 84;
const [GOOD, SMALL_GOOD] = [120, 40];
const COLORS = {
  copper: ["Copper", [0.95, 0.52, 0.32]],
  gold: ["Gold", [1.0, 0.71, 0.29]],
  silver: ["Silver", [0.95, 0.93, 0.88]],
  red: ["Red", [0.75, 0.08, 0.06]],
  blue: ["Blue", [0.05, 0.22, 0.6]],
  white: ["White", [0.85, 0.85, 0.85]],
};
const ROUGH = [0.05, 0.25, 0.45, 0.7, 1];

export function mount(root, { MaterialBall }) {
  const split = h("div", { class: "main-side" });
  root.append(split);
  const canvas = stage(split, "A ball under a blue sky, with a lamp. Drag to move the lamp.", "tall grab");
  const side = h("div");
  split.append(side);
  side.append(h("h3", {}, "Smooth to rough, as metal and as plastic"));
  const table = stage(side, "Ten small balls: five steps of roughness as metal above, and as plastic below. Click one to use it.", "low");
  const numbers = readouts(side, { straight: "Reflected if you look straight at it", samples: "Samples per pixel" });
  const bar = controls(root);
  const color = bar.select("Color", Object.entries(COLORS).map(([id, [name]]) => [id, name]), "copper", () => restart(true));
  const roughness = bar.slider("Roughness", { min: 0.05, max: 1, step: 0.05, value: 0.3, format: (v) => v.toFixed(2) }, () => restart());
  const metalness = bar.slider("Metalness", { min: 0, max: 1, step: 0.1, value: 1, format: (v) => v.toFixed(1) }, () => restart());
  const right = bar.slider("Lamp to the right", { min: -80, max: 80, value: -35, format: (v) => `${v}°` }, () => restart(true));
  const up = bar.slider("Lamp up", { min: -10, max: 85, value: 45, format: (v) => `${v}°` }, () => restart(true));

  const view = new View(canvas, { flat: true });
  const small = new View(table, { flat: true });
  const picture = new Pixels(SIDE, SIDE);
  const pictures = Array.from({ length: 10 }, () => new Pixels(SMALL, SMALL));
  let ball = null;
  let balls = [];
  let turn = 0;

  const make = (size, rough, metal) => new MaterialBall(size, new Float64Array(COLORS[color.value][1]), rough, metal, (right.value * Math.PI) / 180, (up.value * Math.PI) / 180);

  function restart(all = false) {
    ball?.free();
    ball = make(SIDE, roughness.value, metalness.value);
    if (all) {
      balls.forEach((b) => b.free());
      balls = pictures.map((_, i) => make(SMALL, ROUGH[i % 5], i < 5 ? 1 : 0));
    }
    const straight = COLORS[color.value][1].map((c) => 0.04 * (1 - metalness.value) + c * metalness.value);
    const [low, high] = [Math.min(...straight), Math.max(...straight)].map((v) => `${Math.round(100 * v)}%`);
    numbers.set({ straight: low === high ? low : `${low} to ${high}, by color` });
    view.dirty = small.dirty = true;
  }

  let grab = null;
  canvas.addEventListener("pointerdown", (e) => {
    grab = [e.clientX, e.clientY, right.value, up.value];
    canvas.setPointerCapture(e.pointerId);
  });
  canvas.addEventListener("pointermove", (e) => {
    if (!grab) return;
    right.value = grab[2] + 0.4 * (e.clientX - grab[0]);
    up.value = grab[3] - 0.4 * (e.clientY - grab[1]);
    restart(true);
  });
  const stop = () => (grab = null);
  canvas.addEventListener("pointerup", stop);
  canvas.addEventListener("pointercancel", stop);

  /** Place and size of a small ball in the table. */
  function cell(i) {
    const size = Math.min(small.width / 5, small.height / 2);
    return [(small.width - 5 * size) / 2 + (i % 5) * size, (small.height - 2 * size) / 2 + Math.floor(i / 5) * size, size];
  }
  table.addEventListener("click", (e) => {
    const box = table.getBoundingClientRect();
    const [x, y] = [e.clientX - box.left, e.clientY - box.top];
    const i = pictures.findIndex((_, k) => {
      const [left, top, size] = cell(k);
      return x >= left && x < left + size && y >= top && y < top + size;
    });
    if (i < 0) return;
    roughness.value = ROUGH[i % 5];
    metalness.value = i < 5 ? 1 : 0;
    restart();
  });

  function work() {
    const start = performance.now();
    while (performance.now() - start < 8) {
      if (ball.passes() < GOOD) {
        ball.add(1000);
        view.dirty = true;
      }
      const next = balls[turn % 10];
      turn = (turn + 1) % 10;
      if (next.passes() < SMALL_GOOD) {
        next.add(1000);
        small.dirty = true;
      } else if (ball.passes() >= GOOD && balls.every((b) => b.passes() >= SMALL_GOOD)) return;
    }
  }

  restart(true);
  return {
    redraw: () => (view.dirty = small.dirty = true),
    frame() {
      work();
      if (view.dirty) {
        view.clear();
        picture.rgb(ball.pixels()).fit(view, { smooth: true });
        numbers.set({ samples: ball.passes() });
      }
      if (small.dirty) {
        small.clear();
        pictures.forEach((p, i) => {
          const [x, y, size] = cell(i);
          p.rgb(balls[i].pixels()).draw(small.context, x + 1, y + 1, size - 2, size - 2, { smooth: true });
          const active = ROUGH[i % 5] === roughness.value && metalness.value === (i < 5 ? 1 : 0);
          if (!active) return;
          small.context.strokeStyle = colors.s2;
          small.context.lineWidth = 3;
          small.context.strokeRect(x + 1.5, y + 1.5, size - 3, size - 3);
        });
      }
      view.dirty = small.dirty = false;
    },
  };
}
