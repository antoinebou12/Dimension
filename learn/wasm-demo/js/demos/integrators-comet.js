// A comet with a long orbit. The solver takes short steps near the sun and long ones far away.

import { View, colors } from "../view.js";
import { controls, digits, h, legend, player, readouts, stage } from "../ui.js";
import { lineChart } from "../chart.js";

/** The orbit of Halley's comet: how stretched it is, and half of its length in astronomical units. */
const STRETCH = 0.9666;
const SIZE = 17.74;
/** One astronomical unit in million kilometers. */
const UNIT = 149.6;
const DAYS = 365.25;

/** Days as hours, days or years. */
function duration(days) {
  if (days < 2) return `${digits(24 * days)} hours`;
  return days < 700 ? `${digits(days)} days` : `${digits(days / DAYS)} years`;
}

function distance(units) {
  const km = 1e6 * UNIT * units;
  return km < 1e6 ? `${digits(km / 1e3)} thousand km` : km < 1e9 ? `${digits(km / 1e6)} million km` : `${digits(km / 1e9)} billion km`;
}

export function mount(root, { CometOrbit }) {
  const whole = new View(stage(root, "The whole orbit of the comet, with a dot for each step", "low"), { flat: true, target: [-16.9, 0, 0], fit: [19.6, 5.4] });
  const row = h("div", { class: "pair", style: "margin-top: 0.75rem" });
  root.append(row);
  const left = h("div", {}, h("h3", {}, "Close to the sun"));
  const right = h("div");
  row.append(left, right);
  const near = new View(stage(left, "The part of the orbit next to the sun", "low"), { flat: true, target: [-0.3, 0, 0], fit: [1.6, 1.9] });
  const chart = lineChart(right, { title: "Length of each step", x: "Years", y: "Days", log: true, height: 220, format: (d) => duration(d) });
  legend(root, [["s1", "Steps that fit (Dormand-Prince)"], ["s2", "Equal steps (Runge-Kutta 4), with the same work"], ["muted", "The true orbit"]]);
  const steps = player(root, { label: "Step", interval: 0.05, onChange: () => (dirty = true) });
  const numbers = readouts(root, {
    count: "Steps", again: "Done again", shortest: "Shortest", longest: "Longest", miss: "After one orbit, off by", equal: "With equal steps, off by",
  });
  const bar = controls(root);
  const tolerance = bar.slider("Allowed error per step", { min: -10, max: -3, value: -7, format: (e) => (10 ** e).toFixed(Math.max(0, -e)) }, () => build());
  const both = bar.toggle("Show equal steps", true, () => (dirty = true));

  let adaptive = [];
  let equal = [];
  let dirty = true;

  const read = (flat) => Array.from({ length: flat.length / 3 }, (_, i) => ({ t: flat[3 * i], at: [flat[3 * i + 1], flat[3 * i + 2], 0] }));
  const oval = Array.from({ length: 721 }, (_, i) => {
    const angle = (i * Math.PI) / 360;
    return [SIZE * (Math.cos(angle) - STRETCH), SIZE * Math.sqrt(1 - STRETCH ** 2) * Math.sin(angle), 0];
  });

  function build() {
    const orbit = new CometOrbit(STRETCH, SIZE, 10 ** tolerance.value);
    adaptive = read(orbit.adaptive());
    equal = read(orbit.equal());
    const [miss, lost] = orbit.misses();
    const lengths = adaptive.slice(1).map((p, i) => [(p.t + adaptive[i].t) / 2, DAYS * (p.t - adaptive[i].t)]);
    // The first step is only a guess, and the last one ends where the orbit ends.
    const own = lengths.slice(1, -1).map((p) => p[1]);
    numbers.set({
      count: adaptive.length - 1, again: orbit.rejected, shortest: duration(Math.min(...own)), longest: duration(Math.max(...own)),
      miss: distance(miss), equal: distance(lost),
    });
    const same = DAYS * equal[1].t;
    chart.update({ series: [
      { name: "Fitting", color: "s1", points: lengths.slice(1, -1) },
      { name: "Equal", color: "s2", points: [[lengths[1][0], same], [lengths.at(-2)[0], same]] },
    ] });
    orbit.free();
    steps.setMax(adaptive.length - 1, adaptive.length - 1);
    dirty = true;
  }

  function draw(view) {
    const now = steps.step;
    const time = adaptive[now].t;
    view.clear();
    view.path(oval, colors.muted, 1, { dash: [3, 4], lift: -3 });
    if (both.checked) {
      const done = equal.filter((p) => p.t <= time + 1e-9);
      view.path(done.map((p) => p.at), colors.s2, 1.2, { lift: -2 });
      done.forEach((p) => view.dot(p.at, 2.5, colors.s2, { ring: false, lift: -1 }));
    }
    view.path(adaptive.slice(0, now + 1).map((p) => p.at), colors.s1, 1.5, { lift: 1 });
    adaptive.slice(0, now + 1).forEach((p) => view.dot(p.at, 3, colors.s1, { ring: false, lift: 2 }));
    view.dot([0, 0, 0], view === near ? 9 : 6, colors.s2, { lift: 3 });
    view.dot(adaptive[now].at, 6, colors.ink, { lift: 5 });
    if (view === whole) view.text([0, 0, 0], "Sun", { dx: 0, dy: -14, align: "center" });
    view.flush();
  }

  build();
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      steps.tick(dt);
      if (!dirty && !whole.dirty && !near.dirty) return;
      draw(whole);
      draw(near);
      // At the end, the line would cover the names of the curves.
      chart.update({ marker: steps.step < adaptive.length - 2 ? Math.max(adaptive[1].t, adaptive[steps.step].t) : null });
      dirty = whole.dirty = near.dirty = false;
    },
  };
}
