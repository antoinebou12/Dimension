// Which start leads to which valley, one color for each.

import { View, colors, draggable, mix, rgb } from "../view.js";
import { groups, strokePath } from "../fields.js";
import { Relief } from "../relief.js";
import { Pixels } from "../pixels.js";
import { caption, choice, controls, h, readouts, stage } from "../ui.js";

const METHODS = [["newton", "Newton"], ["safe", "Safe Newton"], ["bfgs", "BFGS"], ["steepest", "Only downhill"]];
const SIZE = 420;
const BUDGET = 9;
const [PEAK, PASS, VALLEY] = [0, 1, 2];
const LOST = 255;

export function mount(root, { NewtonMap, NewtonWalk, landscapePicture }) {
  const method = choice(root, "Method", METHODS, "newton", () => change());
  const split = h("div", { class: "main-side" });
  root.append(split);
  const [left, side] = [h("div"), h("div")];
  split.append(left, side);
  const view = new View(stage(left, "A square of starts. The color of each point shows where the method ends if it starts there.", "square"), { flat: true });
  const relief = new Relief(view, landscapePicture);
  relief.show("four");
  const list = h("tbody");
  side.append(h("table", { class: "compare" },
    h("thead", {}, h("tr", {}, ...["Ends in", "Share"].map((name) => h("th", { scope: "col" }, name)))), list));
  const say = caption(side);
  const row = controls(side);
  const slider = (name, value) => row.slider(name, { min: -5, max: 5, step: 0.02, value, format: (v) => v.toFixed(2).replace("-", "−") }, () => (view.dirty = true));
  const [x, y] = [slider("Start, left to right", 1.6), slider("Start, down to up", -2.3)];
  const out = readouts(side, { jumps: "Jumps on average" });

  const pixels = new Pixels(SIZE, SIZE);
  const area = new Float64Array([-5.2, -5.2, 5.2, 5.2]);
  let map = null;
  let done = false;
  let ends = [];

  function change() {
    map?.free();
    map = new NewtonMap("four", method.value, area, SIZE, SIZE);
    done = false;
    view.dirty = true;
  }

  /** The valleys keep their color for all methods, because it depends on where they are. */
  function look({ place: [a, b], kind }) {
    if (kind === PEAK) return ["Peak", colors.ink];
    if (kind === PASS) return ["Pass", colors.muted];
    if (a > 0) return b > 0 ? ["Valley, top right", colors.s1] : ["Valley, bottom right", colors.s2];
    return b > 0 ? ["Valley, top left", colors.s3] : ["Valley, bottom left", "#b14bb4"];
  }

  function paint() {
    ends = groups(map.ends(), 3).map(([a, b, kind]) => ({ place: [a, b], kind }));
    const looks = ends.map(look);
    const [seen, jumps] = [map.colors(), map.jumps()];
    // A color for each place and number of jumps. Starts that need more jumps are lighter.
    const palette = looks.map(([, color]) => Array.from({ length: 61 }, (_, n) => rgb(mix(color, colors.stage, Math.min(0.8, 0.045 * n)))));
    const [empty, lost] = [rgb(colors.stage), rgb(colors.line)];
    pixels.paint((i) => (i >= seen.length ? empty : seen[i] === LOST ? lost : palette[seen[i]][jumps[i]]));

    const rows = new Map();
    const count = (name, color) => rows.set(name, { color, n: (rows.get(name)?.n ?? 0) + 1 });
    let total = 0;
    for (let i = 0; i < seen.length; i++) {
      total += jumps[i];
      if (seen[i] === LOST) count("Nothing after 60 jumps", colors.line);
      else count(...looks[seen[i]]);
    }
    const order = [...rows].sort((a, b) => b[1].n - a[1].n);
    list.replaceChildren(...order.map(([name, { color, n }]) => h("tr", {},
      h("th", { scope: "row" }, h("i", { class: "key", style: `background: ${color}` }), name),
      h("td", { "data-value": name.startsWith("Valley") ? "valley" : name.split(" ")[0].toLowerCase() }, `${((100 * n) / seen.length).toFixed(1)}%`))));
    out.set({ jumps: (total / seen.length).toFixed(1) });
  }

  function draw() {
    if (!done) paint();
    done = map.jumps().length === SIZE * SIZE;
    view.clear();
    const { scale } = view;
    const at = view.project([area[0], area[3], 0]);
    view.push(-1e4, (c) => pixels.draw(c, at[0], at[1], (area[2] - area[0]) * scale, (area[3] - area[1]) * scale, { smooth: true }));
    const walk = new NewtonWalk("four", method.value, x.value, y.value, 60);
    const visits = groups(walk.visits(), 8);
    walk.free();
    const points = visits.map(([a, b]) => [a, b, 0]);
    strokePath(view, points, colors.stage, 5, { lift: 1 });
    strokePath(view, points, colors.ink, 2, { lift: 2 });
    points.forEach((p) => view.dot(p, 3, colors.ink, { lift: 3 }));
    for (const { place, kind } of ends) {
      view.dot([...place, 0], kind === VALLEY ? 7 : 5, look({ place, kind })[1], { lift: 4 });
    }
    view.dot(points[0], 8, colors.ink, { lift: 5 });
    view.flush();
    const end = visits.at(-1);
    const near = ends.find(({ place: [a, b] }) => Math.hypot(a - end[0], b - end[1]) < 0.02);
    const goal = near && look(near)[0].replace("Valley, ", "the valley at the ").replace("Pass", "a pass").replace("Peak", "the peak");
    say(near ? `From here, ${visits.length - 1} jumps lead to ${goal}.` : "Drag the black dot to another start.");
  }

  draggable(view, () => [{
    at: [x.value, y.value, 0],
    reach: 1e9,
    move: (to) => {
      [x.value, y.value] = relief.inside(to);
    },
  }]);
  change();
  return {
    redraw() {
      done = false;
      view.dirty = true;
    },
    frame() {
      if (!done) {
        const end = performance.now() + BUDGET;
        while (performance.now() < end && !map.run(1000));
        view.dirty = true;
      }
      if (view.dirty) draw();
      view.dirty = false;
    },
  };
}
