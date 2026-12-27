// Stress and strain of one bar: a line up to the yield stress, then it flows, and a new line back.

import { View, colors, mix } from "../view.js";
import { algorithm, caption, controls, digits, legend, readouts, stage } from "../ui.js";
import { clamp } from "../math.js";

const YOUNG = 70e9;
/** The picture goes to this strain and this stress on both sides. */
const [WIDE, HIGH] = [0.02, 420e6];
/** Strain in a second when the hand follows the slider. */
const SPEED = 0.012;
const percent = (x) => `${(100 * x).toFixed(2)} %`;
const mega = (x) => `${Math.round(x / 1e6)} MPa`;

export function mount(root, { BarLab }) {
  const canvas = stage(root, "A curve of the stress in a metal bar against how much it is stretched, and the bar above it");
  const view = new View(canvas, { flat: true });
  legend(root, [["s1", "Way so far"], ["s2", "Limit of the stress"], ["good", "Length at rest"]]);
  const bar = controls(root);
  const target = bar.slider("Pull it to", { min: -1.5, max: 1.5, step: 0.05, value: 1, format: (v) => `${v} %` }, () => (free = false));
  const limit = bar.slider("Yield stress", { min: 50, max: 300, step: 10, value: 150, format: (v) => `${v} MPa` }, () => restart());
  const harder = bar.slider("Hardening", { min: 0, max: 30, step: 2, value: 8, format: (v) => `${v} GPa` }, () => restart());
  bar.button("Let go", () => (free = true));
  bar.button("New bar", () => restart());
  const numbers = readouts(root, { strain: "Stretched by", stress: "Stress", rest: "At rest at", limit: "It flows at" });
  const say = caption(root);
  const mark = algorithm(root, [
    [0, "stress = E · (strain − strain at rest)", "the elastic part"],
    [0, "*if* stress > limit", "for a push the same with the other sign", "flow"],
    [1, "flow = (stress − limit) / (E + hardening)", "so that both meet", "flow"],
    [1, "strain at rest += flow", "it is longer for ever", "flow"],
    [1, "limit += hardening · flow", "and harder to bend", "flow"],
    [1, "stress −= E · flow", "", "flow"],
  ]);
  let lab, strain, stress, path, free = false, flows;

  function restart() {
    lab?.free();
    lab = new BarLab([YOUNG, 0.33, 2700, 0.001, limit.value * 1e6, harder.value * 1e9]);
    [strain, stress, path, free, flows] = [0, 0, [[0, 0]], false, false];
    view.dirty = true;
  }

  /** The drawing area below the bar, and where a strain and a stress are in it. */
  function frame() {
    const { width, height } = view;
    const [left, right, top, bottom] = [16, width - 16, 78, height - 14];
    return {
      left, right, top, bottom,
      x: (e) => left + ((e + WIDE) / (2 * WIDE)) * (right - left),
      y: (s) => bottom - ((s + HIGH) / (2 * HIGH)) * (bottom - top),
    };
  }

  function line(points, color, width, dash = []) {
    const c = view.context;
    c.beginPath();
    points.forEach(([x, y], i) => (i ? c.lineTo(x, y) : c.moveTo(x, y)));
    c.strokeStyle = color;
    c.lineWidth = width;
    c.lineJoin = "round";
    c.setLineDash(dash);
    c.stroke();
    c.setLineDash([]);
  }

  function draw() {
    const { context: c, width } = view;
    view.clear();
    const { left, right, top, bottom, x, y } = frame();
    c.font = "13px system-ui, sans-serif";
    // The bar, with its change of length drawn 12 times larger.
    const [from, long] = [0.2 * width, 0.5 * width];
    const end = from + long * (1 + 12 * strain);
    const start = from + long;
    const thin = 20 * (1 - 6 * strain);
    c.fillStyle = mix(colors.shape, flows ? colors.s2 : colors.shape, 0.7);
    c.fillRect(from, 34 - thin / 2, end - from, thin);
    c.fillStyle = colors.ink;
    c.fillRect(from - 8, 16, 8, 36);
    line([[start, 14], [start, 54]], colors.muted, 1, [4, 4]);
    const rest = from + long * (1 + 12 * lab.rest);
    line([[rest, 14], [rest, 54]], colors.good, 2);
    if (!free && Math.abs(stress) > 1e6) {
      const push = 26 * (stress / 200e6);
      line([[end, 34], [end + push, 34]], colors.ink, 2.5);
      line([[end + push - 6 * Math.sign(push), 29], [end + push, 34], [end + push - 6 * Math.sign(push), 39]], colors.ink, 2.5);
    }
    // The axes, the limit on both sides, and the way.
    line([[left, y(0)], [right, y(0)]], colors.line, 1);
    line([[x(0), top], [x(0), bottom]], colors.line, 1);
    c.fillStyle = colors["ink-2"];
    c.textAlign = "left";
    c.fillText("Stress", x(0) + 6, top + 10);
    c.textAlign = "right";
    c.fillText("Stretched", right, y(0) - 6);
    c.textAlign = "left";
    c.fillText("Pressed", left, y(0) - 6);
    for (const side of [-1, 1]) line([[left, y(side * lab.limit)], [right, y(side * lab.limit)]], colors.s2, 1.5, [6, 4]);
    line(path.map(([e, s]) => [x(e), y(s)]), colors.s1, 2.5);
    c.beginPath();
    c.arc(x(lab.rest), y(0), 5, 0, 7);
    c.fillStyle = colors.good;
    c.fill();
    c.beginPath();
    c.arc(x(strain), y(stress), 6, 0, 7);
    c.fillStyle = colors.s1;
    c.fill();
    c.strokeStyle = colors.stage;
    c.lineWidth = 2;
    c.stroke();
  }

  restart();
  return {
    redraw: draw,
    frame(dt) {
      const goal = free ? lab.rest : target.value / 100;
      const step = clamp(goal - strain, -SPEED * dt, SPEED * dt);
      const before = lab.rest;
      if (step) {
        strain += step;
        stress = lab.pull(strain);
        path.push([strain, stress]);
        if (path.length > 4000) path.splice(0, 2000);
      }
      flows = lab.rest !== before;
      if (!step && !view.dirty) return;
      view.dirty = false;
      mark(flows ? "flow" : undefined);
      draw();
      numbers.set({ strain: percent(strain), stress: mega(stress), rest: percent(lab.rest), limit: mega(lab.limit) });
      say(flows
        ? "The stress is at the limit, so the metal flows. The green mark, its length at rest, moves along."
        : Math.abs(stress) < 1e6 && Math.abs(lab.rest) > 1e-5
          ? `No force pulls any more, but the bar keeps ${percent(lab.rest)} of the change. Only the elastic part, stress divided by E, has gone back.`
          : `The bar is elastic: the way is a straight line with the slope E = ${digits(YOUNG / 1e9, 2)} GPa, and it goes back along the same line.`);
    },
  };
}
