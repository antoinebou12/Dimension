// Take an object out of a picture: paint a few hints, and the cheapest cut finds the border.

import { View, colors, fade, rgb } from "../view.js";
import { Pixels } from "../pixels.js";
import { caption, controls, h, legend, readouts, stage } from "../ui.js";

const [WIDTH, HEIGHT] = [128, 80];
const BRUSH = 2.2;

/** What is painted at the start: strokes of the object, and of the background. */
const STROKES = [
  [1, [[32, 15], [32, 53]]],
  [2, [[8, 6], [118, 6]]],
  [2, [[10, 12], [10, 44]]],
  [2, [[46, 22], [80, 44]]],
  [2, [[6, 66], [36, 68]]],
  [2, [[84, 42], [124, 24]]],
  [2, [[70, 60], [112, 58]]],
  [2, [[84, 74], [102, 76]]],
];

export function mount(root, { cutPicture, cutOut }) {
  const [left, right] = [h("div"), h("div")];
  root.append(h("div", { class: "pair" }, left, right));
  const canvas = stage(left, "A gray picture. Paint a few hints on the object and on the background.", "photo paint");
  const result = stage(right, "The same picture. Only the object is still clear", "photo");
  const say = caption(root);
  const numbers = readouts(root, { size: "Size of the object", border: "Length of its border" });
  const bar = controls(root);
  const brush = bar.select("Paint", [["1", "Object"], ["2", "Background"], ["0", "Remove hints"]], "1");
  const smooth = bar.slider("Cost of a border", { min: 0, max: 8, step: 0.25, value: 2 }, () => (changed = true));
  bar.button("Clear all hints", () => {
    hints.fill(0);
    changed = true;
  });
  bar.button("Start again", () => begin());
  legend(root, [["s2", "Hint: object"], ["s1", "Hint: background"], ["s3", "The cut"]]);
  const [view, other] = [new View(canvas, { flat: true }), new View(result, { flat: true })];
  const picture = cutPicture(WIDTH, HEIGHT);
  const hints = new Uint8Array(WIDTH * HEIGHT);
  const [shown, cut] = [new Pixels(WIDTH, HEIGHT), new Pixels(WIDTH, HEIGHT)];
  let object = new Uint8Array(hints.length);
  let last = null;
  let wait = 0;
  let changed = true;
  let dirty = true;

  function dab([x, y], kind) {
    for (let row = Math.floor(y - BRUSH); row <= y + BRUSH; row++)
      for (let column = Math.floor(x - BRUSH); column <= x + BRUSH; column++) {
        if (row < 0 || column < 0 || row >= HEIGHT || column >= WIDTH) continue;
        if (Math.hypot(column + 0.5 - x, row + 0.5 - y) < BRUSH) hints[row * WIDTH + column] = kind;
      }
    changed = dirty = true;
  }
  function paint(from, to, kind) {
    const count = Math.max(1, Math.ceil(Math.hypot(to[0] - from[0], to[1] - from[1])));
    for (let i = 0; i <= count; i++) dab(from.map((k, axis) => k + ((to[axis] - k) * i) / count), kind);
  }
  function begin() {
    hints.fill(0);
    for (const [kind, [from, to]] of STROKES) paint(from, to, kind);
  }

  const under = (e) => {
    const area = canvas.getBoundingClientRect();
    return [((e.clientX - area.left) / area.width) * WIDTH, ((e.clientY - area.top) / area.height) * HEIGHT];
  };
  canvas.addEventListener("pointerdown", (e) => {
    canvas.setPointerCapture(e.pointerId);
    last = under(e);
    dab(last, Number(brush.value));
  });
  canvas.addEventListener("pointermove", (e) => {
    if (!last) return;
    const now = under(e);
    paint(last, now, Number(brush.value));
    last = now;
  });
  for (const event of ["pointerup", "pointercancel"]) canvas.addEventListener(event, () => (last = null));

  function search() {
    object = cutOut(picture, WIDTH, hints, smooth.value);
    const count = object.reduce((sum, v) => sum + v, 0);
    let border = 0;
    object.forEach((v, i) => {
      if ((i + 1) % WIDTH && v !== object[i + 1]) border++;
      if (i + WIDTH < object.length && v !== object[i + WIDTH]) border++;
    });
    numbers.set({ size: `${count} pixels`, border: `${border} pixels` });
    const [painted, both] = [hints.includes(1), hints.includes(1) && hints.includes(2)];
    say(!both
      ? `Paint a line on the ${painted ? "background" : "object"}, too. The search needs an example of both.`
      : smooth.value === 0
        ? "A border costs nothing, so each pixel decides alone, only by its brightness. Parts of the object are missing, and other spots are in."
        : "The cheapest cut separates the hints. It runs along edges, because cutting between two equal pixels is expensive.");
    changed = false;
    dirty = true;
  }

  function draw() {
    const [o, b] = [rgb(colors.s2), rgb(colors.s1)];
    const back = rgb(colors.stage);
    shown.paint((i) => {
      const v = 255 * picture[i];
      const hint = hints[i] && (hints[i] === 1 ? o : b);
      return hint ? hint.map((k) => 0.75 * k + 0.25 * v) : [v, v, v];
    });
    cut.paint((i) => {
      const v = 255 * picture[i];
      return object[i] ? [v, v, v] : back.map((k) => 0.86 * k + 0.14 * v);
    });
    view.clear();
    shown.draw(view.context, 0, 0, view.width, view.height);
    other.clear();
    cut.draw(other.context, 0, 0, other.width, other.height);
    for (const [target, color, wide] of [[view, fade(colors.s3, 0.9), 2], [other, colors.s3, 2.5]]) {
      const c = target.context;
      const [sx, sy] = [target.width / WIDTH, target.height / HEIGHT];
      c.beginPath();
      object.forEach((v, i) => {
        const [x, y] = [i % WIDTH, Math.floor(i / WIDTH)];
        if (x + 1 < WIDTH && v !== object[i + 1]) {
          c.moveTo((x + 1) * sx, y * sy);
          c.lineTo((x + 1) * sx, (y + 1) * sy);
        }
        if (y + 1 < HEIGHT && v !== object[i + WIDTH]) {
          c.moveTo(x * sx, (y + 1) * sy);
          c.lineTo((x + 1) * sx, (y + 1) * sy);
        }
      });
      c.strokeStyle = color;
      c.lineWidth = wide;
      c.lineCap = "round";
      c.stroke();
    }
  }

  begin();
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      // One cut takes longer than a frame, so while somebody paints, it only comes now and then.
      wait += dt;
      if (changed && (!last || wait > 0.3)) {
        search();
        wait = 0;
      }
      if (dirty || view.dirty || other.dirty) draw();
      dirty = view.dirty = other.dirty = false;
    },
  };
}
