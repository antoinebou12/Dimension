// The same entities as objects and as columns: which lines of memory a system loads, and the time.

import { colors, fade, mix } from "../view.js";
import { lineChart } from "../chart.js";
import { caption, controls, digits, h, legend, player, readouts } from "../ui.js";
import { Queue, box, groups, letters, nanoseconds, sheet, setHeight } from "../flat.js";

const LINE = 16; // numbers
const FIELDS = ["place", "turn", "size", "velocity", "mesh", "material", "mass"];
const LAYOUTS = [["objects", "Objects", "One object per entity"], ["columns", "Columns", "One column per field"]];
const POWERS = [8, 10, 12, 14, 16, 18];

export function mount(root, { entityMemory, entityReads, MoveTimer }) {
  const pair = h("div", { class: "pair" });
  root.append(pair);
  const sides = LAYOUTS.map(([id, , title]) => {
    const side = h("div", {}, h("h3", {}, title));
    pair.append(side);
    return { id, view: sheet(side, `${title}: numbers in memory, one line of the cache in each row`, "low") };
  });
  legend(root, [["s1", "Place"], ["s2", "Velocity"], ["shape", "Other fields"], ["ink", "Frame: loaded into the cache"]]);
  const steps = player(root, { label: "Entity", interval: 0.35, onChange: () => (dirty = true) });
  const numbers = readouts(root, { objects: "Lines loaded, objects", columns: "Lines loaded, columns", used: "Of the loaded numbers, needed" });
  const count = controls(root).select("Entities", [["8", "8"], ["16", "16"], ["32", "32"]], "16", () => build());
  const chart = lineChart(root, { title: "Measured on your computer: time to move one entity", x: "Entities, as a power of 2", y: "nanoseconds" });
  const say = caption(root);
  controls(root).button("Measure again", () => measure());
  const queue = new Queue(4);
  let dirty = true;

  function build() {
    const n = Number(count.value);
    for (const side of sides) {
      side.memory = groups(entityMemory(side.id, n), 3);
      side.reads = groups(entityReads(side.id, n), 3);
      side.lines = Math.ceil((Math.max(...side.memory.map(([place]) => place)) + 1) / LINE);
    }
    steps.setMax(n, n);
    dirty = true;
  }

  function measure() {
    say("Measuring …");
    const series = LAYOUTS.map(([, name], i) => ({ name, color: ["s1", "s2"][i], points: [] }));
    const jobs = POWERS.flatMap((power) => LAYOUTS.map(([id], i) => ({ power, id, i })));
    queue.start(jobs.length, (job) => {
      const { power, id, i } = jobs[job];
      const timer = new MoveTimer(id, 2 ** power);
      series[i].points.push([power, nanoseconds((times) => timer.run(times)) / 2 ** power]);
      timer.free();
      chart.update({ series });
      if (job < jobs.length - 1) return;
      const ratio = series[0].points.map(([, y], k) => y / series[1].points[k][1]);
      say(`With ${(2 ** POWERS.at(-1)).toLocaleString("en-US")} entities, the objects take ${digits(ratio.at(-1), 2)} times as long as the columns. With ${2 ** POWERS[0]}, everything fits into the cache, and it is ${digits(ratio[0], 2)} times.`);
    });
  }

  function draw({ view, memory, reads, lines }, step) {
    const c = view.context;
    const cell = Math.min((view.width - 36) / LINE, 34);
    const row = 13;
    setHeight(view, lines * row + 14);
    view.clear();
    const at = (place) => [28 + (place % LINE) * cell, 7 + Math.floor(place / LINE) * row];
    const seen = reads.filter(([, , entity]) => entity < step);
    const read = new Map(seen.map(([place, , entity]) => [place, entity]));
    const loaded = new Set(seen.map(([place]) => Math.floor(place / LINE)));
    for (const [place, field] of memory) {
      const [x, y] = at(place);
      const color = { place: colors.s1, velocity: colors.s2 }[FIELDS[field]] ?? colors.shape;
      const now = read.get(place) === step - 1;
      const shown = read.has(place) ? 0.75 : color === colors.shape ? 0.45 : 0.22;
      box(c, x + 0.5, y + 1, cell - 1, row - 2, { fill: now ? color : mix(colors.stage, color, shown), radius: 2 });
      if (now) box(c, x + 0.5, y + 1, cell - 1, row - 2, { stroke: colors.ink, line: 1.5, radius: 2 });
    }
    for (let line = 0; line < lines; line++) {
      const [x, y] = at(line * LINE);
      if (loaded.has(line)) box(c, x - 1, y, LINE * cell + 2, row, { stroke: fade(colors.ink, 0.8), line: 1.2, radius: 3 });
      if (lines < 40 || line % 2 === 0) letters(c, String(line), 14, y + row / 2, { size: 9.5, weight: 400, color: colors.muted });
    }
    return { loaded: loaded.size, needed: read.size / (loaded.size * LINE) };
  }

  build();
  measure();
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      queue.run();
      steps.tick(dt);
      if (!dirty && !sides.some(({ view }) => view.dirty)) return;
      const [objects, columns] = sides.map((side) => draw(side, steps.step));
      const share = ({ loaded, needed }) => (loaded ? `${Math.round(100 * needed)} %` : "–");
      numbers.set({ objects: objects.loaded, columns: columns.loaded, used: `${share(objects)} and ${share(columns)}` });
      dirty = false;
      for (const { view } of sides) view.dirty = false;
    },
  };
}
