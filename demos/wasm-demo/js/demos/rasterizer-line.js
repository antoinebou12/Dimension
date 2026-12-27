// Bresenham's line on a coarse grid, one pixel at a time, with the distance to the true line.

import { View, colors, draggable, fade } from "../view.js";
import { caption, controls, h, player, readouts, stage } from "../ui.js";

const [WIDTH, HEIGHT] = [22, 11];

export function mount(root, { linePixels }) {
  const split = h("div", { class: "main-side" });
  root.append(split);
  const canvas = stage(split, "A grid of pixels with a line between two ends that can be dragged", "low");
  const side = h("div");
  split.append(side);
  const numbers = readouts(side, { count: "Pixels", error: "Error", distance: "Distance to the true line" });
  const steps = player(root, { label: "Pixel", interval: 0.35, onChange: () => (dirty = true) });
  const say = caption(root);
  const bar = controls(root);
  const end = bar.slider("Height of the right end", { min: 0, max: HEIGHT - 1, value: 7 }, () => {
    ends[1][1] = HEIGHT - 1 - end.value;
    build();
  });

  const view = new View(canvas, { flat: true, fit: [WIDTH / 2 + 0.2, HEIGHT / 2 + 0.2] });
  const ends = [[1, 8], [20, 3]];
  let pixels = [];
  let dirty = true;
  const world = ([x, y]) => [x - WIDTH / 2, HEIGHT / 2 - y, 0];
  const center = ([x, y]) => world([x + 0.5, y + 0.5]);

  function build() {
    const flat = linePixels(...ends[0], ...ends[1]);
    pixels = Array.from({ length: flat.length / 3 }, (_, i) => flat.slice(3 * i, 3 * i + 3));
    steps.setMax(pixels.length - 1, pixels.length - 1);
    numbers.set({ count: pixels.length });
    dirty = true;
  }

  draggable(view, () => ends.map((p, i) => ({
    at: center(p),
    reach: 30,
    move([x, y]) {
      const place = (v, size) => Math.max(0, Math.min(size - 1, Math.floor(v)));
      ends[i] = [place(x + WIDTH / 2, WIDTH), place(HEIGHT / 2 - y, HEIGHT)];
      end.value = HEIGHT - 1 - ends[1][1];
      build();
    },
  })));

  function draw() {
    view.clear();
    for (let y = 0; y <= HEIGHT; y++) view.line(world([0, y]), world([WIDTH, y]), colors.line, 1, { lift: -3 });
    for (let x = 0; x <= WIDTH; x++) view.line(world([x, 0]), world([x, HEIGHT]), colors.line, 1, { lift: -3 });
    pixels.forEach(([x, y], i) => {
      if (i > steps.step) return;
      const box = [[x, y], [x + 1, y], [x + 1, y + 1], [x, y + 1]].map(world);
      view.polygon(box, { fill: i === steps.step ? colors.s1 : fade(colors.s1, 0.5), lift: -2 });
    });
    view.line(center(ends[0]), center(ends[1]), colors.s2, 2.5, { lift: 1 });
    ends.forEach((p) => view.dot(center(p), 7, colors.ink, { lift: 3 }));
    view.flush();

    const [x, y, error] = pixels[steps.step];
    const [wide, high] = [0, 1].map((k) => Math.abs(ends[1][k] - ends[0][k]));
    // The error belongs to the diagonal neighbor. Without that step, it is the one of this pixel.
    const here = error - wide + high;
    numbers.set({
      error: String(error).replace("-", "−"),
      distance: `${(Math.abs(here) / Math.max(wide, high, 1)).toFixed(2)} pixels`,
    });
    const next = pixels[steps.step + 1];
    if (!next) say("The end. No pixel is more than half a pixel away from the true line.");
    else {
      const [side, up] = [next[0] !== x, next[1] !== y];
      const parts = [side && `2 × ${error} > −${high}, so step sideways and subtract ${high}`, up && `2 × ${error} < ${wide}, so step ${next[1] < y ? "up" : "down"} and add ${wide}`];
      say(`${parts.filter(Boolean).join(". Also ").replaceAll("-", "−")}.`);
    }
  }

  build();
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      steps.tick(dt);
      if (!dirty && !view.dirty) return;
      draw();
      dirty = view.dirty = false;
    },
  };
}
