// Three orthographic views as in a technical drawing. Each one leaves out one number of a point.

import { View, colors, draggable, fade, mix } from "../../demos/js/view.js";
import { clamp, mulAdd, sub } from "../../demos/js/math.js";
import { label } from "../../demos/js/plot.js";
import { caption, h, legend, readouts, stage } from "../../demos/js/ui.js";
import { Camera, OBJECTS, num, project, shape } from "./scene.js";
import { drawPhoto, pixel } from "./world.js";

/** Smallest and largest x, y and z that the views show. The size of the canvases follows from them. */
const ROOM = [[-3.6, 5.2], [-0.5, 3.6], [-6.2, 1.8]];
const [WIDE, HIGH, DEEP] = ROOM.map(([lo, hi]) => hi - lo);
const MIDDLE = ROOM.map(([lo, hi]) => (lo + hi) / 2);
const AXES = ["x", "y", "z"];
/** The number that each view leaves out, and the wall behind the scene. */
const VIEWS = {
  top: { name: "Top", around: 0, height: 90, shape: [WIDE, DEEP], hides: 1, wall: 0 },
  front: { name: "Front", around: 0, height: 0, shape: [WIDE, HIGH], hides: 2, wall: ROOM[2][0] },
  side: { name: "Side", around: 90, height: 0, shape: [DEEP, HIGH], hides: 0, wall: ROOM[0][0] },
};

/** Where the name of each wall stands, next to its outer corner. */
const NAMES = [{ dx: 0, dy: 18, align: "center" }, { dx: 0, dy: -8, align: "right" }, { dx: 0, dy: -8, align: "left" }];

