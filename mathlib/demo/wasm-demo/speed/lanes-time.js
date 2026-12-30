// The loops of the library with a clock, over the length of the lists.

import { caption, choice, controls, h } from "../../demos/js/ui.js";
import { Curves } from "./curves.js";
import { Series, count, memory } from "./meter.js";

const WAYS = [
  ["lanes", "Written with lanes", "s1"],
  ["plain", "Plain loop, left to the compiler", "s3"],
  ["one", "One at a time", "s2"],
];
const LONGEST = 2 ** 22;
/** 16 to 4 million, first in large steps, then the lengths in between. */
const LENGTHS = [
  ...Array.from({ length: 10 }, (_, i) => 2 ** (4 + 2 * i)),
  ...Array.from({ length: 9 }, (_, i) => 2 ** (5 + 2 * i)),
];
const JOBS = LENGTHS.flatMap((n) => WAYS.map(([way]) => ({ n, way })));

export function mount(root) {
  const top = h("div", { class: "choices" });
  root.append(top);
  const work = choice(top, "Work", [["add", "Add"], ["scale", "Scale"], ["dot", "Dot product"]], "add", () => start());
  const kind = choice(top, "Kind of numbers", [["f32", "f32"], ["f64", "f64"]], "f32", () => start());
  const chart = new Curves(root, {
    title: "Speed of the loops over the length of the lists",
    x: [LENGTHS[0], LONGEST], xName: "numbers in each list", yName: "billion numbers in a second",
    format: (v) => v.toFixed(2), formatX: count,
  });
  const say = caption(root);
  const series = new Series();
  const known = new Map();
  const key = () => `${work.value} ${kind.value}`;
  const again = controls(root).button("Measure again", () => {
    known.delete(key());
    start();
  });

  function show(found) {
    chart.set(WAYS.map(([way, name, color]) => ({
      name, color,
      points: found.filter((one) => one.way === way).sort((a, b) => a.n - b.n)
        .map(({ n, median, low, high }) => [n, n / median / 1e6, n / high / 1e6, n / low / 1e6]),
    })));
  }

  async function start() {
    const found = known.get(key()) ?? [];
    known.set(key(), found);
    show(found);
    const jobs = JOBS.slice(found.length);
    const ready = () => {
      say(explain(found));
      again.disabled = false;
      root.dataset.measured = "all";
    };
    again.disabled = true;
    root.dataset.measured = "";
    say("Measuring. The curves appear point by point.");
    try {
      const orders = jobs.map(({ n, way }) => ["vector", work.value, n, kind.value === "f64", way]);
      const done = await series.run(orders, (result, i) => {
        found.push({ ...jobs[i], ...result });
        show(found);
      });
      if (done) ready();
    } catch (error) {
      say(`The measurement stopped: ${error.message}.`);
      again.disabled = false;
    }
  }

  start();
  return { frame: () => chart.frame(), redraw: () => (chart.view.dirty = true) };
}

/** What the numbers say, in words. Nothing here is known before the measurement. */
function explain(found) {
  const speed = (way, n) => n / found.find((one) => one.way === way && one.n === n).median / 1e6;
  const times = (way) => speed(way, 1024) / speed("one", 1024);
  const compare = (factor) => (factor > 1.08 ? `${factor.toFixed(1)} times as fast` : factor < 0.92 ? "slower" : "about as fast");
  const alike = compare(times("lanes")) === compare(times("plain")) ? "also " : "";
  const first = `With 1,024 numbers, compared to one at a time, the loop with lanes is ${compare(times("lanes"))}, and the plain loop is ${alike}${compare(times("plain"))}.`;

  const best = found.reduce((x, y) => (speed(y.way, y.n) > speed(x.way, x.n) ? y : x));
  const top = speed(best.way, best.n);
  const after = found.filter((one) => one.way === best.way && one.n > best.n).sort((x, y) => x.n - y.n);
  const slow = after.find((_, i) => after.slice(i).every((one) => speed(one.way, one.n) < 0.6 * top));
  const left = `${Math.round((100 * speed(best.way, LONGEST)) / top)}% of its best speed`;
  const second = slow
    ? `The fastest curve falls: from ${count(slow.n)} numbers on, which take ${memory(slow.bytes)}, it stays below 60% of its best. With ${count(LONGEST)}, it has ${left}.`
    : `With ${count(LONGEST)} numbers, the fastest curve still has ${left}.`;
  return `${first} ${second}`;
}
