// Rotary positions: each pair of numbers is an arrow that turns with the position of its word.

import { View, colors, fade } from "../view.js";
import { controls, h, legend, readouts, stage } from "../ui.js";
import { Plot, fixed, formula, live, onDrag, write } from "../language.js";

// A query and a key with eight numbers each, as four arrows. The arrows of a pair point nearly the
// same way, so the words fit together best if they are close.
const QUERY = [1.0, 0.2, 0.5, 0.9, -0.8, 0.6, 0.3, -1.0];
const KEY = [0.9, 0.5, 0.3, 1.0, -0.9, 0.4, 0.5, -0.9];
const PAIRS = QUERY.length / 2;
const [FAR, LAST] = [60, 200];

export function mount(root, { rotarySpeeds, rotaryTurn, dotProduct }) {
  const speeds = rotarySpeeds(QUERY.length);
  const canvas = stage(root, "Four pairs of arrows that turn with the position, and the score over the distance of the two words", "tall");
  canvas.classList.add("grab");
  legend(root, [["s1", "Query"], ["s2", "Key"], ["s3", "Score"]]);
  const bar = controls(root);
  const redraw = () => (dirty = true);
  const position = bar.slider("Position of the key", { min: 0, max: LAST, value: 5 }, redraw);
  const distance = bar.slider("Words between key and query", { min: 0, max: FAR, value: 3 }, redraw);
  const walk = bar.button("Move both words", () => {
    walking = !walking;
    walk.textContent = walking ? "Stop" : "Move both words";
  });
  const numbers = readouts(root, { key: "Position of the key", query: "Position of the query", score: "Score", still: "Score without positions" });
  const box = h("div");
  root.append(box);
  const show = formula(box, "score = sum over the pairs: |<var>q</var>| · |<var>k</var>| · cos(<var>α</var> + (<var>m</var> − <var>n</var>) · <var>θ</var>)", [
    ["|<var>q</var>|, |<var>k</var>|", "lengths of the two arrows of a pair"],
    ["<var>α</var>", "angle from key to query without positions"],
    ["<var>m</var>, <var>n</var>", "positions of query and key"],
    ["<var>θ</var>", "how far the arrows of this pair turn for each position"],
  ]);

  const view = new View(canvas, { flat: true });
  const score = (m, n) => dotProduct(rotaryTurn(Float32Array.from(QUERY), m), rotaryTurn(Float32Array.from(KEY), n));
  // The score depends only on the distance, so one curve is enough for all positions.
  const curve = Array.from({ length: 2 * FAR + 1 }, (_, i) => [i / 2, score(i / 2, 0)]);
  let walking = false;
  let plot = null;
  let dirty = true;

  function arrow(c, [x, y], [dx, dy], color) {
    const [tx, ty] = [x + dx, y - dy];
    const angle = Math.atan2(ty - y, tx - x);
    c.strokeStyle = c.fillStyle = color;
    c.lineWidth = 3;
    c.beginPath();
    c.moveTo(x, y);
    c.lineTo(tx - 7 * Math.cos(angle), ty - 7 * Math.sin(angle));
    c.stroke();
    c.beginPath();
    c.moveTo(tx, ty);
    for (const side of [0.4, -0.4]) c.lineTo(tx - 12 * Math.cos(angle + side), ty - 12 * Math.sin(angle + side));
    c.fill();
  }

  function draw() {
    const { context: c, width, height } = view;
    view.clear();
    const n = position.value;
    const m = n + distance.value;
    const [q, k] = [rotaryTurn(Float32Array.from(QUERY), m), rotaryTurn(Float32Array.from(KEY), n)];
    const step = width / PAIRS;
    const radius = Math.min(step * 0.42, height * 0.2, 86);
    const y = 34 + radius;
    const parts = [];
    for (let i = 0; i < PAIRS; i++) {
      const x = (i + 0.5) * step;
      c.beginPath();
      c.arc(x, y, radius, 0, 7);
      c.fillStyle = fade(colors.shape, 0.35);
      c.fill();
      c.strokeStyle = colors.line;
      c.lineWidth = 1;
      c.stroke();
      const [qa, ka] = [[q[2 * i], q[2 * i + 1]], [k[2 * i], k[2 * i + 1]]];
      const scale = radius / 1.15;
      // The angle between the two arrows, the only thing that the score sees.
      const [a, b] = [Math.atan2(qa[1], qa[0]), Math.atan2(ka[1], ka[0])];
      const turn = Math.atan2(Math.sin(a - b), Math.cos(a - b));
      c.beginPath();
      c.moveTo(x, y);
      c.arc(x, y, radius * 0.45, -b, -b - turn, turn > 0);
      c.closePath();
      c.fillStyle = fade(colors.s3, 0.35);
      c.fill();
      arrow(c, [x, y], ka.map((v) => v * scale), colors.s2);
      arrow(c, [x, y], qa.map((v) => v * scale), colors.s1);
      write(c, step > 110 ? `Pair ${i + 1}: ${fixed(speeds[i], 3)} per word` : `θ = ${fixed(speeds[i], 3)}`, x, 18, { align: "center", edge: false, color: colors.muted, font: "600 12px system-ui, sans-serif" });
      const part = qa[0] * ka[0] + qa[1] * ka[1];
      parts.push(part);
      write(c, fixed(part), x, y + radius + 18, { align: "center", edge: false });
    }

    const top = y + radius + 58;
    plot = new Plot(view, [44, top, width - 66, height - top - 44], [0, FAR], [-1, 4]);
    plot.axes("Words between key and query", "Score", [0, 10, 20, 30, 40, 50, 60], [-1, 0, 1, 2, 3, 4]);
    plot.curve(curve, colors.s3);
    const now = dotProduct(q, k);
    plot.dot(distance.value, now, colors.s3);

    numbers.set({ key: n, query: m, score: fixed(now), still: fixed(score(0, 0)) });
    show(`score = ${parts.map((p) => fixed(p)).join(" + ").replaceAll("+ −", "− ")} = ${live(fixed(now), "s3")}, and only <var>m</var> − <var>n</var> = ${m} − ${n} = ${live(m - n)} counts`);
  }

  onDrag(canvas, (x, y) => {
    if (!plot || y < plot.top - 12) return false;
    distance.value = Math.round(plot.from(x, y)[0]);
    dirty = true;
    return true;
  });

  let time = 0;
  return {
    redraw,
    frame(dt) {
      if (walking && (time += dt) > 0.08) {
        time = 0;
        position.value = position.value >= LAST ? 0 : position.value + 1;
        dirty = true;
      }
      if (dirty || view.dirty) draw();
      dirty = view.dirty = false;
    },
  };
}
