// A landscape of noise from above, and particles that run along its lines of equal height.

import { View, colors, fade, mix } from "../view.js";
import { groups, strokePieces, table } from "../fields.js";
import { Pixels } from "../pixels.js";
import { split } from "../mesh.js";
import { caption, controls, stage } from "../ui.js";

const LEVELS = Float64Array.from({ length: 13 }, (_, i) => 0.12 * (i - 6));
const SIDE = 96;
const CELLS = 72;
const ARROWS = 16;
const COUNT = 260;
/** Places of the past that a particle draws. */
const TAIL = 26;

export function mount(root, { CurlSwarm, curlSize, curlHeights, curlLines, curlArrows }) {
  const size = curlSize();
  const { left, right } = split(root);
  const view = new View(stage(left, "A landscape from above with lines of equal height, arrows along them and moving particles", "square"), { flat: true, target: [size / 2, size / 2, 0], fit: [size / 2, size / 2] });
  const say = caption(right);
  const row = controls(right);
  const layers = row.slider("Layers", { min: 1, max: 4, value: 1 }, () => (changed = true));
  const move = row.toggle("Let the hills change", false, () => {});
  const arrows = row.toggle("Show the arrows", true, () => {});
  row.button("Other hills", () => {
    seed += 1;
    changed = true;
  });
  let seed = 2;
  let time = 0;
  let changed = true;
  let known = "";
  let pixels = null;
  let lines = [];
  let darts = [];
  const swarm = new CurlSwarm(COUNT, true);
  let tails = [];

  function load() {
    const heights = curlHeights(seed, layers.value, time, SIDE);
    const palette = table(mix(colors.stage, colors.s1, 0.62), mix(colors.stage, colors.s1, 0.2), colors.stage);
    pixels ??= new Pixels(SIDE, SIDE);
    // The first row of the heights is the lowest one, and pictures start at the top.
    pixels.paint((i) => {
      const height = heights[(SIDE - 1 - Math.floor(i / SIDE)) * SIDE + (i % SIDE)];
      const slot = 3 * Math.max(0, Math.min(255, Math.round(255 * (0.5 + 0.62 * height))));
      return [palette[slot], palette[slot + 1], palette[slot + 2]];
    });
    lines = groups(curlLines(seed, layers.value, time, LEVELS, CELLS), 4);
    darts = groups(curlArrows(true, seed, layers.value, time, ARROWS), 4);
    changed = false;
    known = colors.stage;
    say(move.checked
      ? "The hills grow and shrink, so the particles do not stay on one line. But they still never pile up."
      : "Each particle runs around a hill or a valley and comes back to where it started. Where the lines are close, the slope is steep and the flow is fast.");
  }

  function draw() {
    if (changed || known !== colors.stage) load();
    view.clear();
    const [x0, y0] = view.project([0, size, 0]);
    const wide = size * view.scale;
    pixels.draw(view.context, x0, y0, wide, wide, { smooth: true });
    strokePieces(view, lines, fade(colors.ink, 0.3), 1);
    if (arrows.checked)
      for (const [x, y, a, b] of darts) view.arrow([x - 0.1 * a, y - 0.1 * b, 0], [0.2 * a, 0.2 * b, 0], fade(colors.ink, 0.65), 1.3, 1);
    view.push(2, (c) => {
      c.lineWidth = 2;
      c.lineCap = "round";
      c.strokeStyle = colors.s2;
      for (let k = 1; k < tails.length; k++) {
        const [from, to] = [tails[k - 1], tails[k]];
        c.globalAlpha = (k / tails.length) ** 1.5;
        c.beginPath();
        for (let i = 0; i < to.length; i += 2) {
          // No line across the picture when a particle comes back on the other side.
          if (Math.abs(to[i] - from[i]) + Math.abs(to[i + 1] - from[i + 1]) > 1) continue;
          const [p, q] = [view.project([from[i], from[i + 1], 0]), view.project([to[i], to[i + 1], 0])];
          c.moveTo(p[0], p[1]);
          c.lineTo(q[0], q[1]);
        }
        c.stroke();
      }
      c.globalAlpha = 1;
    });
    view.flush();
  }

  tails.push(swarm.places());
  return {
    redraw: () => (changed = true),
    frame(dt) {
      if (move.checked) {
        time += 0.35 * dt;
        changed = true;
      }
      swarm.step(seed, layers.value, time, dt);
      tails.push(swarm.places());
      if (tails.length > TAIL) tails.shift();
      draw();
    },
  };
}
