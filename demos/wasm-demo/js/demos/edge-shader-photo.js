// The same filter on a finished picture, where only the color is left.

import { View, rgb, colors } from "../view.js";
import { Stopwatch, caption, choice, controls, digits, h, readouts, stage } from "../ui.js";
import { Pixels } from "../pixels.js";
import { EdgePainter } from "../edge-painter.js";

const [WIDTH, HEIGHT] = [360, 225];
const WORDS = {
  photo: "The filter finds the tower, but also clouds and waves, because all it sees is color. A photo does not say which change belongs to a thing.",
  scene: "The same duck as above, as a finished picture. With a limit of 14%, the wing has no line, because it has the same color as the body. With a smaller limit, the shadows get lines as well.",
};

export function mount(root, { EdgeFilter, edgeScene, testPicture }) {
  const what = choice(root, "Picture", [["photo", "Lighthouse"], ["scene", "The duck as a picture"]], "photo", () => load());
  const pair = h("div", { class: "pair" });
  root.append(pair);
  const views = [["The picture", "The picture before the filter"], ["Its lines", "The lines that the filter finds in the color"]].map(([title, label]) => {
    const card = h("div");
    pair.append(card);
    card.append(h("h3", {}, title));
    return new View(stage(card, label, "photo"), { flat: true });
  });
  const say = caption(root);
  const bar = controls(root);
  const operator = bar.select("Compare with", [["sobel", "Sobel: 8 neighbors"], ["roberts", "Roberts cross: 4 pixels"]], "sobel", () => compute());
  const reach = bar.slider("Pixels to the neighbor", { min: 1, max: 5, value: 1 }, () => compute());
  const limit = bar.slider("Smallest change", { min: 0.02, max: 0.6, step: 0.02, value: 0.14, format: (v) => `${Math.round(100 * v)}%` }, () => compute());
  const out = readouts(root, { inked: "Pixels with a line", time: "Time in Rust" });

  const pictures = views.map(() => new Pixels(WIDTH, HEIGHT));
  const watch = new Stopwatch();
  let bytes = new Uint8Array(0);
  let lines = [];
  let dirty = true;

  /** The scene from one side, with soft light and without lines. */
  function photograph() {
    const fit = [2.1, 1.38];
    const eye = { width: WIDTH, height: HEIGHT, target: [0, 0.02, 0.1], yaw: 0.55, pitch: 0.3, far: 5 * fit[0], scale: Math.min(WIDTH / (2 * fit[0]), HEIGHT / (2 * fit[1])) };
    const painter = new EdgePainter(eye, edgeScene(56));
    painter.render({ operator: "sobel", reach: 1, limits: [1, 1, 1], bends: true, detail: 1 });
    painter.show(0, { used: [0, 0, 0], cartoon: false });
    const flat = document.createElement("canvas");
    [flat.width, flat.height] = [WIDTH, HEIGHT];
    const c = flat.getContext("2d");
    c.fillStyle = colors.stage;
    c.fillRect(0, 0, WIDTH, HEIGHT);
    c.drawImage(painter.canvas, 0, 0);
    painter.gl?.getExtension("WEBGL_lose_context")?.loseContext();
    return c.getImageData(0, 0, WIDTH, HEIGHT).data;
  }

  function load() {
    if (what.value === "photo") {
      const flat = testPicture(WIDTH, HEIGHT);
      bytes = new Uint8Array(4 * WIDTH * HEIGHT).fill(255);
      for (let i = 0; i < WIDTH * HEIGHT; i++) bytes.set(flat.subarray(3 * i, 3 * i + 3), 4 * i);
    } else {
      bytes = new Uint8Array(photograph());
    }
    pictures[0].rgba(bytes);
    say(WORDS[what.value]);
    compute();
  }

  function compute() {
    const filter = new EdgeFilter(operator.value, reach.value, new Float32Array([limit.value, 1, 1]), true);
    const none = new Uint8Array(0);
    lines = watch.run(() => filter.lines(WIDTH, bytes, none, none));
    filter.free();
    let inked = 0;
    for (let i = 0; i < lines.length; i += 3) inked += lines[i] > 127;
    out.set({ inked: `${((300 * inked) / lines.length).toFixed(1)}%`, time: `${digits(watch.value, 2)} ms` });
    dirty = true;
  }

  function draw() {
    dirty = false;
    const [paper, ink] = [rgb(colors.stage), rgb(colors.ink)];
    pictures[1].paint((i) => paper.map((v, k) => v + ((ink[k] - v) * lines[3 * i]) / 255));
    views.forEach((view, i) => {
      view.dirty = false;
      view.clear();
      pictures[i].fit(view, { smooth: true });
    });
  }

  load();
  return {
    redraw: () => (dirty = true),
    frame() {
      if (dirty || views.some((v) => v.dirty)) draw();
    },
  };
}
