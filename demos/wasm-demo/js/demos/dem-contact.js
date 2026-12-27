// Two grains, very large. A hand presses them together and shifts one of them up and down.

import { View, colors, draggable, fade, mix } from "../view.js";
import { caption, controls, digits, h, legend, readouts, stage } from "../ui.js";
import { Plot } from "../plot.js";

/** Meters. The grains have a radius of 1 cm. */
const RADIUS = 0.01;
const MOST = 0.002;
const MM = 1e-3;
/** The sideways spring is drawn this many times larger, and a newton as this many meters. */
const [ZOOM, ARROW] = [6, 0.0012];
/** Shift per second when it moves by itself, and the farthest shift. */
const [PACE, FAR] = [1.2e-3, 1.6e-3];

const mm = (v) => `${Number(v).toFixed(2).replace("-", "−")} mm`;
const newtons = (v) => `${digits(v, 3).replace("-", "−")} N`;

export function mount(root, { DemContact }) {
  const canvas = stage(root, "Two grains that press against each other, with arrows for the two forces on the right one. You can pull the right grain.");
  legend(root, [["s1", "Normal force"], ["s3", "Sideways force and its spring"], ["bad", "Slips"]]);
  const bar = controls(root);
  const overlap = bar.slider("Overlap δ", { min: 0, max: 2, step: 0.01, value: 1, format: mm }, () => go());
  const shift = bar.slider("Shift", { min: -2, max: 2, step: 0.01, value: 0, format: mm }, () => ((plan = []), go()));
  const friction = bar.slider("Friction μ", { min: 0, max: 1, step: 0.05, value: 0.5 }, () => restart());
  bar.button("Push up and back down", () => (plan = [FAR, -FAR, 0]));
  bar.button("Take apart", () => restart());
  const numbers = readouts(root, { state: "The contact", normal: "Normal force N", sideways: "Sideways force", limit: "Most that friction holds, μ · N", slide: "Sideways spring stretched by" });
  const say = caption(root);
  const pair = h("div", { class: "pair" });
  const [one, two] = [h("div"), h("div")];
  pair.append(one, two);
  root.append(pair);
  one.append(h("h3", {}, "Normal force"));
  two.append(h("h3", {}, "Sideways force"));
  const view = new View(canvas, { flat: true, fit: [0.027, 0.0135] });
  const first = new View(stage(one, "Normal force over the overlap, a curve that gets steeper", "low"), { flat: true });
  const second = new View(stage(two, "Sideways force over the shift, a line that ends at the limit of friction", "low"), { flat: true });

  let contact = null;
  let curve = [];
  let trace = [];
  let state = [0, 0, 0, 0];
  /** Overlap and shift until now, in mm. */
  let before = null;
  /** Shifts that it still goes to by itself. */
  let plan = [];

  function restart() {
    contact?.free();
    contact = new DemContact(friction.value);
    curve = contact.curve(MOST, 80);
    trace = [];
    state = [0, 0, 0, 0];
    before = [0, 0];
    plan = [];
    shift.value = 0;
    go();
  }

  function go() {
    const goal = [overlap.value, shift.value];
    const way = goal.map((v, k) => v - before[k]);
    // A slider can jump, but the curve should show what happens on the way. A move of nothing would
    // only say that the contact sticks now.
    const count = Math.ceil(Math.max(...way.map(Math.abs)) / 0.02 - 1e-6);
    for (let i = 1; i <= count; i++) {
      const [deep, far] = way.map((v, k) => (i < count ? before[k] + (v * i) / count : goal[k]));
      const [normal, sideways, slide, slips] = contact.moveTo(deep * MM, far * MM);
      state = [normal, -sideways, slide, slips];
      trace.push([far, state[1]]);
    }
    before = goal;
    trace.splice(0, trace.length - 2000);
    const [normal, , slide, slips] = state;
    const limit = friction.value * normal;
    const name = normal === 0 ? "Open" : slips ? "Slips" : "Sticks";
    numbers.set({ state: name, normal: newtons(normal), sideways: newtons(Math.abs(state[1])), limit: newtons(limit), slide: mm(Math.abs(slide) / MM) });
    say(normal === 0
      ? "The grains do not touch, so there is no force, and the sideways spring is gone."
      : slips
        ? "The spring would pull harder than friction holds. It stays at the limit μ · N, and the surfaces slide."
        : trace.length > 2 && state[1] * shift.value < 0
          ? "It sticks again, but the spring remembers that the surfaces slid. It pulls the other way now, before the grain is back at the start."
          : "It sticks. The spring between the two surfaces holds the grain, and it pulls harder the further you shift it.");
    view.dirty = first.dirty = second.dirty = true;
  }

  /** The right grain. The left one is a mirror of it, so the contact stays in the middle. */
  const place = () => [RADIUS - 0.5 * overlap.value * MM, 0.5 * shift.value * MM, 0];
  draggable(view, () => [{
    at: place(),
    reach: 90,
    move: ([x, y]) => {
      plan = [];
      overlap.value = (2 * (RADIUS - x)) / MM;
      shift.value = (2 * y) / MM;
      go();
    },
  }]);

  function draw() {
    const { context: c, scale } = view;
    const [normal, sideways, slide, slips] = state;
    const [x, y] = place();
    view.clear();
    const at = (px, py) => view.project([px, py, 0]);
    const ball = (px, py) => {
      const [cx, cy] = at(px, py);
      c.beginPath();
      c.arc(cx, cy, RADIUS * scale, 0, 7);
    };
    for (const side of [-1, 1]) {
      ball(side * x, side * y);
      c.fillStyle = colors.shape;
      c.fill();
    }
    // The overlap, where both would be.
    c.save();
    ball(-x, -y);
    c.clip();
    ball(x, y);
    c.fillStyle = mix(colors.shape, colors.ink, 0.35);
    c.fill();
    c.restore();
    for (const side of [-1, 1]) {
      ball(side * x, side * y);
      c.strokeStyle = colors.muted;
      c.lineWidth = 2;
      c.stroke();
    }
    if (normal > 0) {
      const color = slips ? colors.bad : colors.s3;
      // The spring, from a point on the left surface to a point on the right one.
      const [sx, sy] = at(0, 0);
      const length = ZOOM * slide * scale;
      const turns = 9;
      c.beginPath();
      c.moveTo(sx, sy + 0.5 * length);
      for (let i = 1; i < turns; i++) c.lineTo(sx + (i % 2 ? 7 : -7), sy + length * (0.5 - i / turns));
      c.lineTo(sx, sy - 0.5 * length);
      c.strokeStyle = color;
      c.lineWidth = 2.5;
      c.lineJoin = "round";
      c.stroke();
      for (const end of [0.5, -0.5]) {
        c.beginPath();
        c.arc(sx, sy + end * length, 4, 0, 7);
        c.fillStyle = color;
        c.fill();
      }
      view.arrow([x, y, 0], [ARROW * normal, 0, 0], colors.s1, 5);
      view.text([x + ARROW * normal, y, 0], newtons(normal), { dx: 10, dy: 5, color: colors.s1 });
      if (Math.abs(sideways) > 0.02) {
        view.arrow([x, y, 0], [0, -ARROW * sideways, 0], color, 5);
        view.text([x, y - ARROW * sideways, 0], newtons(Math.abs(sideways)), { dx: 12, dy: sideways > 0 ? 14 : -4, color });
      }
    }
    view.dot([x, y, 0], 5, colors.ink);
    view.dot([-x, -y, 0], 5, colors.ink);
    view.flush();
  }

  function drawPlots() {
    const [normal, sideways, , slips] = state;
    first.clear();
    const most = Math.ceil(curve.at(-1));
    const push = new Plot(first, { x: [0, MOST / MM], y: [0, most], box: [40, 14, -14, -40] });
    push.axes({ x: "Overlap in mm", formatY: (v) => `${v} N` });
    push.line(Array.from(curve, (force, i) => [(i / (curve.length - 1)) * (MOST / MM), force]), colors.s1, 3);
    push.dot([overlap.value, normal], 7, colors.s1);

    second.clear();
    const limit = friction.value * normal;
    const top = Math.max(1, Math.ceil(1.2 * limit), ...trace.map((p) => Math.abs(p[1])));
    const pull = new Plot(second, { x: [-2, 2], y: [-top, top], box: [44, 14, -14, -40] });
    pull.axes({ x: "Shift in mm", formatX: (v) => String(v).replace("-", "−"), formatY: (v) => `${digits(v, 2).replace("-", "−")} N` });
    for (const side of [-1, 1]) {
      pull.line([[-2, side * limit], [2, side * limit]], colors.bad, 1.5, [6, 6]);
    }
    pull.label(pull.right - 4, pull.py(limit) - 6, "μ · N", { align: "right", color: colors.bad });
    pull.line(trace, fade(colors.s3, 0.8), 3);
    pull.dot([shift.value, sideways], 7, slips ? colors.bad : colors.s3);
  }

  restart();
  plan = [FAR, 0.6 * FAR];
  return {
    redraw: () => (view.dirty = true),
    frame(dt) {
      if (plan.length && !view.busy) {
        const way = plan[0] - shift.value * MM;
        const step = Math.min(PACE * dt, Math.abs(way));
        // The slider has steps of 0.01 mm.
        shift.value = Math.round((shift.value * MM + Math.sign(way) * Math.max(step, 1e-5)) / 1e-5) / 100;
        if (Math.abs(way) < 1.5e-5) plan.shift();
        go();
      }
      if (view.dirty || first.dirty || second.dirty) {
        draw();
        drawPlots();
      }
      view.dirty = first.dirty = second.dirty = false;
    },
  };
}
