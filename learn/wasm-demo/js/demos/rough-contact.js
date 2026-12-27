// A glass plate on rough rubber in 3D, with the spots that really touch, and a cut through both.

import { table } from "../fields.js";
import { letters, sheet } from "../flat.js";
import { cross, normalize } from "../math.js";
import { Plot } from "../plot.js";
import { Surface } from "../surface.js";
import { caption, controls, digits, legend, readouts, stage } from "../ui.js";
import { View, colors, fade, mix } from "../view.js";

/** Cells along each side of the picture, and points of the cut. */
const CELLS = 150;
const POINTS = 480;
/** Heights in 3D are drawn this much larger than widths. */
const STRETCH = 6;
/** Valleys below this height are filled up, in micrometers. No plate gets there. */
const FLOOR = -3;
const BOTTOM = -5;
/** The largest load of the slider in millionths of a newton, and where the first picture ends. */
const MOST = 2000;
const FIRST = 500;
/** A pressure in MPa that gets the strongest color. */
const STRONG = 1.2;

export function mount(root, { RoughPress }) {
  const canvas = stage(root, "A rough surface under a glass plate in 3D, with colored spots where they touch", "tall");
  const view = new View(canvas, { target: [0, -19, 0], fit: [150, 98], yaw: 0.5, pitch: 0.62 });
  const surface = new Surface(view);
  legend(root, [["shape", "Rubber"], ["s2", "Spots that touch the plate, darker where the pressure is higher"]]);
  const cut = sheet(root, "A cut through the rubber and the plate, with the pressure in each spot", "low");
  const say = caption(root);

  const row = controls(root);
  const load = row.slider("Load", { min: 0, max: MOST, step: 10, value: 0, format: (v) => `${(v / 1000).toFixed(2)} mN` }, () => {
    trip = null;
    press();
  });
  const spread = row.slider("Roughness", { min: 0.2, max: 0.8, step: 0.05, value: 0.5, format: (v) => `${v.toFixed(2)} µm` }, () => start());
  const size = row.select("Plate", [["1", "Whole"], ["0.5", "Half"], ["0.25", "A quarter"]], "1", () => start());
  const place = row.slider("Place of the cut", { min: 0, max: 200, step: 1, value: 0, format: (v) => `${v} µm` }, () => (dirty = true));
  row.button("Press slowly", () => (trip = { from: 0, to: MOST, seconds: 9, time: 0 }));

  const out = readouts(root, {
    visible: "Visible area",
    area: "Area that touches",
    share: "Share",
    spots: "Spots",
    mean: "Pressure on the visible area",
    highest: "Highest pressure in a spot",
  });

  let rubber = null;
  let numbers = [];
  let trip = null;
  let dirty = true;
  let side = 200;

  // The corners stay where they are. Only their heights change, so the arrays are used again.
  const n = CELLS + 1;
  const [positions, normals, values] = [new Float32Array(3 * n * n), new Float32Array(3 * n * n), new Float32Array(n * n)];
  const triangles = new Uint32Array(6 * CELLS * CELLS);
  for (let j = 0, k = 0; j < CELLS; j++) {
    for (let i = 0; i < CELLS; i++, k += 6) {
      const a = j * n + i;
      triangles.set([a, a + n, a + n + 1, a, a + n + 1, a + 1], k);
    }
  }
  Object.assign(surface, { skin: { positions, normals, triangles, count: n * n }, wire: new Float32Array(0), values });

  function start() {
    rubber?.free();
    rubber = new RoughPress(spread.value, Number(size.value), load.value);
    side = rubber.side;
    press();
  }

  function press() {
    rubber.press(load.value);
    numbers = rubber.numbers();
    const heights = rubber.heights(CELLS, FLOOR);
    const step = side / CELLS;
    for (let j = 0; j < n; j++) {
      for (let i = 0; i < n; i++) {
        const k = j * n + i;
        positions[3 * k] = i * step - side / 2;
        positions[3 * k + 1] = STRETCH * heights[k];
        positions[3 * k + 2] = j * step - side / 2;
        // The slope to the neighbors gives the direction of the light.
        const x = heights[j * n + Math.max(0, i - 1)] - heights[j * n + Math.min(CELLS, i + 1)];
        const z = heights[Math.max(0, j - 1) * n + i] - heights[Math.min(CELLS, j + 1) * n + i];
        const y = (2 * step) / STRETCH;
        const size = Math.hypot(x, y, z);
        normals[3 * k] = x / size;
        normals[3 * k + 1] = y / size;
        normals[3 * k + 2] = z / size;
        values[k] = (heights[k] - FLOOR) / 4.5;
      }
    }
    surface.changed = true;
    dirty = true;
  }

  const world = (x, height, y) => [x - side / 2, STRETCH * height, y - side / 2];
  const tone = (pressure) => mix(mix(colors.s2, "#ffffff", 0.45), mix(colors.s2, "#000000", 0.2), Math.min(1, pressure / STRONG));

  /** The four sides of the piece of rubber. Those that face the reader hide nothing. */
  function drawWalls() {
    const at = (i, j) => [0, 1, 2].map((k) => positions[3 * (j * n + i) + k]);
    const steps = Array.from({ length: n }, (_, i) => i);
    const walls = [
      steps.map((i) => at(i, CELLS)),
      steps.map((i) => at(CELLS, CELLS - i)),
      steps.map((i) => at(CELLS - i, 0)),
      steps.map((i) => at(0, i)),
    ];
    for (const top of walls) {
      const [a, b] = [top[0], top.at(-1)];
      const down = ([x, , z]) => [x, STRETCH * BOTTOM, z];
      const normal = normalize(cross([b[0] - a[0], 0, b[2] - a[2]], [0, 1, 0]));
      view.polygon([down(a), down(b), ...top.toReversed()], { fill: view.shade(mix(colors.shape, "#000000", 0.12), normal), cull: true, lift: -900 });
    }
  }

  function drawSpace() {
    view.clear();
    const palette = table(mix(colors.shape, "#000000", 0.4), colors.shape, mix(colors.shape, "#ffffff", 0.35));
    surface.draw({ palette });
    drawWalls();
    const wide = numbers[0] / side;
    const { plate } = rubber;
    const corners = [[0, 0], [wide, 0], [wide, side], [0, side]].map(([x, y]) => world(x, plate, y));
    view.polygon(corners, { fill: fade(colors.s1, 0.12), stroke: colors.s1, width: 1.5, lift: -500 });
    const spots = rubber.spots();
    for (let i = 0; i < spots.length; i += 4) {
      const [x, y, radius, pressure] = spots.subarray(i, i + 4);
      const ring = Array.from({ length: 18 }, (_, k) => world(x + radius * Math.cos((k * Math.PI) / 9), plate, y + radius * Math.sin((k * Math.PI) / 9)));
      view.polygon(ring, { fill: tone(pressure) });
    }
    const y = place.value;
    view.line(world(0, plate, y), world(wide, plate, y), colors.ink, 1.5, { lift: 200, dash: [5, 4] });
    view.text(world(0, plate, y), "cut", { dx: -8, dy: 4, align: "right" });
    view.flush();
    letters(view.context, `Heights are ${STRETCH} times enlarged`, 12, view.height - 16, { size: 12, align: "left", color: colors.muted, weight: 500 });
  }

  function drawCut() {
    cut.clear();
    const y = place.value;
    const plot = new Plot(cut, { x: [0, side], y: [FLOOR - 0.4, 2.6], box: [8, 8, -8, -8] });
    const step = side / POINTS;
    const points = (heights) => Array.from(heights, (height, i) => [i * step, height]);
    const pressed = points(rubber.cut(y, POINTS, FLOOR, false));
    const [visible] = numbers;
    const [wide, { plate }] = [visible / side, rubber];
    plot.bar(0, wide, plate, plate + 0.9, fade(colors.s1, 0.16));
    plot.line([[0, plate], [wide, plate]], colors.s1, 1.5);
    plot.band(pressed.map(([x, height]) => [x, FLOOR - 0.4, height]), mix(colors.shape, colors.stage, 0.25));
    plot.line(points(rubber.cut(y, POINTS, FLOOR, true)), colors.muted, 1, [3, 3]);
    plot.line(pressed, mix(colors.shape, colors.ink, 0.45), 1.5);
    // The pressure stands on each spot, 1 MPa as high as 0.9 µm.
    let spot = [];
    for (const [i, p] of rubber.cutPressure(y, POINTS).entries()) {
      if (p > 0) spot.push([i * step, plate, plate + 0.9 * p, p]);
      if (!spot.length || (p > 0 && i < POINTS)) continue;
      const [first, last] = [spot[0][0] - step / 2, spot.at(-1)[0] + step / 2];
      plot.band([[first, plate, plate], ...spot, [last, plate, plate]], tone(Math.max(...spot.map((s) => s[3]))));
      spot = [];
    }
    plot.label(plot.px(2), plot.py(plate + 0.9) - 6, "Glass plate", { color: colors.s1 });
    plot.label(plot.px(2), plot.bottom - 8, "Rubber");
    const larger = Math.round((plot.py(0) - plot.py(1)) / (plot.px(1) - plot.px(0)));
    plot.label(plot.right - 4, plot.bottom - 8, `Heights are ${larger} times enlarged`, { color: colors.muted, light: true, align: "right" });
  }

  function draw() {
    drawSpace();
    drawCut();
    const [visible, area, force, highest, peaks, spots] = numbers;
    out.set({
      visible: `${visible.toLocaleString("en-US")} µm²`,
      area: `${digits(area, 3)} µm²`,
      share: `${digits((100 * area) / visible, 2)} %`,
      spots: String(spots),
      mean: `${digits((1000 * force) / visible, 2)} kPa`,
      highest: `${digits(1000 * highest, 2)} kPa`,
    });
    const merged = peaks - spots;
    say(peaks === 0
      ? "The plate rests on the highest peak and does not press yet."
      : `${peaks} of 400 peaks touch the plate.${merged ? ` ${merged === 1 ? "One of them has" : `${merged} of them have`} grown into the spot of a neighbor.` : ""} ${area > 0.2 * visible
        ? "So much of the plate touches now that real spots would change each other, which this model leaves out."
        : `The highest pressure is ${digits((highest * visible) / force, 2)} times as large as the pressure on the visible area.`}`);
    dirty = false;
  }

  start();
  place.value = Math.round(rubber.bestCut());
  const calm = matchMedia("(prefers-reduced-motion: reduce)").matches;
  trip = { from: 0, to: FIRST, seconds: calm ? 0.01 : 4, time: 0 };

  return {
    redraw: () => (dirty = true),
    frame(dt) {
      if (trip) {
        trip.time = Math.min(trip.seconds, trip.time + dt);
        load.value = trip.from + ((trip.to - trip.from) * trip.time) / trip.seconds;
        if (trip.time === trip.seconds) trip = null;
        press();
      }
      // From below, the rubber would hide the spots.
      view.pitch = Math.max(0.15, view.pitch);
      if (dirty || view.dirty || cut.dirty) {
        view.dirty = cut.dirty = false;
        draw();
      }
    },
  };
}
