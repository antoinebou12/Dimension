// A scanner measures points on a shape, and six steps turn them into triangles again.

import { View, colors, mix } from "../view.js";
import { table } from "../fields.js";
import { SHAPES, SHAPE_VIEW, Surface, plain, shapeOptions, skin } from "../surface.js";
import { caption, choice, controls, digits, h, player, readouts, stage } from "../ui.js";
import { count, percent, split } from "../mesh.js";
import { CutField, MOST_PLACES, drawDots, drawPlanes, lengthOf, place, scanFrom, twoTables } from "../scan.js";

const STEPS = [["scan", "Scan"], ["planes", "Planes"], ["sides", "Outside"], ["function", "Function"], ["triangles", "Triangles"], ["check", "Check"]];
/** Seconds that the picture of each step moves. */
const LONG = { scan: 2.4, planes: 0.9, sides: 3, function: 2.6, triangles: 3.4, check: 0 };
const NEIGHBORS = 12;
/** The error with the strongest color, as a part of the length. */
const WORST = 0.02;

export function mount(root, wasm) {
  const { SurfaceCloud, distancesToMesh, surfaceShape } = wasm;
  const which = choice(root, "Step", STEPS, "scan", (id) => steps.go(STEPS.findIndex(([name]) => name === id)));
  const { left, right } = split(root);
  const view = new View(stage(left, "Points of a scan that become a closed surface, step by step"), SHAPE_VIEW);
  const surface = new Surface(view);
  const key = h("p", { class: "heat-scale" });
  left.append(key);
  const steps = player(left, { label: "Step", interval: 1, onChange: (i) => enter(STEPS[i][0]) });
  const say = caption(left);
  const bar = controls(right);
  const shape = bar.select("Shape", shapeOptions, "duck", () => load());
  const change = () => (stale = true);
  const amount = bar.slider("Points", { min: 300, max: 6000, step: 100, value: 2500, format: count }, change);
  const noise = bar.slider("Noise", { min: 0, max: 2, step: 0.1, value: 0.3, format: (v) => `${v.toFixed(1)} % of the length` }, change);
  const places = bar.slider("Places of the scanner", { min: 1, max: MOST_PLACES, value: 4 }, change);
  const cells = bar.slider("Grid", { min: 24, max: 80, step: 8, value: 48, format: (v) => `${v} cells` }, change);
  const truth = bar.toggle("Show the true shape", false, () => ((built = ""), (view.dirty = true)));
  const numbers = readouts(right, { triangles: "Triangles", open: "Open edges", volume: "Volume, true is 100 %", mean: "Average error", most: "Largest error", time: "Computing time" });

  const calm = matchMedia("(prefers-reduced-motion: reduce)").matches;
  let step = "scan";
  /** How much of the current step is done, from 0 to 1. */
  let part = 0;
  let stale = false;
  let exact = null;
  let size = 1;
  let now = null;
  /** What is on the `Surface`, to change it only if it must. */
  let built = "";
  let outline = [];

  function load() {
    exact?.mesh.free();
    const mesh = surfaceShape(shape.value, 0.05);
    exact = { mesh, volume: mesh.volume, skin: skin(mesh) };
    size = lengthOf(exact.skin.positions);
    view.target = SHAPES[shape.value].target;
    view.fit = shape.value === "knot" ? SHAPE_VIEW.fit : [1.6, 1.14];
    view.resize();
    compute();
  }

  /** All steps, from the scan to the triangles. */
  function compute() {
    stale = false;
    const points = scanFrom(wasm, exact.mesh, places.value, amount.value, noise.value / 100);
    const start = performance.now();
    const cloud = new SurfaceCloud(points, NEIGHBORS);
    const field = cloud.field("poisson", cells.value);
    const mesh = field.surface();
    const time = performance.now() - start;
    const tree = cloud.tree();
    const order = new Uint32Array(points.length / 3);
    for (let i = 0; i < tree.length; i += 2) order[tree[i + 1]] = i / 2;
    let errors = null;
    now?.cut.free();
    now = {
      points,
      normals: cloud.normals(),
      order,
      cut: new CutField(field, mesh, (positions) => {
        errors = distancesToMesh(positions, exact.mesh).map((d) => d / size);
        return errors.map((e) => e / WORST);
      }),
      /** Half of the distance to the next point, more or less. */
      spacing: Math.sqrt(exact.mesh.area / order.length),
    };
    cloud.free();
    const share = (v) => `${digits(100 * v, 2)} %`;
    numbers.set({
      triangles: count(mesh.indices.length / 3),
      open: mesh.openEdges,
      volume: percent(mesh.volume / exact.volume),
      mean: share(errors.reduce((a, b) => a + b, 0) / errors.length),
      most: share(errors.reduce((a, b) => Math.max(a, b), 0)),
      time: `${time.toFixed(0)} ms`,
    });
    mesh.free();
    built = "";
    tell();
  }

  function enter(name) {
    step = name;
    part = calm || !LONG[name] ? 1 : 0;
    which.value = name;
    tell();
  }

  function tell() {
    const n = count(amount.value);
    say({
      scan: `The scanner stands at ${places.value === 1 ? "one place" : `${places.value} places`} around the shape and measures ${n} points. That is all we get: no triangles, and no word about which points belong together.${places.value < 5 ? " It cannot see the bottom, so there are no points there." : ""}`,
      planes: `Each point looks at its ${NEIGHBORS - 1} closest neighbors and fits a small plane to them. The line at a right angle to the plane is the normal. But which end of it points out of the shape?`,
      sides: "The highest point knows: its normal has to point up. It tells its neighbors, and they turn their normals to the same side. This goes on until all have heard it.",
      function: "Now find a function that falls from 1 to 0 along each normal, and does not change anywhere else. You see it at one height: red is inside, blue is outside. The thick line is where it has the value in the middle.",
      triangles: "Marching cubes puts triangles where the function has this value in the middle. The function has a value everywhere, so the surface has no holes, not even where the scanner saw nothing.",
      check: "The true shape is known here, so we can check. Gray places are right, and orange ones are off. The largest errors are where the scanner saw nothing, and at details smaller than a cell.",
    }[step]);
    const legend = {
      function: ["outside, 0", "linear-gradient(to right, var(--high), var(--mid), var(--low))", "inside, 1"],
      check: ["exact", "linear-gradient(to right, var(--shape), var(--s2))", `${100 * WORST} % of the length off, or more`],
    };
    legend.triangles = legend.function;
    const [from, colorsOf, to] = legend[step] ?? [];
    key.replaceChildren(...(from ? [from, h("i", { style: `background: ${colorsOf}` }), to] : ["\u00a0"]));
    view.dirty = true;
  }

  /** Shows the scan: the points come from one place after the other. */
  function drawScan() {
    const total = now.points.length / 3;
    const shown = Math.ceil(part * total);
    drawDots(view, now.points, colors.s1, { wanted: (i) => i < shown });
    if (part === 1) return;
    // A few rays to the newest points.
    const eye = place(Math.min(places.value - 1, Math.floor(part * places.value)));
    for (let i = Math.max(0, shown - 60); i < shown; i += 6) {
      const p = [now.points[3 * i], now.points[3 * i + 1], now.points[3 * i + 2]];
      view.line(eye, p, colors.s2, 1, { lift: 100 });
    }
  }

  function drawSides() {
    const { points, normals, order, spacing } = now;
    const told = step === "sides" ? part * order.length : -1;
    const knows = (i) => order[i] < told;
    drawPlanes(view, points, normals, 0.62 * spacing, {
      colorOf: (i) => (knows(i) ? mix(colors.s1, colors.stage, 0.45) : colors.shape),
      spike: () => 1.15 * spacing * (step === "planes" ? part : 1),
      loose: (i) => !knows(i),
    });
  }

  /** The function at one height, and later the triangles below it. */
  function drawField() {
    const { cut, points } = now;
    const [low, high] = [cut.layerAt(cut.heights[0]) - 1, cut.layerAt(cut.heights.at(-1)) + 1];
    const faces = step === "triangles";
    // The slice of the function goes up and stops in the middle. For the triangles, it goes all the way.
    const layer = Math.round(low + (high - low) * part * (faces ? 1 : 0.42));
    const done = step === "check" || (faces && part === 1);
    const name = done ? step : `${step} ${layer}`;
    if (built !== name) outline = cut.show(surface, done ? {} : { layer, faces, least: faces ? 0.12 : 0 });
    built = name;
    const y = cut.heightOf(layer);
    const above = view.pitch > 0;
    if (!done) {
      const side = (i) => points[3 * i + 1] > y;
      drawDots(view, points, colors.ink, { radius: 1.7, wanted: (i) => side(i) === above, lift: 10 });
      if (!faces) drawDots(view, points, colors.ink, { radius: 1.7, wanted: (i) => side(i) !== above, lift: -2e3 });
    }
    const ways = done ? [] : [{ pieces: outline, color: colors.ink, width: 3, hidden: false }];
    surface.draw({ palette: twoTables(step === "check" ? table(colors.shape, colors.s2) : plain(colors.s3)), wire: done && faces, ways });
  }

  function draw() {
    view.clear();
    if (truth.checked) {
      if (built !== "truth") surface.setSkin(exact.skin);
      built = "truth";
      surface.draw({ palette: plain(mix(colors.shape, colors.stage, 0.1)) });
    } else if (step === "scan") drawScan();
    else if (step === "planes" || step === "sides") drawSides();
    else drawField();
    view.flush();
  }

  load();
  steps.setMax(STEPS.length - 1);
  return {
    redraw: () => (view.dirty = true),
    frame(dt) {
      // The next step waits until the picture stands still, and gives some time to read.
      steps.tick(part < 1 ? 0 : 0.3 * dt);
      if (stale) compute();
      if (part < 1) {
        part = Math.min(1, part + dt / LONG[step]);
        view.dirty = true;
      }
      if (view.dirty) draw();
      view.dirty = false;
    },
  };
}
