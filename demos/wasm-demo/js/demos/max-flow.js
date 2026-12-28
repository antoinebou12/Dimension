// Water through a net of pipes, push by push, until the bottleneck is full.

import { colors, fade, mix } from "../view.js";
import { caption, controls, legend, player, readouts } from "../ui.js";
import { pointer, sheet } from "../flat.js";
import { label } from "../plot.js";
import { arrow, place } from "../arrows.js";

const NAMES = ["Source", "A", "B", "C", "D", "E", "F", "Drain"];
const PLACES = [[0.06, 0.5], [0.33, 0.14], [0.3, 0.5], [0.33, 0.86], [0.66, 0.14], [0.7, 0.5], [0.66, 0.86], [0.94, 0.5]];
const PIPES = [[0, 1], [0, 2], [0, 3], [1, 4], [1, 5], [2, 4], [2, 5], [2, 6], [3, 5], [3, 6], [4, 7], [5, 7], [6, 7], [5, 6]];
const WIDTHS = [4, 7, 7, 9, 6, 3, 3, 5, 4, 8, 6, 9, 2, 4];

export function mount(root, { PipeFlow }) {
  const view = sheet(root, "Places with pipes between them. The water in each pipe is blue. Click a pipe to pick it, and change its width with the slider.", "tall");
  const { canvas } = view;
  const steps = player(root, { label: "Push", interval: 1.3, onChange: () => (dirty = true) });
  const say = caption(root);
  const numbers = readouts(root, { total: "Water in a second", most: "The most that fits", cut: "Width of the red pipes" });
  const bar = controls(root);
  const nameOf = ([a, b]) => `${NAMES[a]} to ${NAMES[b]}`;
  const picked = bar.select("Pipe", PIPES.map((pipe, i) => [i, nameOf(pipe)]), 12, () => {
    width.value = widths[picked.value];
    dirty = true;
  });
  const width = bar.slider("Width", { min: 0, max: 12, value: WIDTHS[12] }, (v) => {
    widths[picked.value] = v;
    search();
    steps.go(pushes.length);
  });
  bar.button("Start again", () => {
    widths = [...WIDTHS];
    width.value = widths[picked.value];
    steps.restart();
    search();
  });
  legend(root, [["shape", "Pipe"], ["s1", "Water"], ["s2", "This push"], ["bad", "The bottleneck"]]);
  let widths = [...WIDTHS];
  let pushes = [];
  let near = [];
  let total = 0;
  let dirty = true;

  function search() {
    const flow = new PipeFlow(NAMES.length, Uint32Array.from(PIPES.flat()), Float64Array.from(widths));
    pushes = Array.from({ length: flow.pushes }, (_, i) => Array.from(flow.push(i)));
    near = Array.from(flow.nearSource());
    total = flow.total;
    flow.free();
    steps.setMax(pushes.length);
    dirty = true;
  }

  // On a phone, the ends are smaller, so that the numbers of the short pipes fit.
  const narrow = () => view.width < 480;
  const spots = () => {
    const side = narrow() ? 24 : 34;
    return PLACES.map(([x, y], i) => {
      const column = narrow() && i === 2 ? 0.34 : narrow() && i === 5 ? 0.66 : x;
      return [Math.max(side, Math.min(view.width - side, column * view.width)), 26 + y * (view.height - 52)];
    });
  };
  canvas.addEventListener("pointerdown", (e) => {
    const [x, y] = pointer(view, e);
    const at = spots();
    const far = PIPES.map(([a, b]) => {
      const [dx, dy] = [at[b][0] - at[a][0], at[b][1] - at[a][1]];
      const t = Math.max(0, Math.min(1, ((x - at[a][0]) * dx + (y - at[a][1]) * dy) / (dx * dx + dy * dy)));
      return Math.hypot(x - at[a][0] - t * dx, y - at[a][1] - t * dy);
    });
    const best = far.indexOf(Math.min(...far));
    if (far[best] > 22) return;
    picked.value = best;
    width.value = widths[best];
    dirty = true;
  });

  function draw() {
    const { step } = steps;
    const c = view.context;
    const at = spots();
    const done = step >= pushes.length;
    const amounts = PIPES.map((_, i) => pushes.slice(0, step).reduce((sum, push) => sum + push[i], 0));
    const now = step ? pushes[step - 1] : [];
    const thick = view.width > 560 ? 2.4 : 1.6;
    const inCut = ([a, b]) => done && near[a] && !near[b];
    view.clear();
    PIPES.forEach((pipe, i) => {
      const [a, b] = pipe.map((end) => at[end]);
      const line = (color, size) => {
        c.beginPath();
        c.moveTo(...a);
        c.lineTo(...b);
        c.strokeStyle = color;
        c.lineWidth = size;
        c.lineCap = "butt";
        c.stroke();
      };
      const wide = thick * widths[i];
      if (i === Number(picked.value)) line(colors.ink, wide + 7);
      else if (!done && now[i]) line(colors.s2, wide + 7);
      line(inCut(pipe) ? mix(colors.stage, colors.bad, 0.55) : mix(colors.stage, colors.shape, 0.75), Math.max(1, wide));
      if (amounts[i] > 0) line(inCut(pipe) ? colors.bad : colors.s1, thick * amounts[i]);
    });
    // The numbers are not in the middle, because some pipes cross there.
    PIPES.forEach((pipe, i) => {
      const [a, b] = pipe.map((end) => at[end]);
      const short = narrow() && (i === 1 || i === 11);
      const t = short ? 0.5 : 0.36;
      const [x, y] = [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
      const change = !done && now[i] && !narrow() ? (now[i] > 0 ? ` (+${now[i]})` : ` (−${-now[i]})`) : "";
      const above = short ? (thick * widths[i]) / 2 + 9 : 0;
      label(c, x, y + 4 - above, `${amounts[i]} of ${widths[i]}${change}`, { align: "center", color: !done && now[i] ? colors.s2 : colors.ink, size: 12 });
      arrow(c, [a[0] + (b[0] - a[0]) * 0.7, a[1] + (b[1] - a[1]) * 0.7], [a[0] + (b[0] - a[0]) * 0.76, a[1] + (b[1] - a[1]) * 0.76], { color: fade(colors.ink, 0.75), radius: 0, width: 0.1, head: 15, slim: 0.3 });
    });
    at.forEach((spot, i) => {
      const end = i === 0 || i === NAMES.length - 1;
      const wet = done && near[i];
      const below = end && narrow();
      place(c, spot, below ? "" : NAMES[i], { radius: end && !below ? 26 : 16, fill: wet ? mix(colors.stage, colors.s1, 0.35) : colors.stage });
      if (below) label(c, spot[0], spot[1] + 32, NAMES[i], { align: "center", color: colors.ink, size: 12 });
    });
    const sent = pushes.slice(0, step).reduce((sum, push) => sum + push.reduce((s, v, i) => s + (PIPES[i][0] === 0 ? v : 0), 0), 0);
    const cut = PIPES.reduce((sum, pipe, i) => sum + (near[pipe[0]] && !near[pipe[1]] ? widths[i] : 0), 0);
    numbers.set({ total: sent, most: done ? total : "–", cut: done ? cut : "–" });
    say(describe(done, now));
  }

  function describe(done, now) {
    if (!steps.step && pushes.length) return "Press Play.";
    if (done) return total ? `Nothing more fits. The red pipes are full, and all water has to go through them. Together they are ${total} wide, so nobody can send more. A wider pipe somewhere else does not help.` : "No water gets to the drain.";
    const back = PIPES.filter((_, i) => now[i] < 0);
    const amount = Math.max(...now.map(Math.abs));
    if (back.length) return `This way still has room for ${amount}, because it takes back some water that went from ${nameOf(back[0])}. That water goes another way now. An early mistake is never final.`;
    return `This way still has room for ${amount} more, so that much goes through it.`;
  }

  search();
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      steps.tick(dt);
      if (dirty || view.dirty) draw();
      dirty = view.dirty = false;
    },
  };
}
