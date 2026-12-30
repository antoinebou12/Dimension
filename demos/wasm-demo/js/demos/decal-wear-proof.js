// Three checks that the wear comes from the peaks that touch, and a control that fails two of them.

import { sheet } from "../flat.js";
import { count } from "../mesh.js";
import { Pixels } from "../pixels.js";
import { Plot } from "../plot.js";
import { caption, choice, controls, digits, h, legend } from "../ui.js";
import { colors, mix, rgb } from "../view.js";

const LOADS = [1, 2, 4, 8];
const TONES = ["s1", "s2", "s3", "bad"];
/** Peaks along a side of the small and of the large body. */
const [SMALL, LARGE] = [20, 40];
/** Way of one step in millimeters, and how many of them. */
const [STEP, STEPS] = [0.2, 10];
const CLASSES = 20;
/** Archard's coefficient, as in the Rust code. */
const COEFFICIENT = 1e-3;

export function mount(root, { DecalWearProof }) {
  const wear = choice(root, "Where the wear is", [["real", "At the peaks that touch"], ["control", "Control: everywhere the same"]], "real", () => start());
  const maps = h("div", { class: "pair" });
  const plots = h("div", { class: "triple" });
  root.append(maps, plots);
  const picture = (parent, title, label, name) => {
    const cell = h("div", {}, h("h3", {}, title));
    parent.append(cell);
    return sheet(cell, label, name);
  };
  const reached = picture(maps, "What the plate has reached", "Cells that are higher than the lowest place of the plate", "low");
  const lost = picture(maps, "What has lost material", "Cells that have lost something", "low");
  const law = picture(plots, "Lost volume over the way", "Sum over all cells as dots on the lines of Archard's law", "low");
  const areas = picture(plots, "Lost volume over the touching area", "Volume per way as dots on the line that follows the touching area", "low");
  const heights = picture(plots, "Lost depth by height", "Mean lost depth of the cells, from the lowest to the highest", "low");
  legend(root, LOADS.map((load, i) => [TONES[i], `${load} N`]));

  const checks = h("ol", { class: "checks" });
  root.append(checks);
  const lines = Object.fromEntries([
    ["law", "All cells together lose what Archard's law says."],
    ["odd", "No cell loses anything that the plate has not reached."],
    ["area", "The area that touches is load over hardness, for any size of the body."],
  ].map(([name, text]) => {
    const [mark, value] = [h("b"), h("span", { "data-value": name })];
    checks.append(h("li", { "data-check": name }, mark, h("span", {}, text, " ", value)));
    return [name, { mark, value, item: checks.lastChild }];
  }));
  const say = caption(root);
  const row = controls(root);
  const shown = row.select("Load in the pictures", LOADS.map((load) => [String(load), `${load} N`]), "4", () => (dirty = true));
  row.button("Other peaks", () => {
    seed += 1;
    start();
  });

  let seed = 1;
  let bodies = [];
  let sizes = [];
  let points = [];
  let done = 0;
  let dirty = true;

  function start() {
    for (const { body } of bodies) body.free();
    const control = wear.value === "control";
    bodies = LOADS.map((load) => {
      const body = new DecalWearProof(SMALL, seed, load, control);
      return { load, body, area: body.numbers()[2] };
    });
    points = LOADS.map(() => [[0, 0]]);
    // The same load on a body with four times the visible area.
    const large = new DecalWearProof(LARGE, seed + 100, 4, control);
    sizes = [bodies[2].body, large].map((body) => {
      const [, , area, wanted, visible] = body.numbers();
      return { area, wanted, visible };
    });
    large.free();
    done = 0;
    dirty = true;
  }

  function rub() {
    bodies.forEach(({ body }, i) => {
      body.rub(STEP);
      points[i].push([(done + 1) * STEP, body.numbers()[0]]);
    });
    done += 1;
    dirty = true;
  }

  function drawMaps({ body }) {
    const [fresh, worn, side, lowest] = [body.fresh(), body.worn(), body.width, body.lowest];
    const [low, high] = [-1.5, 1.5];
    const gray = (i) => {
      const t = Math.max(0, Math.min(1, (fresh[i] - low) / (high - low)));
      return rgb(mix(mix(colors.shape, "#000000", 0.45), mix(colors.shape, "#ffffff", 0.35), t));
    };
    const strong = rgb(colors.bad);
    const image = new Pixels(side, side);
    for (const [view, marked] of [[reached, (i) => fresh[i] > lowest], [lost, (i) => worn[i] > 0]]) {
      view.clear();
      image.paint((i) => (marked(i) ? strong : gray(i))).fit(view, { margin: 8 });
    }
  }

  function drawLaw() {
    law.clear();
    const way = STEP * STEPS;
    const most = 1.1 * bodies.at(-1).body.numbers()[1] * (done ? STEPS / done : 1);
    // One cubic millimeter is a billion cubic micrometers.
    const plot = new Plot(law, { x: [0, way], y: [0, 1e9 * (most || 1.76e-5)], box: [58, 24, -14, -40] });
    plot.axes({ x: "Way (mm)", y: "Volume (µm³)", formatY: (v) => count(v) });
    bodies.forEach(({ body }, i) => {
      const color = colors[TONES[i]];
      const [, lawNow] = body.numbers();
      const slope = done ? lawNow / (done * STEP) : 0;
      plot.line([[0, 0], [way, 1e9 * slope * way]], color, 1.5);
      for (const [x, volume] of points[i]) plot.dot([x, 1e9 * volume], 4, color);
    });
  }

  /** The first step of each new body: `volume = coefficient · area · way`. */
  function drawAreas() {
    areas.clear();
    const most = 1.12 * Math.max(...bodies.map(({ area }) => area));
    const plot = new Plot(areas, { x: [0, 1e3 * most], y: [0, 1e6 * COEFFICIENT * most], box: [48, 24, -14, -40] });
    plot.axes({ x: "Area that touches (1000 µm²)", y: "Volume per way (µm³ per µm)" });
    plot.line([[0, 0], [1e3 * most, 1e6 * COEFFICIENT * most]], colors.muted, 1.5);
    bodies.forEach(({ area }, i) => {
      if (points[i].length > 1) plot.dot([1e3 * area, (1e6 * points[i][1][1]) / STEP], 5, colors[TONES[i]]);
    });
  }

  function drawHeights() {
    heights.clear();
    const all = bodies.map(({ body }) => Array.from(body.byHeight(CLASSES)));
    const most = Math.max(...all.flat(), 1e-6);
    const plot = new Plot(heights, { x: [0, 100], y: [0, 1.08 * most], box: [58, 24, -14, -40] });
    plot.axes({ x: "Cells from the lowest to the highest (%)", y: "Depth (µm)" });
    all.forEach((depths, i) => plot.line(depths.map((depth, k) => [((k + 0.5) * 100) / CLASSES, depth]), colors[TONES[i]], 2));
  }

  function check(name, right, text) {
    const { mark, value, item } = lines[name];
    mark.textContent = right ? "✓" : "✗";
    item.dataset.right = right ? "yes" : "no";
    value.textContent = text;
  }

  function draw() {
    const chosen = bodies.find(({ load }) => String(load) === shown.value);
    drawMaps(chosen);
    drawLaw();
    drawAreas();
    drawHeights();
    const numbers = bodies.map(({ body }) => body.numbers());
    const error = Math.max(...numbers.map(([sum, wanted]) => (wanted ? Math.abs(sum / wanted - 1) : 0)));
    check("law", error < 1e-6, `Largest difference of the four loads: ${digits(100 * error, 2)} %.`);
    const odd = numbers.reduce((sum, n) => sum + n[7], 0);
    check("odd", odd === 0, `Cells that did it anyway: ${count(odd)} of ${count(LOADS.length * bodies[0].body.width ** 2)}.`);
    const ratios = sizes.map(({ area, wanted }) => area / wanted);
    const near = ratios.every((r) => r > 0.9 && r < 1.3) && Math.abs(ratios[1] / ratios[0] - 1) < 0.15;
    check("area", near, `At 4 N, it is ${digits(ratios[0], 3)} times that on ${digits(sizes[0].visible, 2)} mm² and ${digits(ratios[1], 3)} times on ${digits(sizes[1].visible, 2)} mm².`);
    const [, , , , , worn, touched] = chosen.body.numbers();
    say(wear.value === "real"
      ? `The plate has reached ${digits(100 * touched, 2)} % of the cells, and the same ${digits(100 * worn, 2)} % have lost material. The low cells have lost nothing.`
      : `The control loses the same volume, so the first check cannot tell the difference. But ${digits(100 * worn, 3)} % of its cells wear, and the plate has reached only ${digits(100 * touched, 2)} %.`);
    dirty = false;
  }

  start();
  const calm = matchMedia("(prefers-reduced-motion: reduce)").matches;
  let wait = 0;
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      wait += dt;
      if (done < STEPS && (calm || wait > 0.12)) {
        wait = 0;
        rub();
      }
      const views = [reached, lost, law, areas, heights];
      if (dirty || views.some((view) => view.dirty)) {
        for (const view of views) view.dirty = false;
        draw();
      }
    },
  };
}
