// Count the corners, edges and triangles of a shape. V − E + F only depends on its holes.

import { View, colors, mix } from "../view.js";
import { Surface, plain, skin } from "../surface.js";
import { caption, choice, controls, legend, readouts, stage } from "../ui.js";
import { count } from "../mesh.js";
import { cross, length, sub, vectors } from "../math.js";

const SHAPES = [["ball", "Ball"], ["cube", "Cube"], ["ring", "Ring"], ["mug", "Mug"], ["two", "Two rings"], ["three", "Three rings"], ["band", "Band"], ["mobius", "Möbius strip"]];
const LEVELS = ["very coarse", "coarse", "medium", "fine", "very fine"];
/** Seconds between the steps of the first picture. */
const PAUSE = 1.4;
/** Dots on the corners would hide the shape if there were more. */
const FEW = 420;

const TEXT = {
  ball: "No hole. Whatever the triangles look like, the result is 2. This is Euler's formula.",
  cube: "Also 2, because a cube is a ball with corners. If it were soft, you could round it with your hands.",
  ring: "One hole takes 2 away, so the result is 0.",
  mug: "The hole is in the handle. The inside of the mug is no hole, only a dent. So a mug has the same numbers as a ring.",
  two: "Two holes, so the result is 2 − 2 − 2 = −2.",
  three: "Three holes: 2 − 6 = −4. You can count holes without looking at the shape.",
  band: "Not closed: this surface ends at two borders. Each border takes 1 away.",
  mobius: "A band with half a turn. Follow its border with a finger: there is only one. And it has only one side, so an ant can walk to the other side without crossing the border.",
};

export function mount(root, { topologyShape, surfaceTopology }) {
  const shape = choice(root, "Shape", SHAPES, "ring", () => {
    growing = false;
    load();
  });
  const view = new View(stage(root, "A shape made of triangles", "tall"), { fit: [1.55, 1.12], yaw: 0.5, pitch: 0.35 });
  const surface = new Surface(view);
  legend(root, [["ink", "Vertices"], ["ink-2", "Edges"], ["s2", "Borders"]]);
  const say = caption(root);
  const bar = controls(root);
  const detail = bar.slider("Triangles", { min: 0, max: 4, value: 0, format: (v) => LEVELS[v] }, () => {
    growing = false;
    load();
  });
  const out = readouts(root, { vertices: "Vertices V", edges: "Edges E", faces: "Triangles F", euler: "V − E + F", holes: "Holes", borders: "Borders", sides: "Sides" });

  let growing = !matchMedia("(prefers-reduced-motion: reduce)").matches;
  let wait = 0;
  let corners = [];
  let borders = [];

  function load() {
    const mesh = topologyShape(shape.value, detail.value);
    const [vertices, edges, faces, , ends, holes, sides] = surfaceTopology(mesh);
    const flat = skin(mesh);
    mesh.free();
    const points = vectors(flat.positions);
    borders = openEdges(points, flat.triangles);
    if (shape.value === "mobius" || shape.value === "band") twoSkins(flat);
    surface.setSkin(flat);
    corners = vertices <= FEW ? points.map((p) => [p, p]) : [];
    out.set({
      vertices: count(vertices), edges: count(edges), faces: count(faces), euler: String(vertices - edges + faces).replace("-", "−"),
      holes: sides ? holes : 0, borders: ends, sides: sides ? 2 : 1,
    });
    say(TEXT[shape.value]);
    view.dirty = true;
  }

  /** Edges that only one triangle has. */
  function openEdges(points, triangles) {
    const key = (i) => points[i].map((x) => Math.round(1e4 * x)).join();
    const seen = new Map();
    for (let i = 0; i < triangles.length; i++) {
      const [a, b] = [triangles[i], triangles[i % 3 === 2 ? i - 2 : i + 1]];
      const name = [key(a), key(b)].sort().join("|");
      seen.set(name, seen.has(name) ? null : [points[a], points[b]]);
    }
    return [...seen.values()].filter(Boolean);
  }

  /** Both faces of a thin band get their own light. */
  function twoSkins(flat) {
    const { positions, triangles } = flat;
    const at = (i) => [positions[3 * i], positions[3 * i + 1], positions[3 * i + 2]];
    const [place, normal, order] = [[], [], []];
    for (let i = 0; i < triangles.length; i += 3) {
      const [a, b, c] = [0, 1, 2].map((k) => at(triangles[i + k]));
      const n = cross(sub(b, a), sub(c, a));
      const unit = n.map((x) => x / (length(n) || 1));
      for (const side of [1, -1]) {
        for (const p of side > 0 ? [a, b, c] : [a, c, b]) {
          order.push(order.length);
          // Apart by less than a line is wide, so that the closer side wins.
          place.push(...p.map((x, k) => x + 0.002 * side * unit[k]));
          normal.push(...unit.map((x) => side * x));
        }
      }
    }
    Object.assign(flat, { positions: new Float32Array(place), normals: new Float32Array(normal), triangles: new Uint32Array(order), count: order.length });
  }

  function draw() {
    view.clear();
    surface.draw({
      palette: plain(mix(colors.s1, colors.stage, 0.35)),
      wire: true,
      ways: [
        { pieces: borders, color: colors.s2, width: 4 },
        { pieces: corners, color: colors.ink, width: corners.length > 120 ? 3.5 : 5.5, hidden: false },
      ],
    });
    view.flush();
  }

  if (!growing) detail.value = 2;
  load();
  return {
    redraw: () => (view.dirty = true),
    frame(dt) {
      wait += dt;
      if (growing && wait > PAUSE) {
        wait = 0;
        detail.value += 1;
        growing = detail.value < 3;
        load();
      }
      if (view.dirty) draw();
      view.dirty = false;
    },
  };
}
