// A still life as a photo on the left and in a style on the right, with a line to drag in between.

import { Pixels } from "../pixels.js";
import { STYLES } from "../styles.js";
import { Stopwatch, caption, choice, controls, readouts, stage } from "../ui.js";
import { View, colors, draggable } from "../view.js";

/** Pixels of the picture. While something moves, half as many along each side have to do. */
const [WIDE, HIGH] = [800, 450];
const REST = 0.15;

export function mount(root, { StillLife }) {
  const style = choice(root, "Style", STYLES.map(({ id, name }) => [id, name]), "strokes", () => pick());
  const canvas = stage(root, "A still life, as a photo on the left of the line and in a style on the right. Drag to turn it.", "grab");
  canvas.style.height = "auto";
  canvas.style.aspectRatio = `${WIDE} / ${HIGH}`;
  const view = new View(canvas, { yaw: 0.45, pitch: 0.32 });
  const say = caption(root);
  const rows = Object.fromEntries(STYLES.map(({ id, marks }) => {
    const bar = controls(root);
    const slider = bar.slider(marks.name, marks, () => touch());
    return [id, { slider, row: bar.row }];
  }));
  const bar = controls(root);
  const lamp = bar.slider("Place of the lamp", { min: -180, max: 180, step: 5, value: -40, format: (v) => `${v}°` }, () => touch());
  const ink = bar.toggle("Lines around things", true, () => touch());
  const numbers = readouts(root, { look: "Look at the scene", draw: "Draw in this style", size: "Pixels" });
  const watches = { look: new Stopwatch(), draw: new Stopwatch() };

  let split = 0.42;
  let moved = 0;
  let seen = "";
  let life = null;
  const pictures = new Map();
  let pair = null;
  let small = false;

  function touch() {
    seen = "";
    moved = REST;
  }

  function pick() {
    const now = STYLES.find(({ id }) => id === style.value);
    for (const [id, { row }] of Object.entries(rows)) row.hidden = id !== now.id;
    ink.checked = now.ink;
    say(now.text);
    for (const watch of Object.values(watches)) watch.value = 0;
    touch();
  }

  function sheet(name, width, height) {
    const key = `${name} ${width}`;
    if (!pictures.has(key)) pictures.set(key, new Pixels(width, height));
    return pictures.get(key);
  }

  function paint(half) {
    const part = half ? 0.5 : 1;
    const [width, height] = [WIDE * part, HIGH * part];
    life?.free();
    life = watches.look.run(() => new StillLife(width, height, view.yaw, view.pitch, (lamp.value * Math.PI) / 180));
    const { id, marks } = STYLES.find((one) => one.id === style.value);
    const size = rows[id].slider.value * (marks.pixels ? part : 1);
    const photo = sheet("photo", width, height);
    const drawn = sheet("drawn", width, height);
    drawn.rgb(watches.draw.run(() => life.draw(id, size, ink.checked)));
    photo.rgb(life.draw("photo", 1, false));
    pair = [photo, drawn];
    small = half;
    numbers.set({ look: `${watches.look.value.toFixed(1)} ms`, draw: `${watches.draw.value.toFixed(1)} ms`, size: `${width} × ${height}` });
    view.dirty = true;
  }

  function draw() {
    const c = view.context;
    const [photo, drawn] = pair;
    const x = split * view.width;
    view.clear();
    drawn.fit(view, { smooth: true });
    c.save();
    c.beginPath();
    c.rect(0, 0, x, view.height);
    c.clip();
    photo.fit(view, { smooth: true });
    c.restore();
    c.fillStyle = "#ffffff";
    c.fillRect(x - 1.5, 0, 3, view.height);
    c.beginPath();
    c.arc(x, view.height / 2, 13, 0, 7);
    c.fill();
    c.fillStyle = "#333333";
    for (const side of [-1, 1]) {
      c.beginPath();
      c.moveTo(x + 9 * side, view.height / 2);
      c.lineTo(x + 3 * side, view.height / 2 - 5);
      c.lineTo(x + 3 * side, view.height / 2 + 5);
      c.fill();
    }
    c.strokeStyle = colors.line;
  }

  draggable(view, () => [{
    pixel: [split * view.width, view.height / 2],
    at: [0, 0, 0],
    reach: 28,
    move: (_, event) => {
      const box = canvas.getBoundingClientRect();
      split = Math.max(0, Math.min(1, (event.clientX - box.left) / box.width));
    },
  }]);
  pick();
  return {
    redraw: () => (view.dirty = true),
    frame(dt) {
      view.pitch = Math.max(0.08, Math.min(1.3, view.pitch));
      const now = `${view.yaw} ${view.pitch} ${lamp.value}`;
      if (now !== seen) {
        const first = !pair;
        seen = now;
        moved = REST;
        paint(!first);
      } else if (small && (moved -= dt) < 0) paint(false);
      if (!view.dirty) return;
      view.dirty = false;
      draw();
    },
  };
}
