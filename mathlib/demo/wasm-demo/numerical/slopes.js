/**
 * Derivatives: the speed of a sprinter from noisy positions, and the best step size for a formula.
 * The slopes come from the library (`mathlib/src/differentiation.rs`).
 */
import { axes, chart, controls, digits, dot, el, figure, inside, line, player, power, whenSeen } from "../figure.js";

const RUN = { top: 10.5, rise: 1.3, end: 10 }; // m/s, s, s
const KINDS = [["forward", "forward", 2], ["central", "central", 4], ["richardson", "Richardson", 1]];

export function slopes(host, lib) {
  sprint(host, lib);
  steps(host, lib);
}

function sprint(host, lib) {
  host.append(
    el("h3", {}, "How fast is the runner?"),
    el("p", {}, "A watch writes down where a sprinter is, but each position is a bit wrong. Speed is the change of the position divided by the time. If two positions are close together, their errors are divided by a small number, and the speed jumps up and down. A line through several neighbors calms it, but too many of them flatten the start."));
  const bar = controls(host);
  const rate = bar.slider("Positions per second", { min: 1, max: 25, step: 1, value: 10, format: (v) => String(Math.round(v)) }, measureAgain);
  const noise = bar.slider("Error of a position", { min: 0, max: 0.5, step: 0.01, value: 0.1, format: (v) => `${Math.round(100 * v)} cm` }, measureAgain);
  const reach = bar.slider("Neighbors on each side", { min: 1, max: 20, step: 1, value: 4, format: (v) => String(Math.round(v)) }, show);
  let seed = 7;
  bar.button("Measure again", () => {
    seed += 1;
    measureAgain();
  }, { icon: "again" });

  const truth = lib.Curve.sprint(RUN.top, RUN.rise);
  let t = null;
  let x = null;
  let at = 0;
  const track = figure(host, {
    label: "The track with the true place of the runner and the measured one",
    id: "canvas-diff-track",
    height: 84,
    draw(ctx, width, height, c) {
      const [left, right] = [16, width - 16];
      const px = (way) => left + (way / 100) * (right - left);
      const middle = height / 2 + 8;
      ctx.fillStyle = c.border;
      ctx.fillRect(left, middle + 10, right - left, 3);
      ctx.fillStyle = c.muted;
      ctx.textAlign = "center";
      for (let way = 0; way <= 100; way += width > 460 ? 20 : 50) ctx.fillText(`${way} m`, Math.max(left + 8, Math.min(right - 14, px(way))), middle + 24);
      if (!t) return;
      const now = (at / 100) * RUN.end;
      const last = Math.min(t.length - 1, Math.floor(now * Math.round(rate.value)));
      for (let i = 0; i <= last; i++) dot(ctx, px(Math.max(0, x[i])), middle, c.s[1], 2);
      const place = [px(truth.value(now)), middle];
      dot(ctx, place[0], place[1] - 16, c.s[0], 5);
      line(ctx, [[place[0], place[1] - 11], [place[0], place[1] + 2]], c.s[0], 4);
      line(ctx, [[place[0] - 5, place[1] + 10], [place[0], place[1] + 1], [place[0] + 6, place[1] + 9]], c.s[0], 3);
    },
  });
  const play = player(host, { name: "Time", onChange: (step) => {
    at = step;
    track.redraw();
    if (t) plot.update(series, { marker: (at / 100) * RUN.end });
  } });
  const plot = chart(host, {
    label: "Speed of the runner over the time: the true one, from two neighbors, and from a line through several",
    id: "canvas-diff",
    height: 290,
    x: { label: "time in s", range: [0, RUN.end] },
    y: { label: "speed in m/s", range: [-2, 16], space: 40 },
  });
  const note = el("p", { class: "lab-note", id: "out-diff", "aria-live": "polite" });
  host.append(note);
  let series = [];

  function measureAgain() {
    const n = Math.round(rate.value) * RUN.end + 1;
    const errors = lib.normalErrors(n, noise.value, seed);
    t = Float64Array.from({ length: n }, (_, i) => i / Math.round(rate.value));
    x = Float64Array.from(t, (time, i) => truth.value(time) + errors[i]);
    show();
  }
  function show() {
    if (!t) return measureAgain();
    const points = (values) => [...t].map((time, i) => [time, values[i]]);
    const near = lib.fittedSlopes(t, x, 1);
    const calm = lib.fittedSlopes(t, x, Math.round(reach.value));
    const off = (values) => Math.sqrt([...t].reduce((sum, time, i) => sum + (values[i] - truth.slope(time)) ** 2, 0) / t.length);
    series = [
      { name: "from the two neighbors", color: 2, points: points(near) },
      { name: `line through ${2 * Math.round(reach.value) + 1} positions`, color: 1, points: points(calm) },
      { name: "true speed", dash: true, points: points([...t].map((time) => truth.slope(time))) },
    ];
    plot.update(series);
    note.textContent = `The speed is off by ${digits(off(near), 2)} m/s on average with the two neighbors, and by ${digits(off(calm), 2)} m/s with the line.`;
    track.redraw();
  }
  measureAgain();
  play.reset(101, { at: 45 });
  whenSeen(track.wrap, () => play.reset(101, { run: true, seconds: 8 }));
  host.append(el("p", { class: "lab-note quiet" }, "Each error here is random and does not depend on the one before. The errors of a real satellite receiver change slowly, so its speed looks better than here."));
}

