// A sheet that a net of 64 points pulls on. The color shows how strong the chosen point pulls.

import { View, colors, draggable, mix } from "../view.js";
import { table } from "../fields.js";
import { groups, netLines } from "../spline-net.js";
import { Surface, skin } from "../surface.js";
import { dot, sub } from "../math.js";
import { caption, choice, controls, readouts, stage } from "../ui.js";
import { percent } from "../mesh.js";

const DEGREES = [["1", "Degree 1"], ["2", "Degree 2"], ["3", "Degree 3"], ["7", "Bézier"]];
const NETS = [["hill", "Hill"], ["wave", "Wave"], ["flat", "Flat"]];
const NET = 8;
/** Triangles in each direction, at least. */
const FINE = 60;
const HIGHEST = 4;
const SEAM = 40;

export function mount(root, { SplineSheet }) {
  const degree = choice(root, "Kind of sheet", DEGREES, "3", () => load(true));
  const view = new View(stage(root, "A curved sheet in space below a net of 64 points", "tall"), { target: [0, 0.45, 0], fit: [4.7, 3.4], yaw: 0.55, pitch: 0.5 });
  const surface = new Surface(view);
  const say = caption(root);
  const row = controls(root);
  const net = row.select("Net", NETS, "hill", () => load());
  const point = row.slider("Orange point", { min: 1, max: NET * NET, value: 19 }, () => choose(point.value - 1));
  const height = row.slider("Its height", { min: -HIGHEST, max: HIGHEST, step: 0.05, value: 0, format: (v) => v.toFixed(2).replace("-", "−") }, () => move());
  const weight = row.slider("Its weight", { min: 0.1, max: 10, step: 0.1, value: 1, format: (v) => v.toFixed(1) }, () => move());
  const lines = row.toggle("Show the net", true, () => (view.dirty = true));
  const out = readouts(root, { pieces: "Pieces", share: "The orange point moves", most: "Its strongest pull" });

  let sheet = null;
  let points = [];
  let chosen = 18;
  let seams = [];

  function load(keep = false) {
    sheet?.free();
    // Every seam is on a row of corners, so that folds stay sharp.
    const pieces = NET - Number(degree.value);
    sheet = new SplineSheet(net.value, Number(degree.value), pieces * Math.ceil(FINE / pieces) + 1);
    if (keep) points.forEach((p, i) => sheet.setPoint(i, ...p));
    choose(chosen);
    change();
  }

  function choose(index) {
    chosen = index;
    points = groups(sheet.points(), 4);
    point.value = index + 1;
    [height.value, weight.value] = [points[index][1], points[index][3]];
    color();
  }

  function move() {
    const [x, , z] = points[chosen];
    sheet.setPoint(chosen, x, height.value, z, weight.value);
    points = groups(sheet.points(), 4);
    change();
  }

  /** After a change of the shape. */
  function change() {
    surface.setSkin(skin(sheet));
    const flat = groups(sheet.seams(SEAM), 3);
    seams = groups(flat, SEAM);
    color();
  }

  function color() {
    const pulls = sheet.pulls(chosen);
    const most = pulls.reduce((a, b) => Math.max(a, b), 0);
    surface.setValues(pulls.map((pull) => pull / most));
    const pieces = NET - Number(degree.value);
    const share = sheet.share(chosen);
    out.set({ pieces: pieces * pieces, share: `${percent(share)} of the sheet`, most: percent(most) });
    say(pieces === 1
      ? "The whole sheet is one piece. Every point pulls everywhere, so each change moves all of it."
      : `The sheet has ${pieces} × ${pieces} pieces. Where it is blue, the orange point has no pull at all.`);
    view.dirty = true;
  }

  function draw() {
    view.clear();
    const base = mix(colors.stage, colors.s1, 0.42);
    surface.draw({
      palette: table(base, mix(base, colors.s2, 0.75), colors.s2),
      ways: [
        ...seams.map((way) => ({ points: way, color: mix(colors.ink, base, 0.35), width: 1.3 })),
        ...(lines.checked ? netLines(points, NET) : []).map((way) => ({ points: way, color: colors.muted, width: 1 })),
      ],
    });
    if (lines.checked) {
      points.forEach((p, i) => view.dot(p.slice(0, 3), i === chosen ? 7 : 3.5, i === chosen ? colors.s2 : colors.ink, { lift: i === chosen ? 1 : 0 }));
    }
    view.flush();
  }

  draggable(view, () => points.map((p, i) => {
    const place = p.slice(0, 3);
    const up = sub(view.fromView([0, 1, 0]), [0, 0, 0]);
    let first = null;
    return {
      at: place,
      reach: lines.checked ? 16 : 0,
      move(to) {
        // How far the pointer went up on the screen, as a height in space.
        const shift = dot(sub(to, place), up) / Math.max(0.25, up[1]);
        if (first === null) {
          first = shift;
          choose(i);
          return;
        }
        height.value = Math.max(-HIGHEST, Math.min(HIGHEST, place[1] + shift - first));
        move();
      },
    };
  }));
  load();
  return {
    redraw: draw,
    frame() {
      if (view.dirty) draw();
      view.dirty = false;
    },
  };
}
