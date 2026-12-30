// The same scan with a hole, twice: with the distance to the nearest plane, and with Poisson.

import { View, colors } from "../view.js";
import { table } from "../fields.js";
import { SHAPES, Surface, shapeOptions } from "../surface.js";
import { caption, controls, h, legend, stage } from "../ui.js";
import { percent } from "../mesh.js";
import { CutField, MOST_PLACES, borders, drawDots, scanFrom, twoTables } from "../scan.js";

const POINTS = 3000;
const CELLS = 48;
/** The middle of the hole, as a place on the shape that faces the reader. */
const SPOTS = { duck: [0, 0.02, 0.75], ring: [0.55, 0.2, 1.1], ball: [0.4, 0.35, 0.85], knot: [0.3, 0.75, 0.45] };
const LOOK = { fit: [1.65, 1.35], yaw: 0.45, pitch: 0.3 };

export function mount(root, wasm) {
  const { SurfaceCloud, surfaceShape } = wasm;
  const pair = h("div", { class: "pair" });
  root.append(pair);
  const sides = [["plane", "Distance to the nearest plane"], ["poisson", "Poisson"]].map(([method, title]) => {
    const box = pair.appendChild(h("div", {}, h("h3", {}, title)));
    const view = new View(stage(box, `The surface from a scan with a hole. Method: ${title}`), LOOK);
    const result = box.appendChild(h("p", { class: "units", "data-value": method }));
    return { method, view, surface: new Surface(view), result, cut: null, edges: [], outline: [] };
  });
  legend(root, [["s3", "Surface next to points"], ["s2", "Surface without points, a guess"], ["bad", "Border of an open surface"]]);
  const say = caption(root);
  const bar = controls(root);
  const shape = bar.select("Shape", shapeOptions, "duck", () => load());
  const hole = bar.slider("Size of the hole", { min: 0, max: 60, step: 2, value: 34, format: (v) => `${v} % of the length` }, () => (stale = true));
  const noise = bar.slider("Noise", { min: 0, max: 2, step: 0.1, value: 0.2, format: (v) => `${v.toFixed(1)} %` }, () => ((points = null), (stale = true)));
  const open = bar.toggle("Cut open to see the function", false, () => place());

  let mesh = null;
  let points = null;
  let left = null;
  let stale = true;

  function load() {
    mesh?.free();
    mesh = surfaceShape(shape.value, 0.05);
    for (const { view } of sides) view.target = SHAPES[shape.value].target;
    points = null;
    stale = true;
  }

  function compute() {
    stale = false;
    points ??= scanFrom(wasm, mesh, MOST_PLACES, POINTS, noise.value / 100);
    const spot = SPOTS[shape.value];
    const reach = (hole.value / 100) * 1.2;
    left = points.filter((_, i) => {
      const p = 3 * Math.floor(i / 3);
      return Math.hypot(points[p] - spot[0], points[p + 1] - spot[1], points[p + 2] - spot[2]) > reach;
    });
    const cloud = new SurfaceCloud(left, 12);
    const spacing = Math.sqrt(mesh.area / POINTS);
    const guessed = (positions) => cloud.gaps(positions).map((far) => far / spacing - 2.2);
    for (const side of sides) {
      const field = cloud.field(side.method, CELLS);
      const surface = field.surface();
      side.cut?.free();
      side.cut = new CutField(field, surface, guessed);
      side.edges = borders(side.cut.skin);
      side.result.textContent = surface.openEdges
        ? `Open: ${surface.openEdges} edges have no neighbor. Without a closed surface, there is no volume.`
        : `Closed. Its volume is ${percent(surface.volume / mesh.volume)} of the true one.`;
      surface.free();
    }
    cloud.free();
    say(hole.value
      ? "Both get the same points. With planes, a place without points near it has no number, so there is nothing to connect. With Poisson, the function goes on through the hole, and it has a middle there, too. But this patch is a guess: smooth, and often a little too flat."
      : "Without a hole, both find the shape. Now make a hole.");
    place();
  }

  /** Puts the whole surface or the lower part of it on both pictures. */
  function place() {
    for (const side of sides) {
      const layer = open.checked ? side.cut.layerAt(SPOTS[shape.value][1]) : null;
      side.outline = side.cut.show(side.surface, { layer, reach: side.method === "plane" ? 0.08 : 0 });
      side.view.dirty = true;
    }
  }

  function draw({ view, surface, edges, outline, cut }) {
    view.clear();
    const top = open.checked ? cut.heightOf(cut.layerAt(SPOTS[shape.value][1])) : Infinity;
    const ways = [{ pieces: edges.filter((e) => e.every((p) => p[1] <= top + 1e-4)), color: colors.bad, width: 3, hidden: false }];
    if (open.checked) ways.push({ pieces: outline, color: colors.ink, width: 3, hidden: false });
    surface.draw({ palette: twoTables(table(colors.s3, colors.s2)), ways });
    if (open.checked) drawDots(view, left, colors.ink, { radius: 1.6, wanted: (i) => Math.abs(left[3 * i + 1] - top) < 0.05 });
    view.flush();
  }

  load();
  return {
    redraw: () => sides.forEach(({ view }) => (view.dirty = true)),
    frame() {
      if (stale) compute();
      // Turning one picture turns the other one, too.
      const [a, b] = sides.map(({ view }) => view);
      for (const [from, to] of [[a, b], [b, a]]) {
        if (from.dirty && (from.yaw !== to.yaw || from.pitch !== to.pitch)) {
          [to.yaw, to.pitch, to.dirty] = [from.yaw, from.pitch, true];
          break;
        }
      }
      for (const side of sides) {
        if (side.view.dirty) draw(side);
        side.view.dirty = false;
      }
    },
  };
}
