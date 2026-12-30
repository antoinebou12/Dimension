// Two pictures of a camera: the world around it from outside, and what it sees.

import { colors, fade } from "../../demos/js/view.js";
import { mulAdd, sub } from "../../demos/js/math.js";
import { FLOOR, drawSides, project, shape, visibleFaces } from "./scene.js";

/** Shows more of the world when the camera stands outside of the picture. */
export function fitCamera(view, place, [wide, high]) {
  const [x, y, z] = view.toView(place);
  // What is closer to us looks larger, see View.project.
  const larger = 1 / (1 - Math.max(0, z) / (5 * wide));
  view.fit = [Math.max(wide, Math.abs(x) * larger + 1.2), Math.max(high, Math.abs(y) * larger + 1.2)];
  view.resize();
}

/** The frustum with the objects. Parts that the camera does not see are gray. */
export function drawWorld(view, lib, now) {
  const { nearPlane, farPlane } = now;
  view.floor(FLOOR);
  shape(view, now.floor, { fill: fade(colors.s1, 0.16), depth: -5e3 });
  drawSides(view, nearPlane, farPlane, colors.s1);
  for (const object of now.objects) {
    const depth = view.project(object.center)[2];
    for (const { whole, seen, normal } of object.parts) {
      const all = seen.length === whole.length && seen.every((p, i) => Math.hypot(...sub(p, whole[i])) < 1e-4);
      if (!all) shape(view, whole, { depth, fill: view.shade(colors.shape, normal), stroke: colors.stage, width: 0.7, cull: true });
      // The part in the frustum has its color, and a dark edge where the frustum cuts it.
      shape(view, seen, { depth: depth + 0.01, fill: view.shade(colors[object.color], normal), stroke: all ? colors.stage : fade(colors.ink, 0.8), width: all ? 0.7 : 1.2, cull: true });
    }
  }
  drawPlanePicture(view, lib, now);
  const top = nearPlane.reduce((best, p) => (view.project(p)[1] < view.project(best)[1] ? p : best));
  // The name of the far plane stands below its lower edge, where no object hides it.
  const [p, q] = [...farPlane].sort((u, v) => u[1] - v[1]).slice(0, 2).sort((u, v) => view.project(u)[0] - view.project(v)[0]);
  const rises = view.project(q)[1] < view.project(p)[1];
  view.text(top, "near plane", { color: colors.s1, dx: 0, dy: -9, align: "center" });
  view.text(mulAdd(p, sub(q, p), 0.5), "far plane", { color: colors.s1, dx: rises ? 8 : -8, dy: 16, align: rises ? "left" : "right" });
}

/** The picture on the near plane, small and in its place. */
function drawPlanePicture(view, lib, now) {
  // The near plane lies in front of everything that it can hide, so it has one depth.
  const depth = view.project(now.onNear([0, 0]))[2];
  shape(view, now.nearPlane, { depth, fill: fade(colors.stage, 0.86) });
  shape(view, project(lib, now.both, now.floor).map(now.onNear), { depth, fill: fade(colors.s1, 0.16) });
  for (const face of visibleFaces(lib, now)) shape(view, face.corners.map(now.onNear), { depth, fill: view.shade(colors[face.color], face.normal) });
  shape(view, now.nearPlane, { depth, stroke: colors.s1, width: 2 });
}

const TILES = [];
for (let x = -FLOOR; x < FLOOR; x++)
  for (let z = -FLOOR; z < FLOOR; z++)
    if ((x + z) % 2 === 0) TILES.push(Float32Array.of(x, 0, z, x, 0, z + 1, x + 1, 0, z + 1, x + 1, 0, z));

/** Pixels from a place in the picture. */
export const pixel = (view, [x, y]) => [((x + 1) / 2) * view.width, ((1 - y) / 2) * view.height];

/** What the camera sees. The canvas needs the shape of the picture. */
export function drawPhoto(view, lib, now) {
  view.clear();
  const c = view.context;
  const fill = (corners, color, edge) => {
    c.beginPath();
    corners.forEach((p, i) => (i ? c.lineTo(...pixel(view, p)) : c.moveTo(...pixel(view, p))));
    c.closePath();
    c.fillStyle = color;
    c.fill();
    if (!edge) return;
    c.strokeStyle = edge;
    c.lineWidth = 1;
    c.lineJoin = "round";
    c.stroke();
  };
  if (now.floor.length > 2) fill(project(lib, now.both, now.floor), fade(colors.s1, 0.1));
  for (const tile of TILES) {
    const list = lib.clipToView(now.both, tile);
    if (!list.length) continue;
    const seen = lib.projectPoints(now.both, list);
    fill(Array.from({ length: seen.length / 4 }, (_, i) => [seen[4 * i], seen[4 * i + 1]]), fade(colors.s1, 0.12));
  }
  for (const face of visibleFaces(lib, now)) fill(face.corners, view.shade(colors[face.color], face.normal), colors.stage);
}
