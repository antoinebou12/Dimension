// Implicit steps, one part after the other: old states, first guess, Newton's method, new state.

import { View, colors, fade } from "../view.js";
import { caption, choice, controls, digits, h, legend, player, readouts, stage } from "../ui.js";
import { Plot } from "../plot.js";

/** Steps that the player shows, and the temperature at the start. */
const [STEPS, START] = [7, 0.3];
/** Range of the temperatures in units of 1000 K. */
const [LEAST, MOST] = [0.2, 1.1];
/** With changing steps, every second one has this part of the length. */
const SHORT = 0.4;
const kelvin = (t) => `${Math.round(1000 * t)} K`;
const share = (x) => x.toFixed(2).replace("-", "−");

export function mount(root, { FoilLab, foilPath }) {
  const pair = h("div", { class: "pair" });
  root.append(pair);
  const panel = (title, label) => {
    const place = h("div", {}, h("h3", {}, title));
    pair.append(place);
    return new View(stage(place, label, "low"), { flat: true });
  };
  const past = panel("Temperature of the foil", "The temperature over the time, with the old states, the guesses and the new state");
  const equation = panel("What is left of the equation", "The rest of the equation for each temperature at the end of the step. Newton's method goes down along straight lines until nothing is left.");
  legend(root, [["muted", "Exact"], ["s2", "Old states that count"], ["s3", "Guesses"], ["s1", "New state"]]);
  const steps = player(root, { label: "Part", interval: 1.4, onChange: () => show() });
  const say = caption(root);
  const rule = choice(root, "Method", [["bdf2", "BDF2"], ["bdf1", "BDF1 (implicit Euler)"]], "bdf2", () => run());
  const bar = controls(root);
  const length = bar.slider("Length of a step", { min: 10, max: 60, step: 5, value: 45, format: (v) => `${(v / 100).toFixed(2)} s` }, () => run());
  const thick = bar.slider("Thickness of the foil", { min: 1, max: 20, value: 6, format: (v) => `${v} µm` }, () => run());
  const uneven = bar.toggle("Every second step is shorter", false, () => run());
  const numbers = readouts(root, { now: "Share of the last state", before: "Share of the one before", reach: "Reach of the new slope", rest: "Left of the equation" });

  let [states, parts, exact, slope] = [[], [], [], 0];

  function run() {
    states = [[0, START]];
    parts = [];
    const lab = new FoilLab(thick.value, START, rule.value);
    for (let i = 0; i < STEPS; i++) {
      const step = (length.value / 100) * (uneven.checked && i % 2 ? SHORT : 1);
      const [now, before, known, reach, ...guesses] = lab.take(step);
      const temperatures = Float64Array.from({ length: 91 }, (_, k) => LEAST + ((MOST - LEAST) * k) / 90);
      const curve = Array.from(lab.rest(temperatures), (y, k) => [temperatures[k], y]);
      const rests = lab.rest(Float64Array.from(guesses));
      const done = { i, step, now, before, known, reach, guesses, curve, rests };
      parts.push({ ...done, kind: "past" });
      for (let k = 0; k < guesses.length - 1; k++) if (k === 0 || Math.abs(guesses[k] - guesses[k - 1]) > 2e-4) parts.push({ ...done, kind: "guess", k });
      parts.push({ ...done, kind: "done", k: guesses.length - 1 });
      states.push([states[i][0] + step, guesses.at(-1)]);
    }
    lab.free();
    const end = states.at(-1)[0];
    exact = Array.from(foilPath(thick.value, START, "exact", end / 300, 300), (y, k) => [(end * k) / 300, y]);
    steps.setMax(parts.length - 1);
  }

  function show() {
    const part = parts[steps.step];
    const at = part.kind === "past" ? null : part.rests[part.k];
    numbers.set({ now: share(part.now), before: part.before ? share(part.before) : "–", reach: `${part.reach.toFixed(3)} s`, rest: at === null ? "–" : `${(1000 * Math.abs(at)).toFixed(at && Math.abs(at) < 1e-3 ? 3 : 1)} K` });
    say(text(part));
    past.dirty = true;
  }

  function text({ kind, k, i, before, guesses, rests }) {
    if (kind === "past") {
      if (before) return "BDF2 uses the last two states. Their mean, with one negative share, is all that the past has to say. The new slope is still missing.";
      return rule.value === "bdf2" ? "At the start there is only one state, so BDF2 does its first step like BDF1. This small error happens only once." : "BDF1 uses the last state only. It forgets everything before.";
    }
    if (kind === "done") return `The rest is zero, so ${kelvin(guesses[k])} is the new state. Its slope fits to the old states. Now the time moves on.`;
    if (k === 0) return i ? "First guess: go straight on through the last two states. If this were right, nothing would be left of the equation. But something is left." : "First guess: nothing changes. But then something is left of the equation.";
    return `Newton's method goes along the straight line down to zero. The guess is ${kelvin(guesses[k])} now, and the equation is off by ${digits(1000 * Math.abs(rests[k]))} K.`;
  }

  function drawPast(part) {
    past.clear();
    const end = states.at(-1)[0];
    const plot = new Plot(past, { x: [0, end], y: [LEAST, MOST], box: [50, 14, -12, -36] });
    plot.axes({ x: "Seconds", formatY: kelvin });
    const [now, next] = [states[part.i], states[part.i + 1]];
    plot.bar(now[0], next[0], LEAST, MOST, fade(colors.s3, 0.1));
    plot.clip(() => {
      plot.line(exact, colors.muted, 2);
      plot.line(states.slice(0, part.i + 1), fade(colors.s1, 0.5), 2);
      const old = part.before ? states[part.i - 1] : null;
      if (part.kind === "past") {
        // What the past alone says about the new state.
        plot.line([now, [next[0], part.known]], colors.s2, 1.5, [3, 5]);
        plot.dot([next[0], part.known], 5, fade(colors.s2, 0.6));
      } else {
        plot.line([old ?? now, now, [next[0], part.guesses[0]]], colors.s3, 1.5, [5, 5]);
        for (let k = 0; k <= part.k; k++) plot.dot([next[0], part.guesses[k]], k === part.k ? 6 : 4, fade(colors.s3, k === part.k ? 1 : 0.55));
      }
      if (part.kind === "done") {
        plot.line([now, next], colors.s1, 2.5);
        plot.dot(next, 7, colors.s1);
      }
      states.slice(0, part.i).forEach((p) => plot.dot(p, 4, colors.s1));
      if (old) plot.dot(old, 7, colors.s2);
      plot.dot(now, 7, colors.s2);
    });
    past.flush();
  }

  function drawEquation(part) {
    equation.clear();
    const largest = Math.max(...part.curve.map(([, y]) => Math.abs(y)));
    const plot = new Plot(equation, { x: [LEAST, MOST], y: [-largest, largest], box: [58, 14, -12, -36] });
    plot.axes({ x: "Temperature at the end of the step", formatX: kelvin, formatY: kelvin });
    plot.line([[LEAST, 0], [MOST, 0]], colors.muted, 1.5);
    plot.clip(() => {
      plot.line(part.curve, colors.ink, 2.5);
      if (part.kind === "past") return;
      for (let k = 0; k < part.k; k++) {
        plot.line([[part.guesses[k], part.rests[k]], [part.guesses[k + 1], 0]], colors.s3, 2);
        plot.line([[part.guesses[k + 1], 0], [part.guesses[k + 1], part.rests[k + 1]]], fade(colors.s3, 0.6), 1.5, [3, 4]);
      }
      for (let k = 0; k <= part.k; k++) plot.dot([part.guesses[k], part.rests[k]], k === part.k ? 6 : 4, colors.s3);
      if (part.kind === "done") plot.dot([part.guesses[part.k], 0], 7, colors.s1);
    });
    equation.flush();
  }

  function draw() {
    const part = parts[steps.step];
    drawPast(part);
    drawEquation(part);
  }

  run();
  return {
    redraw: draw,
    frame(dt) {
      steps.tick(dt);
      if (!past.dirty && !equation.dirty) return;
      [past.dirty, equation.dirty] = [false, false];
      draw();
    },
  };
}
