// A tsunami on its way from the deep ocean to the beach. It gets slower, shorter and higher.

import { View, colors, fade, mix } from "../view.js";
import { choice, controls, digits, h, legend, readouts, stage } from "../ui.js";
import { Plot } from "../plot.js";

const [CELLS, SIZE] = [1440, 125];
const WIDE = (CELLS * SIZE) / 1000;
const DEEP = 4000;
const GRAVITY = 9.81;
/** Length of the wave in the deep ocean, in meters. */
const WAVE = 40000;
/** Seconds of the ocean for one second here. */
const PACE = 150;
const END = 3000;

/** Height of the ground at a place in kilometers: deep ocean, a slope, a shelf and a beach. */
function floor(x) {
  const line = [[0, -DEEP], [80, -DEEP], [140, -80], [158, -20], [163, 0], [170, 30], [180, 80]];
  const k = Math.max(1, line.findIndex(([end]) => x <= end));
  const [[a, y], [b, z]] = [line[k - 1], line[k]];
  return y + ((z - y) * (x - a)) / (b - a);
}

export function mount(root, { ShallowLab }) {
  const where = choice(root, "Look at", [["ocean", "The whole ocean"], ["beach", "The beach"]], "ocean", () => (view.dirty = true));
  const canvas = stage(root, "Height of the wave on its way from the ocean to the beach");
  const names = h("div");
  legend(names, [["s1", "The surface now"], ["s3", "Highest so far"], ["s2", "Green's law"]]);
  root.append(names);
  const below = stage(root, "The ground of the ocean from the side, with the place of the wave", "low");
  const bar = controls(root);
  const height = bar.slider("Height in the deep ocean", { min: 0.2, max: 3, step: 0.2, value: 1, format: (v) => `${v} m` }, () => start());
  bar.button("Again", () => start());
  const numbers = readouts(root, { clock: "Time", depth: "Depth below the wave", speed: "Its speed", now: "Its height", law: "Green's law says", long: "Its length", land: "Highest wet land" });
  const [view, low] = [new View(canvas, { flat: true }), new View(below, { flat: true })];
  const place = (i) => ((i + 0.5) * SIZE) / 1000;
  const ground = Float64Array.from({ length: CELLS }, (_, i) => floor(place(i)));
  const coast = ground.findIndex((z) => z >= 0);
  let lab = null;
  let clock = 0;
  let highest = null;
  /** The cell with the top of the wave. */
  let crest = 0;

  function start() {
    lab?.free();
    lab = new ShallowLab(ground, CELLS, SIZE);
    lab.set(0.025, true, true);
    lab.side(0, "open", 0);
    lab.fill(0);
    const more = Float64Array.from({ length: CELLS }, (_, i) => {
      const t = ((i + 0.5) * SIZE - 2000) / WAVE;
      return t > 0 && t < 1 ? height.value * Math.sin(Math.PI * t) ** 2 : 0;
    });
    lab.setWater(ground.map((z, i) => Math.max(0, -z) + more[i]), more.map((m) => 2 * (Math.sqrt(GRAVITY * (DEEP + m)) - Math.sqrt(GRAVITY * DEEP))));
    clock = 0;
    highest = new Float64Array(CELLS);
    crest = 0;
    view.dirty = true;
  }

  function draw() {
    const [depths, levels] = [lab.depths(), lab.levels()];
    const surface = (i) => (depths[i] > 0.05 ? ground[i] + depths[i] : NaN);
    let best = 0;
    for (let i = 0; i < CELLS; i++) {
      const y = surface(i);
      if (y > highest[i]) highest[i] = y;
      // The top never runs back, although a part of the wave does.
      if (y > best && i >= crest - 20) [best, crest] = [y, i];
    }
    const beach = where.value === "beach";
    const range = beach ? [150, 168] : [0, WIDE];
    const scale = height.value;
    view.clear();
    const plot = new Plot(view, { x: range, y: beach ? [-14 * scale ** 0.6, 12 * scale ** 0.8] : [-2 * scale, 9 * scale ** 0.8], box: [44, 26, -14, -40] });
    plot.axes({ x: "Kilometers", y: "Meters" });
    const wide = (range[1] - range[0]) / 400;
    const points = (f) => Array.from({ length: CELLS }, (_, i) => [place(i), f(i)]).filter(([x, y]) => x >= range[0] - 1 && x <= range[1] + 1 && Number.isFinite(y));
    plot.clip(() => {
      const [bottom] = plot.y;
      const wet = points((i) => (depths[i] > 0.05 ? levels[i] : NaN));
      if (wet.length > 1) {
        plot.band(wet.map(([x, y]) => [x, bottom, y]), mix(colors.stage, colors.s1, 0.35));
        plot.line(wet, colors.s1, 2.5);
      }
      plot.band(points((i) => ground[i]).map(([x, y]) => [x, bottom, Math.max(bottom, y)]), colors.shape);
      plot.line(points((i) => (highest[i] > 0.02 && highest[i] > ground[i] ? highest[i] : NaN)), colors.s3, 2);
      plot.line(points((i) => (ground[i] < -3 ? scale * (DEEP / -ground[i]) ** 0.25 : NaN)), colors.s2, 2, [6, 5]);
    });

    low.clear();
    const deep = new Plot(low, { x: [0, WIDE], y: [-4.3, 0.6], box: [44, 26, -14, -26] });
    deep.axes({ y: "Kilometers", ys: [-4, -2, 0], xs: [] });
    deep.clip(() => {
      const all = Array.from(ground, (z, i) => [place(i), z / 1000]).filter((_, i) => i % 8 === 0);
      deep.band(all.map(([x, z]) => [x, -4.3, Math.max(z, 0)]), mix(colors.stage, colors.s1, 0.35));
      deep.band(all.map(([x, z]) => [x, -4.3, z]), colors.shape);
      deep.line(all, colors.muted, 1.5);
      if (beach) deep.band([[range[0], -4.3, 0.6], [range[1], -4.3, 0.6]], fade(colors.ink, 0.12));
    });
    deep.dot([place(crest), Math.max(0, ground[crest] / 1000)], 6, colors.s1);
    const depth = -ground[crest];
    const speed = Math.sqrt(GRAVITY * Math.max(0, depths[crest]));
    // From the first to the last cell that is more than half as high as the top.
    let [from, to] = [crest, crest];
    while (from > 0 && surface(from - 1) > best / 2) from -= 1;
    while (to + 1 < CELLS && surface(to + 1) > best / 2) to += 1;
    const onLand = crest >= coast;
    let land = 0;
    for (let i = coast; i < CELLS && highest[i] > ground[i]; i++) land = ground[i];
    numbers.set({
      clock: `${Math.floor(clock / 60)} min`, depth: onLand ? "on land" : `${digits(depth, 3)} m`, speed: onLand ? "–" : `${Math.round(3.6 * speed)} km/h`,
      now: onLand ? "–" : `${best.toFixed(1)} m`, law: depth > 3 ? `${(scale * (DEEP / depth) ** 0.25).toFixed(1)} m` : "–", long: onLand ? "–" : `${digits(((to - from + 1) * SIZE * 2) / 1000, 2)} km`, land: land ? `${land.toFixed(1)} m` : "–",
    });
  }

  start();
  return {
    redraw: () => (view.dirty = true),
    frame(dt) {
      if (clock < END) {
        clock += lab.advance(PACE * dt, 60);
        view.dirty = true;
      }
      if (view.dirty || low.dirty) draw();
      view.dirty = low.dirty = false;
    },
  };
}
