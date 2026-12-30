/**
 * Roots of f(x) = 0 for a planet, a basketball throw and a formula of one's own. The four methods and
 * the functions run in the library (`mathlib/src/rootfinding.rs`, `models.rs`, `formula.rs`).
 */
import { axes, chart, controls, digits, dot, el, figure, inside, label, line, player, table, whenSeen } from "../figure.js";

const METHODS = [["bisection", "Bisection", 5], ["secant", "Secant", 4], ["newton", "Newton", 2], ["brent", "Brent", 1]];
const FIELDS = 6; // numbers per step of rootSteps
const TURN = 2 * Math.PI;

const PLANETS = [["0.0167", "Earth"], ["0.2056", "Mercury"], ["0.9671", "Halley's comet"]];

/** From the free throw line to the middle of the basket, and from the hand up to the ring. */
const THROW = { distance: 4.19, rise: 0.95, drag: 0.022, hand: 2.1 };

export function roots(host, lib) {
  const tabs = controls(host);
  const problem = tabs.choice("Problem", [["planet", "Where is the planet?"], ["throw", "Hit the basket"], ["formula", "Your own formula"]], "planet", setUp);
  const about = el("p", { class: "lab-note", id: "roots-about" });
  const special = el("div", { id: "roots-controls" });
  const row = el("div", { class: "lab-row" });
  host.append(about, special, row);

  let curve = null;
  let task = null; // { from, to, a, b, x, y }: the range that is shown, the bracket, names of the axes
  let guess = 0;
  let steps = {}; // the steps of each method, as flat lists
  let truth = NaN;
  let at = 0;

  const scene = figure(row, { label: "The problem that is solved", id: "canvas-roots-scene", height: 300, draw: (...all) => drawScene?.(...all) });
  let drawScene = null;
  const graph = figure(row, { label: "The function, and how the method finds its root", id: "canvas-roots", height: 300, draw: drawGraph });

  const methods = controls(host);
  const method = methods.choice("Method", METHODS, "newton", () => restart(true));
  const start = methods.slider("Newton starts at", { min: 0, max: 1, value: 0.5, format: () => digits(guess) }, () => solve(false));
  const play = player(host, { interval: 0.9, onChange: (step) => {
    at = step;
    graph.redraw();
    tell();
  } });
  const note = el("p", { class: "lab-note", id: "out-roots", "aria-live": "polite" });
  host.append(note);

  host.append(
    el("h3", {}, "How many digits are right?"),
    el("p", {}, "Computing f can be expensive, so it counts how often a method asks for it. Newton's method also needs the slope. If there is no formula for the slope, as for the throw, it costs two more values of f in each step."));
  const plot = chart(host, {
    label: "Correct digits over the number of computed values, for four methods",
    id: "roots-digits",
    height: 270,
    x: { label: "computed values of f and its slope" },
    y: { label: "correct digits", range: [0, 16.5], format: (v) => digits(v, 3) },
  });
  const digitsTable = table(host, { id: "roots-table" });

  const step = (name, k) => {
    const s = steps[name].subarray(k * FIELDS, (k + 1) * FIELDS);
    return { x: s[0], fx: s[1], kind: s[2], from: [s[3], s[4]], calls: s[5] };
  };
  const count = (name) => (steps[name]?.length ?? 0) / FIELDS;
  const right = (x) => Math.max(0, Math.min(16, -Math.log10(Math.max(1e-16, Math.abs(x - truth) / Math.max(1, Math.abs(truth))))));

  // The graph of f with the construction of the current step.
  function drawGraph(ctx, width, height, c) {
    if (!curve || !task) return;
    const area = { left: 58, top: 14, width: width - 72, height: height - 58 };
    const n = 240;
    const ys = curve.samples(task.from, task.to, n);
    const finite = [...ys].filter(Number.isFinite).sort((p, q) => p - q);
    if (!finite.length) return;
    let [lo, hi] = [Math.min(0, finite[Math.floor(0.01 * n)]), Math.max(0, finite[Math.floor(0.99 * finite.length)])];
    const space = 0.12 * (hi - lo || 1);
    [lo, hi] = [lo - space, hi + space];
    const f = axes(ctx, c, area, { range: [task.from, task.to], label: task.x }, { range: [lo, hi], label: task.y, space: 46 });
    inside(ctx, area, () => {
      line(ctx, [[area.left, f.py(0)], [area.left + area.width, f.py(0)]], c.text, 1.2);
      line(ctx, [...ys].map((y, i) => [f.px(task.from + ((task.to - task.from) * i) / n), f.py(y)]), c.s[2], 2.5);
    });
    if (!Number.isFinite(truth)) return;
    const color = c.s[METHODS.find(([key]) => key === method.value)[2] - 1];
    inside(ctx, area, () => {
      const spot = (x) => [f.px(x), f.py(curve.value(x))];
      if (!at) {
        const places = method.value === "newton" ? [guess] : [task.a, task.b];
        places.forEach((x) => dot(ctx, ...spot(x), color, 5, c.bg));
        return;
      }
      const s = step(method.value, at - 1);
      if (method.value === "bisection" || method.value === "brent") {
        ctx.globalAlpha = 0.14;
        ctx.fillStyle = color;
        const [left, right] = [f.px(Math.min(...s.from)), f.px(Math.max(...s.from))];
        ctx.fillRect(left, area.top, Math.max(1, right - left), area.height);
        ctx.globalAlpha = 1;
      }
      if (s.kind === 1 || s.kind === 2) {
        const [p, q] = s.from.map(spot);
        const zero = [f.px(s.x), f.py(0)];
        // Far enough in both directions to show that it is a straight line.
        line(ctx, [p, s.kind === 1 ? q : p, zero], color, 2);
        dot(ctx, ...p, color, 4, c.bg);
        if (s.kind === 1) dot(ctx, ...q, color, 4, c.bg);
        dot(ctx, ...zero, color, 4, c.bg);
      }
      line(ctx, [[f.px(s.x), f.py(0)], spot(s.x)], color, 1.5, [4, 4]);
      dot(ctx, ...spot(s.x), color, 6, c.bg);
    });
  }

  function tell() {
    if (!Number.isFinite(truth)) return;
    if (!at) {
      note.textContent = method.value === "newton" ? `Newton's method starts at ${digits(guess, 4)} and follows the tangent.`
        : `${name()} starts with ${digits(task.a, 4)} and ${digits(task.b, 4)}. f has different signs there, so there is a root in between.`;
      return;
    }
    const s = step(method.value, at - 1);
    const how = ["the middle of the bracket", "the line through two points", "the tangent", "a sideways parabola through three points"][s.kind];
    note.textContent = `Step ${at}: ${how} leads to ${s.x.toPrecision(12)}. f is ${digits(s.fx, 2)} there, and ${words(Math.floor(right(s.x)))} right.`;
  }
  const words = (count) => (count === 1 ? "1 digit is" : `${count} digits are`);
  const name = () => METHODS.find(([key]) => key === method.value)[1];

  /** Runs all methods on the current task. */
  function solve(run) {
    if (!task || !Number.isFinite(task.a)) {
      truth = NaN;
      steps = {};
      play.reset(1);
      plot.update([]);
      digitsTable([], []);
      note.textContent = task?.problem ?? "";
      graph.redraw();
      scene.redraw();
      return;
    }
    guess = task.a + (task.b - task.a) * start.value;
    start.set(start.value);
    truth = curve.root(task.a, task.b);
    for (const [key] of METHODS) steps[key] = curve.rootSteps(key, task.a, task.b, guess, 60);
    plot.update(METHODS.map(([key, text, color]) => ({
      name: text,
      color,
      dots: true,
      points: [[key === "newton" ? 1 : 2, right(key === "newton" ? guess : task.b)], ...Array.from({ length: count(key) }, (_, k) => [step(key, k).calls, right(step(key, k).x)])],
    })), { x: { range: [0, 60], label: "computed values of f and its slope" } });
    const longest = Math.min(12, Math.max(...METHODS.map(([key]) => count(key))));
    digitsTable(["Step", ...METHODS.map(([, text]) => text)], [
      ...Array.from({ length: longest }, (_, k) => [String(k + 1), ...METHODS.map(([key]) => {
        if (k >= count(key)) return "done";
        const d = Math.floor(right(step(key, k).x));
        return [`${d} ${d === 1 ? "digit" : "digits"}`, d >= 15 ? "best" : ""];
      })]),
      ["steps in total", ...METHODS.map(([key]) => String(count(key)))],
    ]);
    restart(run);
    scene.redraw();
  }
  function restart(run) {
    const total = count(method.value) + 1;
    play.reset(total, { run, at: run ? 0 : Math.min(2, total - 1) });
  }

  function setUp() {
    special.replaceChildren();
    curve?.free();
    curve = null;
    row.classList.toggle("one", problem.value === "formula");
    scene.wrap.hidden = problem.value === "formula";
    ({ planet, throw: basket, formula })[problem.value](controls(special));
  }

  function planet(bar) {
    about.textContent = "A planet is fast near the Sun and slow far away. The share of the year that has passed is known. The place on the orbit follows from Kepler's equation E − e·sin E = M, and nobody can solve it for E with a formula. M is the time as an angle, e says how long the ellipse is.";
    let e = 0.2056;
    const which = bar.choice("Orbit of", PLANETS, "0.2056", (value) => {
      e = Number(value);
      shape.set(e);
      change();
    });
    const shape = bar.slider("e", { min: 0, max: 0.98, step: 0.001, value: e, format: (v) => v.toFixed(3) }, (v) => {
      e = v;
      which.set("");
      change();
    });
    const moment = bar.slider("Time", { min: 0.01, max: 0.99, step: 0.01, value: 0.15, format: (v) => `${Math.round(100 * v)} % of a year` }, change);
    drawScene = (ctx, width, height, c) => {
      const flat = Math.sqrt(1 - e * e);
      const size = Math.min((width - 40) / 2, (height - 56) / 2 / Math.max(flat, 0.35));
      const at = ([x, y]) => [width / 2 + (x + e) * size, height / 2 + 6 - y * size];
      const orbit = Array.from({ length: 161 }, (_, i) => at([Math.cos((TURN * i) / 160) - e, flat * Math.sin((TURN * i) / 160)]));
      line(ctx, orbit, c.border, 2);
      // One dot for each of 36 equal parts of the year.
      for (let k = 0; k < 36; k++) dot(ctx, ...at([...lib.orbitPlace(e, (TURN * k) / 36)].slice(1)), c.muted, 2.2);
      const sun = at([0, 0]);
      const [, x, y] = lib.orbitPlace(e, TURN * moment.value);
      line(ctx, [sun, at([x, y])], c.s[0], 1.5, [4, 4]);
      dot(ctx, ...sun, "#f2a900", 9, c.bg);
      dot(ctx, ...at([x, y]), c.s[0], 7, c.bg);
      label(ctx, "36 equal parts of the year", 12, 16, c, { color: c.muted, size: 12 });
    };
    function change() {
      curve?.free();
      const mean = TURN * moment.value;
      curve = lib.Curve.kepler(e, mean);
      task = { from: 0, to: TURN, a: 0, b: TURN, x: "angle E", y: "E − e·sin E − M" };
      solve(false);
    }
    start.set(0.5);
    change();
  }

  function basket(bar) {
    about.textContent = "At which angle does a free throw go through the middle of the ring? The air slows the ball down, so its path has no formula. For one angle, the path is computed in small steps. f is how far above the ring the ball passes, and the methods look for the angle where f is 0.";
    const speed = bar.slider("Speed", { min: 7, max: 9, step: 0.05, value: 7.8, format: (v) => `${v.toFixed(2)} m/s` }, change);
    const kind = bar.choice("Throw", [["low", "flat"], ["high", "high"]], "high", change);
    const air = bar.choice("Air", [["on", "with drag"], ["off", "none"]], "on", change);
    const drag = () => (air.value === "on" ? THROW.drag : 0);
    drawScene = (ctx, width, height, c) => {
      const { distance, rise, hand } = THROW;
      const scale = Math.min((width - 50) / (distance + 1), (height - 30) / 4.6);
      const [x0, y0] = [(width - (distance + 0.6) * scale) / 2, height - 16];
      const at = (x, y) => [x0 + x * scale, y0 - (y + hand) * scale];
      line(ctx, [[0, y0], [width, y0]], c.border, 3);
      line(ctx, [at(distance + 0.6, -hand), at(distance + 0.6, rise + 0.95)], c.muted, 4);
      line(ctx, [at(distance + 0.45, rise + 0.95), at(distance + 0.45, rise - 0.1)], c.text, 4);
      line(ctx, [at(distance - 0.23, rise), at(distance + 0.23, rise)], c.s[1], 5);
      line(ctx, [at(0, -hand), at(0, -0.5)], c.muted, 5);
      line(ctx, [at(0, -0.55), at(0.08, 0)], c.muted, 4);
      dot(ctx, ...at(0, -0.28), c.muted, 0.13 * scale);
      const path = (angle) => {
        const flat = lib.shotPath(speed.value, distance, rise, drag(), angle);
        return Array.from({ length: flat.length / 2 }, (_, i) => at(flat[2 * i], flat[2 * i + 1]));
      };
      const tried = at && Number.isFinite(truth) ? Math.min(count(method.value), 6) : 0;
      ctx.globalAlpha = 0.45;
      for (let k = 0; k < tried; k++) {
        const { x } = step(method.value, k);
        if (x > 0 && x < 89) line(ctx, path(x), c.muted, 1);
      }
      ctx.globalAlpha = 1;
      if (!Number.isFinite(truth)) return;
      const best = path(truth);
      line(ctx, best, c.s[2], 2.5);
      dot(ctx, ...best[Math.round(best.length * 0.45)], c.s[1], 0.12 * scale, c.bg);
      label(ctx, `${truth.toFixed(2)}°`, ...at(0.45, 0.1), c, { bold: true });
    };
    function change() {
      curve?.free();
      curve = lib.Curve.shot(speed.value, THROW.distance, THROW.rise, drag());
      const [from, to] = [20, 75];
      const found = curve.brackets(from, to, to - from);
      const pair = kind.value === "low" ? found.slice(0, 2) : found.slice(-2);
      // The two throws are far apart; a wide bracket shows more of the methods.
      const top = from + [...curve.samples(from, to, to - from)].reduce((best, y, i, all) => (y > all[best] ? i : best), 0);
      const wide = found.length === 4 ? (kind.value === "low" ? [from, top] : [top, found[3] + 5]) : pair;
      task = found.length
        ? { from, to, a: wide[0], b: wide[1], x: "angle in degrees", y: "above the ring in m" }
        : { from, to, a: NaN, x: "angle in degrees", y: "above the ring in m", problem: "This throw is too slow. At no angle does it reach the ring, so f has no root." };
      solve(false);
    }
    start.set(0.35);
    change();
  }

  function formula(bar) {
    about.textContent = "Type a formula with x, for example x^3 - 2x - 5, exp(-x) - x or cos(x) - x. The slope for Newton's method comes from the formula itself: each part of it hands on its value together with its slope.";
    const input = bar.text("f(x) =", "x^3 - 2x - 5", change);
    const from = bar.text("from", "0", change, { size: 5 });
    const to = bar.text("to", "4", change, { size: 5 });
    const problem = el("p", { class: "lab-note problem", role: "alert" });
    special.append(problem);
    const more = controls(special);
    more.choice("Examples", [["x^3 - 2x - 5", "x³ − 2x − 5"], ["cos(x) - x", "cos x − x"], ["exp(-x) - x", "e⁻ˣ − x"], ["x^2 - 2", "√2"], ["atan(x - 1)", "atan(x − 1)"]], "x^3 - 2x - 5", (value) => {
      input.value = value;
      change();
    });
    function change() {
      problem.textContent = "";
      try {
        const next = lib.Curve.formula(input.value);
        curve?.free();
        curve = next;
        input.removeAttribute("aria-invalid");
      } catch (error) {
        input.setAttribute("aria-invalid", "true");
        problem.textContent = error.message;
        return;
      }
      const [a, b] = [Number(from.value), Number(to.value)];
      const good = Number.isFinite(a) && Number.isFinite(b) && a < b;
      if (!good) {
        problem.textContent = "The range needs two numbers, the smaller one first.";
        return;
      }
      const whole = curve.value(a) * curve.value(b) < 0;
      const pair = whole ? [a, b] : [...curve.brackets(a, b, 200).slice(0, 2)];
      task = { from: a, to: b, a: pair[0] ?? NaN, b: pair[1], x: "x", y: "f(x)", problem: "f does not change its sign in this range, so the methods have no place to start." };
      solve(false);
    }
    start.set(0.5);
    change();
  }

  setUp();
  whenSeen(graph.wrap, () => restart(true));
}
