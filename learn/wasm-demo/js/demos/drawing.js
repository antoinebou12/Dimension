// A part in 3D, and its three standard views on a sheet, connected by projection lines.

import { View, colors, fade } from "../view.js";
import { label } from "../plot.js";
import { PARTS, aim, corners, drawSolid, stroke } from "../solid.js";
import { caption, choice, controls, h, legend, readouts, stage } from "../ui.js";

const GAP = 22; // millimeters between the views
const TURN = Math.PI / 2;

export function mount(root, { DrawingPart }) {
  const kind = choice(root, "Part", PARTS, "bracket", () => load());
  const split = h("div", { class: "pair" });
  root.append(split);
  const [left, right] = [h("div"), h("div")];
  split.append(left, right);
  const view = new View(stage(left, "The part in 3D. Drag or use the arrow keys to turn it", "grab"), { yaw: 0.6, pitch: 0.45 });
  const sheet = new View(stage(right, "The front, top and side view with visible and hidden lines, dimensions and projection lines"), { flat: true });
  legend(root, [["ink", "Visible edge"], ["muted", "Hidden edge (dashed)"], ["s2", "The same corner in all pictures"]]);
  const say = caption(root);
  const bar = controls(root);
  const angle = bar.select("Projection", [["third", "Third angle (North America)"], ["first", "First angle (Europe, Asia)"]], "third", () => (fresh = true));
  const corner = bar.slider("Corner", { min: 1, max: 2, value: 1 }, () => (fresh = true));
  const hidden = bar.toggle("Hidden lines", true, () => (fresh = true));
  const looks = controls(root);
  looks.button("From the front", () => look(0, 0));
  looks.button("From above", () => look(0, TURN));
  looks.button("From the side", () => look(angle.value === "third" ? TURN : -TURN, 0));
  looks.button("From a corner", () => look(0.6, 0.45));
  const numbers = readouts(root, { size: "Width × height × depth", hidden: "Hidden lines on the sheet" });

  let part = null;
  let goal = null; // the direction to turn to
  let swing = matchMedia("(prefers-reduced-motion: reduce)").matches ? -1 : 0; // the slow turn at the start
  let spots = []; // pixels of the chosen corner on the sheet
  let places = null; // from millimeters on the sheet to pixels
  let fresh = true;

  function load() {
    part?.free();
    part = new DrawingPart(kind.value);
    const points = aim(view, part);
    corner.input.max = points.length;
    // Start with a corner at the back.
    corner.value = { bracket: 8, steps: 30, wedge: 10 }[kind.value];
    fresh = true;
  }

  function look(yaw, pitch) {
    swing = -1;
    // Take the short way around.
    const turns = Math.round((view.yaw - yaw) / (2 * Math.PI));
    goal = [yaw + 2 * Math.PI * turns, pitch];
  }
  view.canvas.addEventListener("pointerdown", () => ([goal, swing] = [null, -1]));
  view.canvas.addEventListener("keydown", () => ([goal, swing] = [null, -1]));

  // A click near a corner chooses it.
  let down = null;
  view.canvas.addEventListener("pointerdown", (e) => (down = [e.clientX, e.clientY]));
  view.canvas.addEventListener("pointerup", (e) => {
    if (!down || Math.hypot(e.clientX - down[0], e.clientY - down[1]) > 4) return;
    const box = view.canvas.getBoundingClientRect();
    const far = corners(view, part).map(([x, y]) => Math.hypot(e.clientX - box.left - x, e.clientY - box.top - y));
    const best = far.indexOf(Math.min(...far));
    if (far[best] > 25) return;
    corner.value = best + 1;
    fresh = true;
  });

  /** The sheet as numbers: three views with their corner, size and lines. */
  function readSheet(first) {
    const flat = part.sheet(first, GAP);
    const views = [];
    for (let i = 3; i < flat.length;) {
      const [x, y, width, height, count] = flat.subarray(i, i + 5);
      const lines = Array.from({ length: count }, (_, k) => flat.subarray(i + 5 + 5 * k, i + 10 + 5 * k));
      views.push({ x, y, width, height, lines });
      i += 5 + 5 * count;
    }
    return { extent: flat.subarray(0, 3), views };
  }

  function drawSheet() {
    const first = angle.value === "first";
    const { extent, views } = readSheet(first);
    const [front, top, side] = views;
    const c = sheet.context;
    sheet.clear();
    // Fit all views and the dimensions into the picture.
    const low = Math.min(front.y, top.y);
    const [wide, tall] = [side.x + side.width, Math.max(front.y + front.height, top.y + top.height) - low];
    const scale = Math.min((sheet.width - 62) / wide, (sheet.height - 78) / tall);
    const [x0, y0] = [(sheet.width - wide * scale) / 2 + 14, (sheet.height + tall * scale) / 2 + low * scale];
    places = (x, y) => [x0 + x * scale, y0 - y * scale];

    // The corner in all three views. A line at 45° leads the depth around the corner.
    const flat = part.spots(corner.value - 1, first, GAP);
    spots = [0, 2, 4].map((i) => places(flat[i], flat[i + 1]));
    const bend = [spots[2][0], spots[1][1]];
    const start = places(side.x, first ? -GAP : front.height + GAP);
    const away = side.width * scale;
    stroke(c, start, [start[0] + away, start[1] + (first ? away : -away)], fade(colors.muted, 0.6), 1);
    for (const [p, q] of [[spots[0], spots[1]], [spots[0], spots[2]], [spots[1], bend], [bend, spots[2]]]) stroke(c, p, q, fade(colors.s2, 0.75), 1.5);

    let dashed = 0;
    for (const { lines } of views) {
      for (const [ax, ay, bx, by, behind] of lines) {
        dashed += behind;
        if (!behind || hidden.checked) stroke(c, places(ax, ay), places(bx, by), behind ? colors.muted : colors.ink, behind ? 1.4 : 2, behind === 1);
      }
    }
    for (const [x, y] of spots) dot(c, x, y);

    const title = (v, name) => {
      const [x, y] = places(v.x + v.width, v.y + v.height);
      label(c, x, y - 7, name, { align: "right", light: true, color: colors.muted });
    };
    title(front, "Front");
    title(top, "Top");
    title(side, first ? "Left side" : "Right side");
    // Overall dimensions: the width at the outer side of the front view, the others at the left.
    dimension(c, places(0, first ? front.height : 0), places(front.width, first ? front.height : 0), first ? -24 : 18, extent[0]);
    dimension(c, places(0, 0), places(0, front.height), -14, extent[1]);
    dimension(c, places(0, top.y), places(0, top.y + top.height), -14, extent[2]);

    numbers.set({ size: `${Array.from(extent, (v) => Math.round(v)).join(" × ")} mm`, hidden: dashed });
    say(first
      ? "First angle: the part lies in front of the sheet and rolls over it. The view from above is below, and the view from the left is on the right."
      : "Third angle: the sheet lies between you and the part, like a glass box. The view from above is above, and the view from the right is on the right.");
  }

  function draw() {
    view.clear();
    drawSolid(view, part, { hidden: hidden.checked });
    const [x, y] = corners(view, part)[corner.value - 1];
    dot(view.context, x, y);
  }

  load();
  return {
    redraw: () => (fresh = true),
    frame(dt) {
      if (swing >= 0) {
        swing += dt;
        view.yaw = 0.6 + 0.45 * Math.sin(0.5 * swing);
        view.dirty = true;
      }
      if (goal) {
        const rate = 1 - Math.exp(-8 * dt);
        view.yaw += (goal[0] - view.yaw) * rate;
        view.pitch += (goal[1] - view.pitch) * rate;
        if (Math.hypot(goal[0] - view.yaw, goal[1] - view.pitch) < 1e-3) {
          [view.yaw, view.pitch] = goal;
          goal = null;
        }
        view.dirty = true;
      }
      if (fresh || sheet.dirty) drawSheet();
      if (fresh || view.dirty) draw();
      fresh = view.dirty = sheet.dirty = false;
    },
  };
}