export function mount(root, lib) {
  const grid = h("div", { class: "three-views" });
  root.append(grid);
  const cell = (text, [w, high]) => {
    const canvas = stage(grid, text, "sheet");
    canvas.style.aspectRatio = String(w / high);
    return canvas;
  };
  const views = {};
  const add = (id, text) => {
    const { name, around, height, shape: [w, high] } = VIEWS[id];
    const camera = new Camera({ target: MIDDLE, distance: 12, near: 1, far: 24, lens: 1, around, height, size: high, aspect: w / high });
    views[id] = { ...VIEWS[id], name, camera, view: new View(cell(text, [w, high]), { flat: true, fit: [w / 2, high / 2] }) };
  };
  add("top", "The scene from above. The red point can be dragged to the sides and to the front.");
  const space = new View(cell("The scene in 3D with its three pictures on the floor and on two walls. Lines lead from the red point to its place in each picture.", [DEEP, DEEP]), {
    target: [MIDDLE[0] - 0.4, 0.9, MIDDLE[2]], fit: [6.6, 6.2], yaw: 0.68, pitch: 0.5,
  });
  add("front", "The scene from the front. The red point can be dragged to the sides and up.");
  add("side", "The scene from the right side. The red point can be dragged to the front and up.");
  legend(root, [["bad", "The same point in all pictures, drag it"]]);
  const out = readouts(root, { x: "x, to the right", y: "y, up", z: "z, to the front" });
  const say = caption(root);
  let point = [2, 1.8, -1.7];
  let last = null;
  let dirty = true;

  for (const [id, { view, camera }] of Object.entries(views)) {
    draggable(view, () => {
      const now = camera.look(lib);
      const [x, y] = pixel(view, project(lib, now.both, [point])[0]);
      return [{
        pixel: [x, y], at: [0, 0, 0],
        move([right, up]) {
          // The number along the line of sight stays, because the picture does not know it.
          const depth = -sub(point, MIDDLE).reduce((s, v, i) => s + v * -now.back[i], 0);
          const place = mulAdd(mulAdd(mulAdd(MIDDLE, now.right, right), now.up, up), now.back, depth);
          point = place.map((v, i) => clamp(v, i === 1 ? 0 : ROOM[i][0], ROOM[i][1]));
          last = id;
          dirty = true;
        },
      }];
    });
  }

  function drawView({ name, camera, view }) {
    const now = camera.look(lib);
    drawPhoto(view, lib, now);
    const c = view.context;
    const [x, y] = pixel(view, project(lib, now.both, [point])[0]);
    c.setLineDash([4, 4]);
    c.strokeStyle = fade(colors.bad, 0.75);
    c.lineWidth = 1.3;
    c.beginPath();
    c.moveTo(x, 0);
    c.lineTo(x, view.height);
    c.moveTo(0, y);
    c.lineTo(view.width, y);
    c.stroke();
    c.setLineDash([]);
    c.beginPath();
    c.arc(x, y, 7, 0, 7);
    c.strokeStyle = colors.stage;
    c.lineWidth = 3;
    c.stroke();
    c.fillStyle = colors.bad;
    c.fill();
    label(c, 9, 19, name);
  }

  /** A point moved onto the wall of a view. */
  const onWall = (p, { hides, wall }) => p.map((v, i) => (i === hides ? wall : v));

  function drawSpace() {
    const view = space;
    view.clear();
    Object.values(views).forEach((side, k) => {
      const [u, v] = [0, 1, 2].filter((i) => i !== side.hides);
      const low = (i) => (i === 1 ? 0 : ROOM[i][0]);
      const corners = [[low(u), low(v)], [ROOM[u][1], low(v)], [ROOM[u][1], ROOM[v][1]], [low(u), ROOM[v][1]]];
      const wall = corners.map(([a, b]) => {
        const p = [0, 0, 0];
        [p[u], p[v], p[side.hides]] = [a, b, side.wall];
        return p;
      });
      const depth = -9000 + 100 * k;
      shape(view, wall, { depth, fill: mix(colors.stage, colors.s1, 0.05), stroke: colors.line });
      const { back } = side.camera.look(lib);
      const order = [...OBJECTS].sort((a, b) => sub(a.center, b.center).reduce((s, d, i) => s + d * back[i], 0));
      order.forEach((object, i) => {
        const fill = mix(colors.stage, colors[object.color], 0.45);
        for (const face of object.faces) shape(view, face.points.map((p) => onWall(p, side)), { depth: depth + i + 1, fill, stroke: fill, width: 0.8 });
      });
      view.text(wall[2], side.name, { ...NAMES[k] });
      view.line(point, onWall(point, side), fade(colors.bad, 0.85), 1.3, { dash: [4, 4], lift: 6 });
      view.dot(onWall(point, side), 4, colors.bad, { lift: 5 });
    });
    for (const object of OBJECTS) {
      const depth = view.project(object.center)[2];
      for (const { points, normal } of object.faces) shape(view, points, { depth, fill: view.shade(colors[object.color], normal), stroke: colors.stage, width: 0.7, cull: true });
    }
    view.dot(point, 7, colors.bad, { lift: 8 });
    view.flush();
  }

  function sentence() {
    if (!last) return "Each picture leaves out one number of the red point. The view from the top does not know y, the front does not know z, and the side does not know x. Any two of them know all three numbers.";
    const { name, hides } = VIEWS[last];
    const others = Object.values(VIEWS).filter((v) => v.name !== name).map((v) => v.name.toLowerCase());
    return `The ${name.toLowerCase()} view cannot change ${AXES[hides]}, because it does not show it. In the ${others[0]} and the ${others[1]} view, the point only moves along one line.`;
  }

  return {
    redraw: () => (dirty = true),
    frame() {
      const all = Object.values(views);
      if (dirty || all.some(({ view }) => view.dirty)) {
        for (const side of all) drawView(side);
        out.set(Object.fromEntries(AXES.map((name, i) => [name, num(point[i], 2)])));
        say(sentence());
      }
      if (dirty || space.dirty) drawSpace();
      dirty = space.dirty = false;
      for (const { view } of all) view.dirty = false;
    },
  };
}
