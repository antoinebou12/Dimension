// A sticker on a duck: click to place it, turn and scale it, and look at the box that throws it.

import { count } from "../mesh.js";
import { add, axisAngle, cross, normalize, rotate, scale } from "../math.js";
import { SHAPE_VIEW, clickable, picker } from "../surface.js";
import { Textured } from "../textured.js";
import { caption, controls, h, legend, readouts, stage } from "../ui.js";
import { View, colors } from "../view.js";

export function mount(root, { decalWearProject, pickSurface, surfaceShape }) {
  const view = new View(stage(root, "A duck with a sticker on it and the box that throws it", "grab"), SHAPE_VIEW);
  legend(root, [["s1", "Box of the projector"], ["ink", "Triangles that the box has cut"]]);
  const say = caption(root);
  const row = controls(root);
  const change = () => place();
  const size = row.slider("Size", { min: 0.15, max: 0.8, step: 0.01, value: 0.42, format: (v) => v.toFixed(2) }, change);
  const turn = row.slider("Turn", { min: -180, max: 180, step: 1, value: -12, format: (v) => `${v}°` }, change);
  const depth = row.slider("Depth of the box", { min: 0.05, max: 1.2, step: 0.01, value: 0.4, format: (v) => v.toFixed(2) }, change);
  const angle = row.slider("Largest angle", { min: 10, max: 180, step: 5, value: 80, format: (v) => `${v}°` }, change);
  const shown = row.toggle("Box and triangles", true, () => (dirty = true));
  const out = readouts(root, { model: "Triangles of the model", hit: "Triangles in the box", pieces: "Pieces of the decal" });

  const mesh = surfaceShape("duck", 0.09);
  const drawer = new Textured();
  const [body, decal, edges] = [drawer.layer(), drawer.layer(), drawer.layer()];
  const positions = mesh.positions;
  body.set(positions, new Float32Array((2 * positions.length) / 3), mesh.indices);
  decal.picture(sticker());
  const pick = picker(view, pickSurface);
  let at = pick.onScreen(mesh, -0.05, -0.32) ?? pick.anywhere(mesh);
  let corners = [];
  let dirty = true;

  function axes() {
    const { normal } = at;
    const world = Math.abs(normal[1]) > 0.95 ? [1, 0, 0] : [0, 1, 0];
    const up = rotate(axisAngle(normal, (-turn.value * Math.PI) / 180), normalize(cross(cross(normal, world), normal)));
    return [normalize(cross(up, normal)), up, normal];
  }

  function place() {
    const [right, up, normal] = axes();
    const half = [size.value, size.value, depth.value];
    const pieces = decalWearProject(mesh, new Float32Array(at.place), new Float32Array(normal), new Float32Array(up), new Float32Array(half), angle.value);
    const [points, uvs, triangles] = [pieces.positions(), pieces.uvs(), pieces.triangles()];
    decal.set(points, uvs, triangles);
    const pairs = [];
    for (let i = 0; i < triangles.length; i += 3) for (let k = 0; k < 3; k++) pairs.push(triangles[i + k], triangles[i + ((k + 1) % 3)]);
    edges.edges(points, uvs, pairs);
    out.set({ model: count(mesh.indices.length / 3), hit: count(pieces.sources), pieces: count(triangles.length / 3) });
    pieces.free();
    corners = Array.from({ length: 8 }, (_, i) =>
      [right, up, normal].reduce((p, axis, k) => add(p, scale(axis, (i & (1 << k) ? 1 : -1) * half[k])), at.place));
    say(angle.value > 120 && depth.value > 0.7
      ? "The box is so deep, and the largest angle so wide, that the sticker also lands on the other side of the duck."
      : "Click on the duck to put the sticker somewhere else. The box cuts the triangles, and the pieces inside get the picture.");
    dirty = true;
  }

  clickable(view, (event) => {
    const found = pick.under(mesh, event);
    if (!found) return;
    at = found;
    place();
  });

  function color() {
    body.tint(() => colors.shape);
    dirty = true;
  }

  function draw() {
    view.clear();
    const parts = [{ layer: body }, { layer: decal, lift: 0.0015 }];
    if (shown.checked) parts.push({ layer: edges, lift: 0.003, color: colors.ink, width: 1, alpha: 0.7 });
    drawer.draw(view, parts);
    if (shown.checked) {
      for (let i = 0; i < 8; i++) for (const bit of [1, 2, 4]) if (!(i & bit)) view.line(corners[i], corners[i | bit], colors.s1, 1.5);
      view.arrow(add(at.place, scale(at.normal, depth.value + 0.35)), scale(at.normal, -0.35), colors.s1, 2);
    }
    view.flush();
    dirty = false;
  }

  color();
  place();
  return {
    redraw: color,
    frame() {
      if (dirty || view.dirty) {
        view.dirty = false;
        draw();
      }
    },
  };
}

/** A round sticker. Its corners are empty. */
function sticker() {
  const canvas = h("canvas", { width: 512, height: 512 });
  const c = canvas.getContext("2d");
  const disc = (radius, color) => {
    c.beginPath();
    c.arc(256, 256, radius, 0, 7);
    c.fillStyle = color;
    c.fill();
  };
  disc(250, "#ffffff");
  disc(232, "#e2572b");
  disc(170, "#ffffff");
  c.beginPath();
  for (let i = 0; i < 10; i++) {
    const [r, a] = [i % 2 ? 66 : 152, (i * Math.PI) / 5 - Math.PI / 2];
    c.lineTo(256 + r * Math.cos(a), 256 + r * Math.sin(a));
  }
  c.closePath();
  c.fillStyle = "#2a78d6";
  c.fill();
  return canvas;
}