function dot(c, x, y) {
  c.beginPath();
  c.arc(x, y, 5, 0, 7);
  c.strokeStyle = colors.stage;
  c.lineWidth = 3;
  c.stroke();
  c.fillStyle = colors.s2;
  c.fill();
}

/** A dimension line with arrows, `away` pixels below or beside the line from `p` to `q`. */
function dimension(c, p, q, away, value) {
  const upright = Math.abs(p[0] - q[0]) < 1;
  const shift = ([x, y]) => (upright ? [x + away, y] : [x, y + away]);
  const [a, b] = [shift(p), shift(q)];
  stroke(c, p, a, colors.line, 1);
  stroke(c, q, b, colors.line, 1);
  stroke(c, a, b, colors.muted, 1);
  const turn = Math.atan2(b[1] - a[1], b[0] - a[0]);
  for (const [[x, y], way] of [[a, turn], [b, turn + Math.PI]]) {
    c.beginPath();
    c.moveTo(x, y);
    c.lineTo(x + 7 * Math.cos(way + 0.35), y + 7 * Math.sin(way + 0.35));
    c.lineTo(x + 7 * Math.cos(way - 0.35), y + 7 * Math.sin(way - 0.35));
    c.fillStyle = colors.muted;
    c.fill();
  }
  const [x, y] = [(a[0] + b[0]) / 2, (a[1] + b[1]) / 2];
  label(c, x, y + 4, String(Math.round(value)), { align: "center", size: 12 });
}
