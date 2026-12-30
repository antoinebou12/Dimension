// The processor against a trip to the graphics card with a clock, on the computer of the visitor.

import { caption, choice, controls } from "../../demos/js/ui.js";
import { Curves } from "./curves.js";
import { Series, count, crossing, duration, hasCard } from "./meter.js";
import { COMPUTER, TRIPS } from "./recorded.js";

const { lengths: LENGTHS } = TRIPS;

export function mount(root) {
  const rounds = choice(root, "Additions", [1, 10, 100, 1000].map((n) => [n, n === 1 ? "1 addition" : `${n.toLocaleString("en-US")} additions`]), 100, () => start());
  const chart = new Curves(root, {
    title: "Time of the processor and of a trip to the graphics card over the length of the lists",
    x: [LENGTHS[0], LENGTHS.at(-1)], xName: "numbers in each list", yName: "time, lower is faster", logY: true,
    format: duration, formatX: count,
  });
  const say = caption(root);
  const series = new Series();
  const loops = new Map();
  const trips = new Map();
  let card = null;
  const again = controls(root).button("Measure again", () => {
    loops.clear();
    trips.delete(rounds.value);
    start();
  });

  /** One addition: the faster one of the two loops of the library, for each length that has both. */
  const single = () => LENGTHS.flatMap((n) => {
    const both = ["lanes", "plain"].map((way) => loops.get(`${n} ${way}`)).filter(Boolean);
    return both.length === 2 ? [[n, both.reduce((a, b) => (b.median < a.median ? b : a))]] : [];
  });
  const curve = (list, factor = 1) => list.map(([n, { median, low, high }]) => [n, factor * median, factor * low, factor * high]);

  function show() {
    const processor = curve(single(), rounds.value);
    const own = curve(trips.get(rounds.value) ?? []);
    const other = TRIPS.card[rounds.value].map(([whole], i) => [LENGTHS[i], whole]);
    const found = own.length === LENGTHS.length && processor.length === LENGTHS.length ? crossing(processor, own) : null;
    chart.set([
      { name: "Processor of this computer", color: "s1", points: processor },
      card === false ? { name: "Graphics card of another computer", color: "s3", points: other, dash: true }
        : { name: "Trip to the graphics card", color: "s3", points: own },
    ], found && { x: found, text: `from ${count(Number(found.toPrecision(2)))} on` });
    return { found, processor, own };
  }

  function explain() {
    const { found, processor, own } = show();
    if (!card) return `This browser has no access to a graphics card, so the dashed curve comes from ${COMPUTER}. The processor is yours.`;
    if (found > LENGTHS[0]) return `On this computer, the trip pays off from about ${count(Number(found.toPrecision(2)))} numbers on.`;
    if (found) return "On this computer, the graphics card is faster for every length in this picture.";
    const factor = own.at(-1)[1] / processor.at(-1)[1];
    return `On this computer, the trip does not pay off for any length in this picture. Even with ${count(LENGTHS.at(-1))} numbers it takes ${factor.toFixed(1)} times as long as the processor.`;
  }

  async function start() {
    const key = rounds.value;
    again.disabled = true;
    root.dataset.measured = "";
    say("Measuring. The curves appear point by point.");
    card ??= await hasCard();
    root.dataset.card = card ? "yes" : "no";
    if (key !== rounds.value) return;
    if (card && !trips.has(key)) trips.set(key, []);
    show();
    const jobs = [];
    LENGTHS.forEach((n, i) => {
      for (const way of ["lanes", "plain"]) {
        const name = `${n} ${way}`;
        if (!loops.has(name)) jobs.push([["vector", "add", n, false, way], (result) => loops.set(name, result)]);
      }
      if (card && i >= trips.get(key).length) jobs.push([["trip", n, key], (result) => trips.get(key).push([n, result])]);
    });
    try {
      const done = await series.run(jobs.map(([job]) => job), (result, i) => {
        jobs[i][1](result);
        show();
      });
      if (!done) return;
      say(explain());
      root.dataset.measured = "all";
    } catch (error) {
      say(`The measurement stopped: ${error.message}.`);
    }
    again.disabled = false;
  }

  start();
  return { frame: () => chart.frame(), redraw: () => (chart.view.dirty = true) };
}
