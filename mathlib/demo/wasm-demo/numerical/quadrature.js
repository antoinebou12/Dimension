/**
 * Integration: the work on an air pump, the length of a cable and of an orbit, a measured force curve
 * and a formula of one's own. The rules run in the library (`mathlib/src/quadrature.rs`,
 * `interpolation.rs`, `models.rs`).
 */
import { axes, chart, controls, digits, dot, el, figure, inside, label, line, pointerAt, power, whenSeen } from "../figure.js";

const RULES = [["trapezoid", "Trapezoid", 2], ["simpson", "Simpson", 4], ["gauss", "Gauss", 1], ["adaptive", "Adaptive", 3]];
const TURN = 2 * Math.PI;
/** Air pump of a bicycle: a piston with a diameter of 3 cm, and 50 cm of air. */
const PUMP = { area: Math.PI * 0.015 ** 2, length: 0.5 };

/** Stretching an elastic band: way in cm and force in N, as somebody would read them off a scale. */
const READINGS = [[0, 0], [2, 7], [4, 11], [6, 14], [8, 16.5], [10, 19.5], [12, 24], [14, 32]];

export function quadrature(host, lib) {
  const tabs = controls(host);
  const problem = tabs.choice("Problem", [["pump", "Push an air pump"], ["cable", "Length of a cable"], ["orbit", "Way around an ellipse"], ["measured", "A measured curve"], ["formula", "Your own formula"]], "pump", setUp);
  const about = el("p", { class: "lab-note" });
  const special = el("div");
  host.append(about, special);
  const rules = el("div");
  host.append(rules);

  let task = null; // { curve, a, b, x, y, unit, exact, scene }
  const bar = controls(rules);
  const rule = bar.choice("Rule", RULES, "trapezoid", () => redraw());
  const places = bar.slider("Places", { min: 3, max: 33, step: 2, value: 5, format: (v) => String(Math.round(v)) }, () => redraw());
  const tolerance = bar.slider("Allowed error", { min: 1e-8, max: 1, step: 0.5, value: 1e-2, log: true, format: (v) => power(v, 1) }, () => redraw());
  const row = el("div", { class: "lab-row" });
  rules.append(row);
  const scene = figure(row, { label: "The problem that is solved", id: "canvas-quad-scene", height: 290, draw: (...all) => task?.scene?.(...all) });
  const graph = figure(row, { label: "The curve and the area that the rule adds up", id: "canvas-quad", height: 290, draw: drawGraph });
  const note = el("p", { class: "lab-note", id: "out-quad", "aria-live": "polite" });
  rules.append(note);
  const compare = el("div");
  rules.append(compare);
  compare.append(
    el("h3", {}, "How quickly does the error shrink?"),
    el("p", {}, "Each place costs one computed value, or one measurement. Both axes count in powers of ten, so a rule whose error is divided by 16 when the places double is a steeper line than one whose error is divided by 4."));
  const plot = chart(compare, {
    label: "Error of the integral over the number of places, for four rules",
    id: "quad-errors",
    height: 280,
    x: { label: "computed values", log: true, format: String, ticks: [3, 5, 10, 20, 50, 100, 200, 500], range: [3, 500] },
    y: { label: "error, as a share of the result", log: true, range: [1e-16, 1], format: (v) => power(v, 1) },
  });
  const measured = el("div");
  host.append(measured);

  /** What a rule computes with n places: the value, its places and the pieces with their curves. */
  function apply(kind, n) {
    const { curve, a, b } = task;
    if (kind === "adaptive") {
      const [value, , count, reached, ...ends] = curve.adaptive(a, b, tolerance.value, 5000);
      const pieces = Array.from({ length: ends.length / 2 }, (_, i) => [ends[2 * i], ends[2 * i + 1]]);
      return { value, count, reached, pieces };
    }
    return { value: curve.integral(kind, a, b, n), count: n };
  }

  const parabola = ([x0, y0], [x1, y1], [x2, y2]) => (x) =>
    (y0 * (x - x1) * (x - x2)) / ((x0 - x1) * (x0 - x2)) + (y1 * (x - x0) * (x - x2)) / ((x1 - x0) * (x1 - x2)) + (y2 * (x - x0) * (x - x1)) / ((x2 - x0) * (x2 - x1));

  function drawGraph(ctx, width, height, c) {
    if (!task) return;
    const { curve, a, b } = task;
    const n = Math.round(places.value);
    const ys = [...curve.samples(a, b, 240)].filter(Number.isFinite);
    const [low, high] = [Math.min(0, ...ys), Math.max(0, ...ys)];
    const space = 0.08 * (high - low || 1);
    const area = { left: 62, top: 14, width: width - 76, height: height - 58 };
    const f = axes(ctx, c, area, { range: [a, b], label: task.x }, { range: [low < 0 ? low - space : 0, high + space], label: task.y, space: 50 });
    const at = (x) => [f.px(x), f.py(curve.value(x))];
    const color = c.s[RULES.find(([key]) => key === rule.value)[2] - 1];
    const base = f.py(0);
    const shape = (points) => {
      ctx.beginPath();
      ctx.moveTo(points[0][0], base);
      points.forEach(([x, y]) => ctx.lineTo(x, y));
      ctx.lineTo(points.at(-1)[0], base);
      ctx.closePath();
      ctx.globalAlpha = 0.18;
      ctx.fillStyle = color;
      ctx.fill();
      ctx.globalAlpha = 0.9;
      ctx.lineWidth = 1.5;
      ctx.strokeStyle = color;
      ctx.stroke();
      ctx.globalAlpha = 1;
    };
    /** The parabola through the start, the middle and the end of a piece. */
    const simpson = (from, to) => {
      const three = [from, (from + to) / 2, to].map((x) => [x, curve.value(x)]);
      const p = parabola(...three);
      shape(Array.from({ length: 17 }, (_, i) => from + ((to - from) * i) / 16).map((x) => [f.px(x), f.py(p(x))]));
      return three.map(([x]) => x);
    };
    inside(ctx, area, () => {
      let used = [];
      if (rule.value === "trapezoid") {
        used = Array.from({ length: n }, (_, i) => a + ((b - a) * i) / (n - 1));
        for (let i = 1; i < n; i++) shape([at(used[i - 1]), at(used[i])]);
      } else if (rule.value === "simpson") {
        const step = (b - a) / (n - 1);
        for (let i = 0; i + 2 < n; i += 2) used.push(...simpson(a + i * step, a + (i + 2) * step));
      } else if (rule.value === "gauss") {
        // Each place stands for a bar as wide as its weight.
        const flat = lib.gaussRule(n);
        let left = a;
        for (let i = 0; i < n; i++) {
          const x = a + ((b - a) * (flat[i] + 1)) / 2;
          const wide = ((b - a) * flat[n + i]) / 2;
          shape([[f.px(left), at(x)[1]], [f.px(left + wide), at(x)[1]]]);
          used.push(x);
          left += wide;
        }
      } else {
        for (const [from, to] of apply("adaptive").pieces) used.push(...simpson(from, to));
      }
      line(ctx, Array.from({ length: 241 }, (_, i) => at(a + ((b - a) * i) / 240)), c.text, 2);
      used.forEach((x) => dot(ctx, ...at(x), color, used.length > 60 ? 2.5 : 4, c.bg));
    });
  }

  function redraw() {
    places.input.closest("label").hidden = rule.value === "adaptive";
    tolerance.input.closest("label").hidden = rule.value !== "adaptive";
    if (!task) return;
    const { value, count, reached } = apply(rule.value, Math.round(places.value));
    const off = Math.abs(value - task.exact);
    const name = RULES.find(([key]) => key === rule.value)[1];
    const unit = task.unit && ` ${task.unit}`;
    note.textContent = `${name} with ${count} places: ${digits(value, 7)}${unit}. The right answer is ${digits(task.exact, 7)}${unit}, so the error is ${digits(off, 2)}${unit}.` +
      (reached === 0 ? " It stopped at 5000 places before it was sure." : "");
    graph.redraw();
  }

  function errors() {
    const share = (value) => Math.max(1.2e-16, Math.abs(value - task.exact) / Math.max(1e-300, Math.abs(task.exact)));
    const lists = { trapezoid: [3, 5, 9, 17, 33, 65, 129, 257, 500], simpson: [3, 5, 9, 17, 33, 65, 129, 257, 499], gauss: [3, 4, 5, 6, 8, 10, 13, 17, 24, 33, 50] };
    plot.update(RULES.map(([key, name, color]) => {
      const points = key === "adaptive"
        ? Array.from({ length: 14 }, (_, i) => task.curve.adaptive(task.a, task.b, Math.abs(task.exact) * 10 ** (-1 - i), 500))
          .filter(([, , , reached]) => reached).map(([value, , count]) => [count, share(value)]).filter(([count], i, all) => !i || count !== all[i - 1][0])
        : lists[key].map((n) => [n, share(task.curve.integral(key, task.a, task.b, n))]);
      return { name, color, points, dots: true };
    }));
  }

  /** Takes a new problem. `scene` draws its picture. */
  function solve(next) {
    task?.curve.free();
    task = next;
    row.classList.toggle("one", !task.scene);
    scene.wrap.hidden = !task.scene;
    // Without a formula, the adaptive rule with very many places is the right answer.
    task.exact ??= task.curve.adaptive(task.a, task.b, 1e-13, 200000)[0];
    redraw();
    errors();
    scene.redraw();
  }

  function setUp() {
    special.replaceChildren();
    measured.replaceChildren();
    const own = problem.value === "measured";
    rules.hidden = own;
    if (own) return readings();
    ({ pump, cable, orbit, formula })[problem.value](controls(special));
  }

  function pump(bar) {
    about.textContent = "The outlet of the pump is closed, and the handle is pushed quickly. The further it goes, the harder it gets. Work is force times way, but the force changes on the way. So the way is cut into small pieces, and the work is the area below the curve of the force.";
    const way = bar.slider("Way of the handle", { min: 5, max: 45, step: 1, value: 40, format: (v) => `${Math.round(v)} cm` }, change);
    function change() {
      const b = way.value / 100;
      solve({
        curve: lib.Curve.pump(PUMP.area, PUMP.length),
        a: 0, b,
        x: "way in m", y: "force in N", unit: "J",
        exact: lib.pumpWork(PUMP.area, PUMP.length, b),
        scene(ctx, width, height, c) {
          const force = task.curve.value(b);
          const tall = Math.min(56, height * 0.22);
          const scale = (width - 110) / (2 * PUMP.length);
          const [x0, y0] = [width - 24, height / 2 - 10];
          const left = x0 - PUMP.length * scale;
          const piston = left + b * scale;
          // The same air in less room gets denser.
          ctx.globalAlpha = Math.min(0.9, 0.12 + 0.06 * (PUMP.length / (PUMP.length - b)) ** 1.4);
          ctx.fillStyle = c.s[0];
          ctx.fillRect(piston, y0 - tall / 2, x0 - piston, tall);
          ctx.globalAlpha = 1;
          line(ctx, [[left, y0 - tall / 2], [x0, y0 - tall / 2], [x0, y0 + tall / 2], [left, y0 + tall / 2]], c.text, 4);
          const handle = piston - PUMP.length * scale;
          line(ctx, [[handle, y0], [piston, y0]], c.muted, 6);
          line(ctx, [[piston, y0 - tall / 2 + 4], [piston, y0 + tall / 2 - 4]], c.s[1], 8);
          line(ctx, [[handle, y0 - 26], [handle, y0 + 26]], c.s[1], 8);
          label(ctx, `${digits(force)} N`, handle + 12, y0 - 36, c, { bold: true });
          label(ctx, "handle", handle + 12, y0 + 38, c, { color: c.muted, size: 12 });
          label(ctx, "air", (piston + x0) / 2, y0 + tall / 2 + 20, c, { color: c.muted, size: 12, align: "center" });
        },
      });
    }
    change();
  }

  function cable(bar) {
    about.textContent = "How much cable hangs between two masts? On a short piece of ground dx, the cable is √(1 + slope²)·dx long. The integral adds up all pieces. For this curve there is a formula for the length, so the error of each rule is known.";
    const span = 100;
    const slack = bar.slider("Lowest point below the masts", { min: 5, max: 60, step: 1, value: 40, format: (v) => `${Math.round(v)} m` }, change);
    function change() {
      const tight = lib.cableTightness(span, slack.value);
      solve({
        curve: lib.Curve.cable(span, tight),
        a: -span / 2, b: span / 2,
        x: "distance from the middle in m", y: "cable per meter of ground", unit: "m",
        exact: lib.cableLength(span, tight),
        scene(ctx, width, height, c) {
          const scale = Math.min((width - 60) / span, (height - 70) / 66);
          const ground = height - 24;
          const at = (x, y) => [width / 2 + x * scale, ground - (y + 4) * scale];
          line(ctx, [[0, ground], [width, ground]], c.border, 3);
          for (const x of [-span / 2, span / 2]) line(ctx, [at(x, -4), at(x, slack.value)], c.muted, 5);
          const points = (n) => Array.from({ length: n }, (_, i) => -span / 2 + (span * i) / (n - 1)).map((x) => at(x, lib.cableHeight(span, tight, x)));
          line(ctx, points(121), c.s[0], 3);
          label(ctx, `${digits(task.exact, 5)} m of cable`, width / 2, 20, c, { bold: true, align: "center" });
          label(ctx, `${span} m`, width / 2, height - 10, c, { color: c.muted, size: 12, align: "center" });
        },
      });
    }
    change();
  }

  function orbit(bar) {
    about.textContent = "How long is the way around an ellipse? There is no formula with ordinary functions for it. Watch the trapezoid rule here: over a full turn, its errors cancel out, and it beats all the others.";
    const flat = bar.slider("Height divided by width", { min: 0.1, max: 1, step: 0.01, value: 0.4, format: (v) => v.toFixed(2) }, change);
    function change() {
      solve({
        curve: lib.Curve.ellipse(1, flat.value),
        a: 0, b: TURN,
        x: "angle in radians", y: "way per radian", unit: "half widths",
        scene(ctx, width, height, c) {
          const scale = Math.min((width - 40) / 2, (height - 40) / 2);
          const at = (t) => [width / 2 + Math.cos(t) * scale, height / 2 - flat.value * Math.sin(t) * scale];
          line(ctx, Array.from({ length: 121 }, (_, i) => at((TURN * i) / 120)), c.s[0], 3);
          const n = Math.round(places.value);
          for (let i = 0; i < n - 1; i++) dot(ctx, ...at((TURN * i) / (n - 1)), c.s[1], 4, c.bg);
          label(ctx, digits(task.exact, 6), width / 2, height / 2, c, { bold: true, align: "center" });
          label(ctx, "half widths around", width / 2, height / 2 + 18, c, { color: c.muted, size: 12, align: "center" });
        },
      });
    }
    change();
  }

  function formula(bar) {
    about.textContent = "Type a formula with x. The last example has a narrow peak, where the adaptive rule needs far fewer places than the others.";
    const input = bar.text("f(x) =", "1/(0.001 + (x - 0.3)^2)", change, { size: 26 });
    const from = bar.text("from", "0", change, { size: 5 });
    const to = bar.text("to", "1", change, { size: 5 });
    const trouble = el("p", { class: "lab-note problem", role: "alert" });
    special.append(trouble);
    const examples = [["exp(-x^2/2)", "bell curve", 0, 3], ["sin(x)", "sin x", 0, 3], ["sqrt(x)", "√x", 0, 1], ["1/(0.001 + (x - 0.3)^2)", "narrow peak", 0, 1]];
    controls(special).choice("Examples", examples.map(([text, name]) => [text, name]), examples[3][0], (value) => {
      const [text, , a, b] = examples.find(([key]) => key === value);
      [input.value, from.value, to.value] = [text, a, b];
      change();
    });
    function change() {
      trouble.textContent = "";
      const [a, b] = [Number(from.value), Number(to.value)];
      if (!(Number.isFinite(a) && Number.isFinite(b) && a < b)) return void (trouble.textContent = "The range needs two numbers, the smaller one first.");
      let curve = null;
      try {
        curve = lib.Curve.formula(input.value);
        input.removeAttribute("aria-invalid");
      } catch (error) {
        input.setAttribute("aria-invalid", "true");
        return void (trouble.textContent = error.message);
      }
      if ([...curve.samples(a, b, 200)].some((y) => !Number.isFinite(y))) {
        curve.free();
        return void (trouble.textContent = "The formula has no value everywhere in this range.");
      }
      solve({ curve, a, b, x: "x", y: "f(x)", unit: "" });
    }
    change();
  }

  /** Dragged points with straight lines and with a spline. */
  function readings() {
    about.textContent = "Often there is no formula, only measured points. Here somebody pulled an elastic band and read the force every 2 cm. How much energy is in the band? Drag the points.";
    const x = Float64Array.from(READINGS, ([way]) => way / 100);
    const y = Float64Array.from(READINGS, ([, force]) => force);
    const top = 40;
    let frame = null;
    let held = -1;
    const fig = figure(measured, {
      label: "Measured force over the way, with straight lines and with a spline through the points",
      id: "canvas-quad-measured",
      height: 320,
      className: "draggable",
      caption: "Orange: straight lines between the points. Blue: a spline, a smooth curve through them.",
      draw(ctx, width, height, c) {
        const area = { left: 58, top: 14, width: width - 72, height: height - 58 };
        frame = axes(ctx, c, area, { range: [0, 0.14], label: "way in m" }, { range: [0, top], label: "force in N", space: 42 });
        const many = Float64Array.from({ length: 200 }, (_, i) => (0.14 * i) / 199);
        const curve = [...lib.curveThrough("spline", x, y, many)].map((v, i) => [frame.px(many[i]), frame.py(v)]);
        inside(ctx, area, () => {
          ctx.beginPath();
          ctx.moveTo(frame.px(0), frame.py(0));
          curve.forEach(([px, py]) => ctx.lineTo(px, py));
          ctx.lineTo(frame.px(0.14), frame.py(0));
          ctx.globalAlpha = 0.14;
          ctx.fillStyle = c.s[0];
          ctx.fill();
          ctx.globalAlpha = 1;
          line(ctx, [...x].map((v, i) => [frame.px(v), frame.py(y[i])]), c.s[1], 1.5);
          line(ctx, curve, c.s[0], 2.5);
        });
        x.forEach((v, i) => dot(ctx, frame.px(v), frame.py(y[i]), c.s[0], i === held ? 8 : 6, c.bg));
      },
    });
    const out = el("p", { class: "lab-note", id: "out-quad-measured", "aria-live": "polite" });
    measured.append(out);
    const tell = () => {
      const [straight, smooth] = lib.measuredArea(x, y);
      out.textContent = `Energy in the band: ${digits(straight, 4)} J with straight lines (trapezoids), ${digits(smooth, 4)} J with the spline.`;
      fig.redraw();
    };
    fig.canvas.addEventListener("pointerdown", (event) => {
      const [px, py] = pointerAt(fig.canvas, event);
      const far = [...x].map((v, i) => Math.hypot(frame.px(v) - px, frame.py(y[i]) - py));
      held = far.indexOf(Math.min(...far));
      if (far[held] > 40) held = -1;
      else fig.canvas.setPointerCapture(event.pointerId);
      move(event);
    });
    const move = (event) => {
      if (held < 0) return;
      y[held] = Math.max(0, Math.min(top, frame.vy(pointerAt(fig.canvas, event)[1])));
      tell();
    };
    fig.canvas.addEventListener("pointermove", move);
    fig.canvas.addEventListener("pointerup", () => {
      held = -1;
      fig.redraw();
    });
    tell();
  }

  whenSeen(host, setUp);
}
