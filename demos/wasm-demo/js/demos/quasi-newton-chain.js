// A chain with 40 unknowns falls into its lowest place: four methods with the same amount of work.

import { View, colors } from "../view.js";
import { groups, strokePath } from "../fields.js";
import { lineChart } from "../chart.js";
import { caption, controls, h, legend, player, stage } from "../ui.js";

const METHODS = [
  { id: "newton", name: "Newton", color: "s2" },
  { id: "bfgs", name: "BFGS", color: "s1" },
  { id: "few", name: "L-BFGS", color: "s3" },
  { id: "downhill", name: "Only downhill", color: "muted" },
];
const UNKNOWNS = 40;
/** Numbers in one evaluation: a height and a slope for each unknown. */
const ONE = UNKNOWNS + 1;
const MOST = 20000;
/** The picture shows the work until here, in evaluations. */
const [WORK, PART] = [480, 8];
/** The height counts as lowest if it is at most this much above the lowest one. */
const LOW = 1e-6;

export function mount(root, { ChainRun }) {
  const view = new View(stage(root, "A chain between two nails, once for each method, after the same amount of work"), { flat: true, target: [0.5, -0.17, 0], fit: [0.56, 0.25] });
  legend(root, METHODS.map(({ name, color }) => [color, name]));
  const say = caption(root);
  const work = player(root, { label: "Work", interval: 0.12, onChange: () => explain() });
  const pairs = controls(root).slider("Steps that L-BFGS remembers", { min: 1, max: 20, value: 5 }, () => change());
  const rows = h("tbody");
  root.append(h("div", { class: "scroll-x" }, h("table", { class: "compare" },
    h("thead", {}, h("tr", {}, ...["", "Steps", "Heights and slopes", "Tables of curvature", "Numbers computed", "Numbers kept"].map((name) => h("th", { scope: "col" }, name)))), rows)));
  const chart = lineChart(root, { title: "Height above the lowest place", x: "Work, in evaluations of height and slope", y: "Height", log: true, height: 250 });

  const runs = new Map();
  let best = 0;

  function change() {
    for (const { id } of METHODS) {
      if (runs.has(id) && id !== "few") continue;
      runs.get(id)?.run.free();
      const run = new ChainRun(id, pairs.value, MOST);
      runs.set(id, { run, stops: groups(run.stops(), 4).map(([height, asked, tables, numbers]) => ({ height, asked, tables, numbers })) });
    }
    best = Math.min(...[...runs.values()].map(({ stops }) => stops.at(-1).height));
    rows.replaceChildren(...METHODS.map(({ id, name, color }) => {
      const { run, stops } = runs.get(id);
      const end = stops.findIndex(({ height }) => height - best < LOW);
      const { asked, tables, numbers } = stops[end < 0 ? stops.length - 1 : end];
      const cells = [end < 0 ? `more than ${MOST}` : end, asked, tables, numbers, run.remembered].map((v) => v.toLocaleString("en"));
      return h("tr", {}, h("th", { scope: "row" }, h("i", { class: "key", style: `background: var(--${color})` }), name),
        ...cells.map((v, i) => h("td", { "data-value": `${id}-${["steps", "asked", "tables", "numbers", "kept"][i]}` }, v)));
    }));
    work.setMax(WORK / PART);
    explain();
  }

  const stopAt = (stops, numbers) => stops.findLastIndex((stop) => stop.numbers <= numbers);

  function explain() {
    view.dirty = true;
    if (runs.size < METHODS.length) return;
    const now = work.step * PART;
    chart.update({
      marker: now,
      series: METHODS.map(({ id, name, color }) => ({
        name, color, quiet: color === "muted",
        points: runs.get(id).stops.filter((stop) => stop.numbers <= WORK * ONE).map((stop) => [stop.numbers / ONE, stop.height - best]).filter(([, v]) => v > 1e-11),
      })),
    });
    const done = METHODS.filter(({ id }) => {
      const { stops } = runs.get(id);
      return stops[Math.max(0, stopAt(stops, now * ONE))].height - best < LOW;
    }).map(({ name }) => name);
    const names = done.length > 1 ? `${done.slice(0, -1).join(", ")} and ${done.at(-1)}` : done[0];
    say(now === 0 ? "All chains start in a straight line between the nails. Each bead has two unknowns, so there are 40 of them."
      : `Each method has computed ${(now * ONE).toLocaleString("en")} numbers. ${done.length ? `${names} ${done.length > 1 ? "have" : "has"} arrived.` : "None of them has arrived yet."}`);
  }

  function draw() {
    view.clear();
    const numbers = work.step * PART * ONE;
    // The slowest one goes to the back, so that the others cover it where they agree.
    [...METHODS].reverse().forEach(({ id, color }, i) => {
      const { run, stops } = runs.get(id);
      const beads = groups(run.beads(Math.max(0, stopAt(stops, numbers))), 2);
      strokePath(view, [[0, 0], ...beads, [1, 0]], colors[color], 3 + (METHODS.length - i) * 0.6, { lift: i });
      beads.forEach((p) => view.dot([...p, 0], 5 - 0.6 * i, colors[color], { ring: false, lift: i }));
    });
    for (const x of [0, 1]) view.dot([x, 0, 0], 7, colors.ink, { lift: 9 });
    view.flush();
  }

  change();
  return {
    redraw: draw,
    frame(dt) {
      work.tick(dt);
      if (view.dirty) draw();
      view.dirty = false;
    },
  };
}
