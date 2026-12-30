/**
 * Differential equations: coffee with a thermometer, hares and lynxes, a pendulum, an epidemic and a
 * formula of one's own. All methods run in the library (`mathlib/src/ode.rs`, `models.rs`).
 */
import { axes, chart, controls, digits, dot, el, figure, inside, label, line, player, power, whenSeen } from "../figure.js";

const METHODS = [["euler", "Euler", 2], ["heun", "Heun", 4], ["rk4", "Runge-Kutta 4", 1], ["adaptive", "adaptive", 3], ["implicit", "implicit Euler", 5], ["bdf2", "BDF2", 6]];
const FRAMES = 160;
const FINE = 400; // points of the right answer

/** Numbers of hares and lynxes in Canada, fitted to the furs of 1900 to 1920. */
const FURS = [0.55, 0.028, 0.8, 0.024, 34, 6];

export function ode(host, lib) {
  const problem = controls(host).choice("Problem", [["coffee", "Hot coffee"], ["hares", "Hares and lynxes"], ["pendulum", "Pendulum"], ["epidemic", "Epidemic"], ["formula", "Your own formula"]], "hares", setUp);
  const about = el("p", { class: "lab-note" });
  const special = el("div");
  host.append(about, special);

  let task = null; // { lab, end, part, parts, x, y, range, scene }
  let truth = null;
  let paths = {};
  let at = 0;
  const active = new Set(["euler", "rk4"]);
  const bar = controls(host);
  const steps = bar.slider("Steps", { min: 5, max: 2000, value: 60, log: true, format: (v) => String(Math.round(v)) }, solve);
  const tolerance = bar.slider("Allowed error per step", { min: 1e-10, max: 1e-1, step: 0.5, value: 1e-3, log: true, format: (v) => power(v, 1) }, solve);
  controls(host).toggles("Methods", METHODS, active, solve);
  const row = el("div", { class: "lab-row" });
  host.append(row);
  const scene = figure(row, { label: "The problem at the current time", id: "canvas-ode-scene", height: 316, draw: (...all) => truth && task?.scene?.(...all) });
  const plot = chart(row, { label: "The solution over the time, for each method", id: "canvas-ode", height: 290, x: { label: "time" }, y: { label: "" } });
  const play = player(host, { name: "Time", onChange: (step) => {
    at = step / FRAMES;
    scene.redraw();
    if (truth) plot.update(series, { marker: at * task.end });
  } });
  const note = el("p", { class: "lab-note", id: "out-ode", "aria-live": "polite" });
  host.append(note);

  host.append(
    el("h3", {}, "What does accuracy cost?"),
    el("p", {}, "Most of the work is computing the rate of change, so it counts how often a method asks for it. Halving the step of Euler's method halves its error. With Runge-Kutta 4 the error shrinks to a sixteenth."));
  const cost = chart(host, {
    label: "Error at the end over the number of computed rates, for all methods",
    id: "ode-errors",
    height: 280,
    x: { label: "computed rates", log: true, range: [10, 1e5] },
    y: { label: "error at the end", log: true, range: [1e-13, 1e3], format: (v) => power(v, 1), space: 50 },
  });
  let series = [];

  /** Runs a method and copies the path out of the library. Null if the method gave up. */
  function run(method, n, tol = tolerance.value) {
    let path = null;
    try {
      path = task.lab.run(method, task.end, n, tol);
    } catch {
      return null;
    }
    const out = { t: [...path.t], y: Array.from({ length: task.parts }, (_, i) => [...path.y(i)]), calls: path.calls };
    path.free();
    return out;
  }
  /** State of a path at a time, on the straight line between two steps. */
  function state(path, time) {
    let i = path.t.findIndex((t) => t >= time);
    if (i < 0) i = path.t.length - 1;
    if (!i) return path.y.map((part) => part[0]);
    const share = (time - path.t[i - 1]) / (path.t[i] - path.t[i - 1]);
    return path.y.map((part) => part[i - 1] + share * (part[i] - part[i - 1]));
  }

  function solve() {
    if (!task) return;
    tolerance.input.closest("label").hidden = !active.has("adaptive");
    paths = {};
    const failed = [];
    for (const [key, name] of METHODS) {
      if (!active.has(key)) continue;
      const path = run(key, Math.round(steps.value));
      if (path) paths[key] = path;
      else failed.push(name);
    }
    const show = task.show ?? ((y) => y);
    series = [
      { name: "right answer", dash: true, points: truth.t.map((t, i) => [t, show(truth.y[task.part][i])]) },
      ...METHODS.filter(([key]) => paths[key]).map(([key, name, color]) => ({
        name, color,
        points: paths[key].t.map((t, i) => [t, show(paths[key].y[task.part][i])]),
        dots: paths[key].t.length <= 80,
      })),
    ];
    plot.update(series, { x: { label: task.x, range: [0, task.end], format: undefined, ticks: undefined, ...task.axis }, y: { label: task.y, range: task.range, space: 46 }, marker: at * task.end });
    const end = truth.y[task.part].at(-1);
    const list = Object.entries(paths).map(([key, path]) => {
      const off = Math.abs(path.y[task.part].at(-1) - end);
      const name = METHODS.find(([k]) => k === key)[1];
      return `${name}: ${Number.isFinite(off) && off < 1e6 ? `off by ${digits(show(off), 2)}${task.unit && ` ${task.unit}`}` : "the numbers exploded"} (${path.calls} rates)`;
    });
    note.textContent = `At the end: ${list.join(", ") || "no method is switched on"}.` + (failed.length ? ` ${failed.join(" and ")} gave up.` : "");
    scene.redraw();
  }

  function errors() {
    const end = truth.y[task.part].at(-1);
    const size = Math.max(1e-9, ...truth.y[task.part].map(Math.abs));
    const point = (path) => path && [path.calls, Math.max(1e-13, Math.abs(path.y[task.part].at(-1) - end) / size)];
    const lines = METHODS.map(([key, name, color]) => ({
      name, color, dots: true,
      points: (key === "adaptive"
        ? Array.from({ length: 10 }, (_, i) => run(key, 1, 10 ** (-1 - i)))
        : Array.from({ length: 10 }, (_, i) => run(key, 10 * 2 ** i))).map(point).filter((p) => p && Number.isFinite(p[1]) && p[1] < 1e3),
    }));
    cost.update(lines, { y: { label: "error at the end, relative" } });
  }

  function start(next) {
    task?.lab.free();
    task = next;
    const path = task.lab.truth(task.end, FINE);
    truth = { t: [...path.t], y: Array.from({ length: task.parts }, (_, i) => [...path.y(i)]) };
    path.free();
    solve();
    errors();
  }
  function setUp(_, first = false) {
    special.replaceChildren();
    task?.lab.free();
    task = null;
    ({ coffee, hares, pendulum, epidemic, formula })[problem.value](controls(special));
    play.reset(FRAMES + 1, first ? { at: 60 } : { run: true, seconds: 8 });
  }
  /** Colors of the methods that are switched on, each with its state now. */
  const now = (c) => METHODS.filter(([key]) => paths[key]).map(([key, , color]) => ({ color: c.s[color - 1], y: state(paths[key], at * task.end), key }));

  function coffee(bar) {
    about.textContent = "The hotter the coffee is compared with the room, the faster it cools. A thermometer in the cup follows it within seconds, while the coffee cools for more than an hour. Such a mix of quick and slow is called stiff. The quick part is over soon, but it still forces Euler, Heun and Runge-Kutta to take tiny steps, or their numbers explode. The implicit methods ask for the rate at the end of a step instead of its start, so they stay calm with any step.";
    const slow = bar.slider("Thermometer needs", { min: 2, max: 60, step: 1, value: 15, format: (v) => `${Math.round(v)} s` }, change);
    switchOn(["rk4", "implicit"], 60);
    function change() {
      start({
        lab: lib.OdeLab.coffee(90, 20, 1500, slow.value),
        end: 3600, part: 1, parts: 2, x: "time in minutes", axis: { ticks: [0, 600, 1200, 1800, 2400, 3000, 3600], format: (t) => String(t / 60) }, y: "thermometer in °C", unit: "°C", range: [0, 110],
        scene(ctx, width, height, c) {
          const [warm, shown] = state(truth, at * task.end);
          const scale = Math.min(1, height / 320);
          const [x, y] = [width * 0.36, height * 0.52];
          const [w, h] = [120 * scale, 100 * scale];
          // Steam, less of it when the coffee is colder.
          for (let k = -1; k <= 1; k++) {
            ctx.globalAlpha = Math.max(0, (warm - 30) / 110);
            line(ctx, Array.from({ length: 20 }, (_, i) => [x + k * 26 + 7 * Math.sin(i / 3 + at * 60 + k), y - h / 2 - 12 - i * 3]), c.muted, 3);
          }
          ctx.globalAlpha = 0.25 + (0.75 * (warm - 20)) / 70;
          ctx.fillStyle = c.s[1];
          ctx.fillRect(x - w / 2 + 4, y - h / 2 + 14, w - 8, h - 18);
          ctx.globalAlpha = 1;
          line(ctx, [[x - w / 2, y - h / 2], [x - w / 2 + 6, y + h / 2], [x + w / 2 - 6, y + h / 2], [x + w / 2, y - h / 2]], c.text, 4);
          ctx.beginPath();
          ctx.arc(x - w / 2 - 6, y, 20 * scale, 0.5 * Math.PI, 1.5 * Math.PI);
          ctx.lineWidth = 5;
          ctx.strokeStyle = c.text;
          ctx.stroke();
          label(ctx, `coffee ${warm.toFixed(1)} °C`, x, y + h / 2 + 22, c, { align: "center", bold: true });
          // One thermometer for the right answer and for each method.
          const all = [{ color: c.muted, y: [warm, shown] }, ...now(c)];
          const gap = Math.min(34, (width * 0.4) / all.length);
          const [low, high] = [height - 50, 34];
          all.forEach(({ color, y: value }, i) => {
            const px = width * 0.62 + i * gap;
            const level = Math.max(0, Math.min(1, value[1] / 100));
            line(ctx, [[px, low], [px, high]], c.border, 9);
            if (Number.isFinite(value[1])) line(ctx, [[px, low], [px, low + level * (high - low)]], color, 6);
            dot(ctx, px, low + 6, color, 9);
          });
          label(ctx, "thermometers", width * 0.62 - 9, height - 18, c, { size: 12, color: c.muted });
          label(ctx, `${Math.round((at * task.end) / 60)} min`, 14, 18, c, { bold: true });
        },
      });
    }
    change();
  }

  function hares(bar) {
    about.textContent = "Many hares feed many lynxes. Many lynxes leave few hares, then the lynxes starve, and it starts again. Without errors the numbers return to exactly where they began, so the path on the left is a closed loop. Euler's method goes a bit too far in each step and spirals outward.";
    const first = bar.slider("Lynxes at the start", { min: 2, max: 40, step: 1, value: 6, format: (v) => `${Math.round(v)} thousand` }, change);
    switchOn(["euler", "rk4"], 200);
    function change() {
      const [births, hunting, deaths, feeding, start0] = FURS;
      start({
        lab: lib.OdeLab.hares(births, hunting, deaths, feeding, start0, first.value),
        end: 40, part: 0, parts: 2, x: "time in years", y: "hares in thousands", unit: "thousand",
        scene(ctx, width, height, c) {
          const top = truth.y.map((part) => 1.35 * Math.max(...part));
          const area = { left: 52, top: 14, width: width - 66, height: height - 60 };
          const f = axes(ctx, c, area, { range: [0, top[0]], label: "hares in thousands" }, { range: [0, top[1]], label: "lynxes in thousands", space: 38 });
          inside(ctx, area, () => {
            for (const [key, , color] of METHODS) {
              const path = paths[key];
              if (!path) continue;
              const upTo = path.t.findIndex((t) => t > at * task.end);
              line(ctx, path.t.slice(0, upTo < 0 ? undefined : upTo).map((_, i) => [f.px(path.y[0][i]), f.py(path.y[1][i])]), c.s[color - 1], 1.5);
            }
            line(ctx, truth.t.map((_, i) => [f.px(truth.y[0][i]), f.py(truth.y[1][i])]), c.muted, 2, [6, 4]);
            const rest = [f.px(deaths / feeding), f.py(births / hunting)];
            line(ctx, [[rest[0] - 5, rest[1]], [rest[0] + 5, rest[1]]], c.text, 1.5);
            line(ctx, [[rest[0], rest[1] - 5], [rest[0], rest[1] + 5]], c.text, 1.5);
            now(c).forEach(({ color, y }) => dot(ctx, f.px(y[0]), f.py(y[1]), color, 6, c.bg));
          });
        },
      });
    }
    change();
  }

  function pendulum(bar) {
    about.textContent = "A weight on a rod, without friction. For small swings there is a formula, but not for large ones. Without friction, it should reach the same height again each time. Euler's method adds energy in every step, until the pendulum goes over the top. Implicit Euler takes energy away.";
    const angle = bar.slider("Start at", { min: 5, max: 175, step: 1, value: 60, format: (v) => `${Math.round(v)}°` }, change);
    const length = bar.slider("Length", { min: 0.2, max: 3, step: 0.05, value: 1, format: (v) => `${v.toFixed(2)} m` }, change);
    switchOn(["euler", "rk4"], 400);
    const degrees = (y) => (180 * y) / Math.PI;
    function change() {
      const most = Math.round(1.6 * angle.value);
      start({
        lab: lib.OdeLab.pendulum(length.value, angle.value),
        end: 10, part: 0, parts: 2, x: "time in s", y: "angle in degrees", unit: "degrees", show: degrees, range: [-most, most],
        scene(ctx, width, height, c) {
          const [x, y] = [width / 2, height * 0.42];
          const reach = Math.min(width, height) * 0.4;
          const bob = ([swing]) => [x + reach * Math.sin(swing), y + reach * Math.cos(swing)];
          line(ctx, [[x - 40, y], [x + 40, y]], c.border, 5);
          const true0 = bob(state(truth, at * task.end));
          line(ctx, [[x, y], true0], c.muted, 2, [6, 4]);
          dot(ctx, ...true0, c.muted, 14, c.bg);
          for (const { color, y: value } of now(c)) {
            if (!Number.isFinite(value[0])) continue;
            const place = bob(value);
            line(ctx, [[x, y], place], color, 2.5);
            dot(ctx, ...place, color, 10, c.bg);
          }
          label(ctx, `${(at * task.end).toFixed(1)} s`, 14, 18, c, { bold: true });
        },
      });
    }
    change();
  }

  function epidemic(bar) {
    about.textContent = "Everybody is healthy, ill or recovered, and whoever recovered is immune. The more people are immune, the fewer the ill can infect, so the wave ends before everybody was ill. The model leaves out that people differ, change their behavior, and lose their immunity.";
    const spread = bar.slider("One ill person infects", { min: 0.8, max: 8, step: 0.1, value: 2.5, format: (v) => v.toFixed(1) }, change);
    const days = bar.slider("Ill for", { min: 2, max: 20, step: 1, value: 7, format: (v) => `${Math.round(v)} days` }, change);
    switchOn(["euler", "rk4"], 20);
    function change() {
      start({
        lab: lib.OdeLab.epidemic(spread.value, days.value, 0.001),
        end: 200, part: 1, parts: 3, x: "time in days", y: "ill people in %", unit: "%", show: (y) => 100 * y,
        scene(ctx, width, height, c) {
          // 400 people. The order in which they fall ill is mixed up, so that they do not form a front.
          const [wide, high] = [25, 16];
          const cell = Math.min((width - 24) / wide, (height - 60) / high);
          const [left, top] = [(width - wide * cell) / 2, 14];
          const total = wide * high;
          const [healthy, ill] = state(truth, at * task.end);
          const [recovered, sick] = [Math.round((1 - healthy - ill) * total), Math.round(ill * total)];
          for (let k = 0; k < total; k++) {
            const place = (k * 171 + 13) % total;
            const color = k < recovered ? c.s[0] : k < recovered + sick ? c.s[1] : c.border;
            dot(ctx, left + ((place % wide) + 0.5) * cell, top + (Math.floor(place / wide) + 0.5) * cell, color, cell * 0.36);
          }
          const words = [["healthy", healthy, c.muted], ["ill", ill, c.s[1]], ["recovered", 1 - healthy - ill, c.s[0]]];
          words.forEach(([word, share, color], k) => {
            const x = 16 + (k * (width - 24)) / 3;
            dot(ctx, x, height - 24, color, 6);
            label(ctx, `${word} ${Math.round(100 * share)} %`, x + 12, height - 24, c, { size: 12 });
          });
        },
      });
    }
    change();
  }

  function formula(bar) {
    about.textContent = "Type how fast y changes, as a formula with t and y. The small lines show the direction in which every path has to go. A method follows them step by step.";
    const input = bar.text("y′ =", "sin(t) - y/2", change, { size: 20 });
    const first = bar.text("y at the start", "2", change, { size: 5 });
    const end = bar.text("until t =", "12", change, { size: 5 });
    const trouble = el("p", { class: "lab-note problem", role: "alert" });
    special.append(trouble);
    const examples = [["sin(t) - y/2", "driven", 2, 12], ["y*(1 - y/10)", "growth with a limit", 0.5, 10], ["-20*(y - cos(t))", "stiff", 0, 6], ["y^2 - t", "a thin line between two fates", -0.7, 5]];
    controls(special).choice("Examples", examples.map(([text, name]) => [text, name]), examples[0][0], (value) => {
      const [text, , y0, until] = examples.find(([key]) => key === value);
      [input.value, first.value, end.value] = [text, y0, until];
      change();
    });
    switchOn(["euler", "rk4"], 20);
    function change() {
      trouble.textContent = "";
      const [y0, until] = [Number(first.value), Number(end.value)];
      if (!(Number.isFinite(y0) && until > 0 && until < 1e6)) return void (trouble.textContent = "The start needs a number, and the end a positive one.");
      let lab = null;
      try {
        lab = lib.OdeLab.formula(input.value, y0);
        input.removeAttribute("aria-invalid");
      } catch (error) {
        input.setAttribute("aria-invalid", "true");
        return void (trouble.textContent = error.message);
      }
      const before = task;
      try {
        task = null;
        start({ lab, end: until, part: 0, parts: 1, x: "t", y: "y", unit: "", scene: field });
        before?.lab.free();
      } catch (error) {
        lab.free();
        task = before;
        trouble.textContent = `This path cannot be followed to the end: ${error.message || error}.`;
      }
    }
    let direction = null;
    let directionOf = "";
    /** The field of directions, from the rate at each place. */
    function field(ctx, width, height, c) {
      const values = truth.y[0];
      const [low, high] = [Math.min(...values), Math.max(...values)];
      const space = 0.3 * (high - low || 2);
      const area = { left: 52, top: 14, width: width - 66, height: height - 60 };
      const f = axes(ctx, c, area, { range: [0, task.end], label: "t" }, { range: [low - space, high + space], label: "y", space: 38 });
      if (directionOf !== input.value) {
        direction?.free();
        direction = null;
        try {
          direction = lib.OdeLab.formula(input.value, 0);
          directionOf = input.value;
        } catch {
          directionOf = "";
        }
      }
      inside(ctx, area, () => {
        for (let px = area.left + 12; direction && px < area.left + area.width; px += 24) {
          for (let py = area.top + 12; py < area.top + area.height; py += 24) {
            const slope = direction.rate(f.vx(px), Float64Array.of(f.vy(py)))[0];
            const [dx, dy] = [f.px(1) - f.px(0), (f.py(1) - f.py(0)) * slope];
            const long = Math.hypot(dx, dy) || 1;
            if (Number.isFinite(long)) line(ctx, [[px - (7 * dx) / long, py - (7 * dy) / long], [px + (7 * dx) / long, py + (7 * dy) / long]], c.border, 1.5);
          }
        }
        line(ctx, truth.t.map((t, i) => [f.px(t), f.py(values[i])]), c.muted, 2, [6, 4]);
        for (const [key, , color] of METHODS) {
          if (!paths[key]) continue;
          const points = paths[key].t.map((t, i) => [f.px(t), f.py(paths[key].y[0][i])]);
          line(ctx, points, c.s[color - 1], 2);
          if (points.length < 60) points.forEach((p) => dot(ctx, ...p, c.s[color - 1], 3, c.bg));
        }
      });
    }
    change();
  }

  /** Methods and steps that show the point of a problem. */
  function switchOn(keys, n) {
    steps.set(n);
    for (const button of host.querySelectorAll(".lab-toggle")) {
      const [key] = METHODS.find(([, name]) => name === button.textContent);
      if (keys.includes(key) !== active.has(key)) button.click();
    }
  }

  setUp(null, true);
  whenSeen(scene.wrap, () => play.reset(FRAMES + 1, { run: true, seconds: 8 }));
}
