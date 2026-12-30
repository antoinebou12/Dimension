// The matrix product of the library with a clock: on one core of the processor, and on the graphics card.

import { caption, controls } from "../../demos/js/ui.js";
import { Curves } from "../speed/curves.js";
import { Series, count, crossing, duration, hasCard } from "../speed/meter.js";
import { COMPUTER, PRODUCTS } from "../speed/recorded.js";

const { sizes: SIZES } = PRODUCTS;
/** The processor gets no larger product if one alone would take longer than this, in milliseconds. */
const PATIENCE = 1500;

export function mount(root) {
  const chart = new Curves(root, {
    title: "Time for the product of two square matrices on the processor and on the graphics card",
    x: [SIZES[0], SIZES.at(-1)], xName: "rows and columns", yName: "time, lower is faster", logY: true,
    format: duration, formatX: (n) => `${count(n)} × ${count(n)}`, ticks: [16, 32, 64, 128, 256, 512, 1024],
  });
  const say = caption(root);
  const series = new Series();
  const again = controls(root).button("Measure again", () => start());
  let processor = [];
  let own = [];
  let card = null;

  function show() {
    // Both curves need the same sizes to have a crossing.
    const both = own.filter(([n]) => processor.some(([m]) => m === n));
    const found = card && both.length ? crossing(processor.filter(([n]) => both.some(([m]) => m === n)), both) : null;
    chart.set([
      { name: "Processor of this computer", color: "s1", points: processor },
      card === false ? { name: "Graphics card of another computer", color: "s3", points: SIZES.map((n, i) => [n, PRODUCTS.card[i]]), dash: true }
        : { name: "Graphics card, with the way there and back", color: "s3", points: own },
    ], found && root.dataset.measured === "all" ? { x: found, text: `from ${size(found)} on` } : null);
    return found;
  }

  const size = (n) => `${Math.round(n / 10) * 10 || Math.round(n)}`;

  function explain(found) {
    const [n, time] = processor.at(-1);
    const until = n < SIZES.at(-1) ? ` The processor stops at ${n} × ${n}, because the next product would take too long to wait for.` : "";
    if (!card) return `This browser has no access to a graphics card, so the dashed curve comes from ${COMPUTER}. The processor is yours.${until}`;
    if (!found) return `On this computer, the card does not win for any size in this picture.${until}`;
    const times = time / own.find(([m]) => m === n)[1];
    const from = found > SIZES[0] ? `On this computer, the card wins from about ${size(found)} × ${size(found)} on.` : "On this computer, the card wins for every size in this picture.";
    return `${from} For ${n} × ${n}, it is ${times < 10 ? times.toFixed(1) : Math.round(times)} times as fast.${until}`;
  }

  async function start() {
    again.disabled = true;
    root.dataset.measured = "";
    [processor, own] = [[], []];
    say("Measuring. The curves appear point by point.");
    card ??= await hasCard();
    root.dataset.card = card ? "yes" : "no";
    show();
    try {
      for (const n of SIZES) {
        const last = processor.at(-1);
        const jobs = [];
        if (!last || (last[0] === SIZES[SIZES.indexOf(n) - 1] && last[1] * (n / last[0]) ** 3 < PATIENCE)) jobs.push(["product", processor]);
        if (card) jobs.push(["productOnCard", own]);
        const done = await series.run(jobs.map(([name]) => [name, n]), ({ median, low, high }, i) => {
          jobs[i][1].push([n, median, low, high]);
          show();
        });
        if (!done) return;
      }
      root.dataset.measured = "all";
      say(explain(show()));
    } catch (error) {
      say(`The measurement stopped: ${error.message}.`);
    }
    again.disabled = false;
  }

  start();
  return { frame: () => chart.frame(), redraw: () => (chart.view.dirty = true) };
}