function steps(host, lib) {
  host.append(
    el("h3", {}, "The best step size"),
    el("p", {}, "For a formula there is no noise, but rounding does the same. The slope of the line through two points gets better when they move together (the ", el("dfn", {}, "truncation error"), " shrinks), until their values agree in almost all digits. Then only the rounding error is left, and it is divided by a tiny h."));
  const bar = controls(host);
  const input = bar.text("f(x) =", "sin(x)", change, { size: 18 });
  const x = bar.text("at x =", "1", change, { size: 5 });
  const h = bar.slider("h", { min: 1e-15, max: 1, step: 0.25, value: 1, log: true, format: (v) => power(v, 1) }, show);
  const kind = bar.choice("Difference", KINDS, "central", show);
  const trouble = el("p", { class: "lab-note problem", role: "alert" });
  const row = el("div", { class: "lab-row" });
  host.append(trouble, row);
  let curve = lib.Curve.formula("sin(x)");
  let place = 1;

  const picture = figure(row, {
    label: "The curve, its tangent and the line through the two points",
    id: "canvas-diff-line",
    height: 300,
    draw(ctx, width, height, c) {
      const area = { left: 52, top: 14, width: width - 66, height: height - 44 };
      const [from, to] = [place - 1.6, place + 1.6];
      const ys = [...curve.samples(from, to, 160)];
      const good = ys.filter(Number.isFinite);
      if (!good.length) return;
      const [low, high] = [Math.min(...good), Math.max(...good)];
      const space = 0.25 * (high - low || 1);
      const f = axes(ctx, c, area, { range: [from, to] }, { range: [low - space, high + space] });
      const [y, slope] = [curve.value(place), curve.difference(kind.value, place, h.value)];
      inside(ctx, area, () => {
        line(ctx, ys.map((v, i) => [f.px(from + ((to - from) * i) / 160), f.py(v)]), c.s[2], 2.5);
        const tangent = (m, color, dash) => line(ctx, [from, to].map((v) => [f.px(v), f.py(y + m * (v - place))]), color, 2, dash);
        tangent(curve.slope(place), c.muted, [6, 5]);
        const color = c.s[KINDS.find(([key]) => key === kind.value)[2] - 1];
        tangent(slope, color);
        const used = { forward: [0, 1], central: [-1, 1], richardson: [-1, -0.5, 0.5, 1] }[kind.value];
        used.forEach((k) => dot(ctx, f.px(place + k * h.value), f.py(curve.value(place + k * h.value)), color, 5, c.bg));
      });
    },
  });
  const plot = chart(row, {
    label: "Error of the slope over the step size, for three formulas",
    id: "canvas-diff-vcurve",
    height: 266,
    x: { label: "step size h", log: true, range: [1e-15, 1], format: (v) => power(v, 1), ticks: [1e-15, 1e-12, 1e-9, 1e-6, 1e-3, 1] },
    y: { label: "error of the slope", log: true, range: [1e-17, 10], format: (v) => power(v, 1), space: 48 },
  });
  const note = el("p", { class: "lab-note", id: "out-diff-step", "aria-live": "polite" });
  host.append(note);
  let lines = [];

  function change() {
    trouble.textContent = "";
    const next = Number(x.value);
    if (x.value.trim() === "" || !Number.isFinite(next)) return void (trouble.textContent = "x needs to be a number.");
    try {
      const formula = lib.Curve.formula(input.value);
      curve.free();
      curve = formula;
      input.removeAttribute("aria-invalid");
    } catch (error) {
      input.setAttribute("aria-invalid", "true");
      return void (trouble.textContent = error.message);
    }
    place = next;
    if (!Number.isFinite(curve.slope(place))) trouble.textContent = "The formula has no slope at this place.";
    compute();
  }
  function compute() {
    const sizes = Array.from({ length: 61 }, (_, i) => 10 ** (-i / 4));
    const exact = curve.slope(place);
    lines = KINDS.map(([key, name, color]) => ({
      name, color,
      points: sizes.map((size) => [size, Math.max(1e-17, Math.abs(curve.difference(key, place, size) - exact))]),
    }));
    show();
  }
  function show() {
    plot.update(lines, { marker: h.value });
    picture.redraw();
    const [name, slope, exact] = [KINDS.find(([key]) => key === kind.value)[1], curve.difference(kind.value, place, h.value), curve.slope(place)];
    const best = lines.find((l) => l.name === name)?.points.reduce((a, b) => (b[1] < a[1] ? b : a));
    note.textContent = `With h = ${power(h.value, 1)}, the ${name} difference gives ${digits(slope, 8)}. The right slope is ${digits(exact, 8)}, so the error is ${power(Math.abs(slope - exact))}.` +
      (best ? ` Its best step here is about ${power(best[0], 1)}.` : "");
  }
  compute();
}
