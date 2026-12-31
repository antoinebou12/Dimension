// How fast, and how strongly, an arm can move its hand in each direction.

import { drawArm, ellipsoid, partsOf, rowsOf } from "../arm-parts.js";
import { poseList, up } from "../robot.js";
import { caption, choice, digits, h, legend, readouts, stage } from "../ui.js";
import { View, colors, draggable, mix, rgb } from "../view.js";
import { length, mulAdd, scale } from "../math.js";

/** Meters in the picture for 1 m/s, and for 1 N. */
const SCALE = { speed: 0.42, force: 0.028 };
/** The longest half axis that fits into the picture. */
const MOST = 0.62;
const [COLUMNS, ROWS] = [130, 250];
const PLANE = { far: 0.98, low: -0.62, high: 1.32 };

export function mount(root, { SerialArm }) {
  const kind = choice(root, "Ellipsoid", [["speed", "Speed"], ["force", "Force"]], "speed", () => (dirty = true));
  const side = root.appendChild(h("div", { class: "main-side" }));
  const left = side.appendChild(h("div"));
  const right = side.appendChild(h("div"));
  const view = new View(stage(left, "An arm with an ellipsoid around its hand. Drag the hand", "tall"), { target: [0.1, 0.42, 0], fit: [1.15, 0.92], yaw: 0.5, pitch: 0.25 });
  legend(left, [["s2", "Ellipsoid of the hand"], ["s3", "Hand, drag it"]]);
  const map = new View(stage(right, "Map of the measure in the plane of the arm. Drag the hand", "tall"), { target: [0.5 * PLANE.far, 0.5 * (PLANE.low + PLANE.high), 0], fit: [0.52, 1.0], flat: true });
  right.append(h("div", { class: "reach-scale" }, h("span", {}, "stuck"), h("i"), h("span", {}, "moves well")));
  const say = caption(root);
  const numbers = readouts(root, { long: "Longest axis", short: "Shortest axis", measure: "Volume w = σ₁σ₂σ₃" });

  const arm = new SerialArm("elbow");
  const rows = rowsOf(arm);
  const values = SerialArm.measureMap(COLUMNS, ROWS, PLANE.far, PLANE.low, PLANE.high);
  const largest = values.reduce((m, v) => (v > m ? v : m), 0);
  const picture = document.createElement("canvas");
  let positions = [0.5, 1.0, -1.35];
  let dirty = true;

  const hand = () => poseList(arm.frames(positions)).at(-1).slice(0, 3);
  function move(to) {
    positions = [...arm.reach(positions, ...to, 60)];
    dirty = true;
  }

  draggable(view, () => [{ at: up(hand()), reach: 45, move: ([x, y, z]) => move([x, -z, y]) }]);
  draggable(map, () => {
    const [x, y, z] = hand();
    return [{ at: [Math.hypot(x, y), z, 0], reach: 400, move: ([r, height]) => {
      const turn = Math.atan2(y, x);
      const far = Math.max(0, r);
      move([far * Math.cos(turn), far * Math.sin(turn), height]);
    } }];
  });

  /** The colors of the map, new for each theme. */
  function paint() {
    picture.width = COLUMNS;
    picture.height = ROWS;
    const c = picture.getContext("2d");
    const image = c.createImageData(COLUMNS, ROWS);
    values.forEach((value, i) => {
      if (Number.isNaN(value)) return;
      const [column, row] = [i % COLUMNS, ROWS - 1 - Math.floor(i / COLUMNS)];
      const t = Math.sqrt(value / largest);
      // Lines of equal value, like the heights on a map.
      const step = Math.floor(8 * t) !== Math.floor(8 * t - 0.09);
      const color = rgb(mix(mix(colors["seq-0"], colors["seq-1"], t), colors.stage, step && t < 0.97 ? 0.28 : 0));
      image.data.set([...color, 255], 4 * (row * COLUMNS + column));
    });
    c.putImageData(image, 0, 0);
  }

  function drawMap() {
    map.clear();
    const [x0, y0] = map.project([0, PLANE.high, 0]);
    const [x1, y1] = map.project([PLANE.far, PLANE.low, 0]);
    map.push(-1e5, (c) => c.drawImage(picture, x0, y0, x1 - x0, y1 - y0));
    map.line([0, PLANE.low, 0], [0, PLANE.high, 0], colors.muted, 2, { dash: [6, 5] });
    map.text([0, PLANE.high, 0], "Axis of the waist", { dx: 8, dy: 14, color: colors.muted });
    const frames = poseList(arm.frames(positions));
    const flat = frames.slice(1).map(([x, y, z], i) => [i ? Math.hypot(x, y) : 0, z, 0]);
    // The elbow can be on the other side of the axis than the hand.
    const [hx, hy] = frames[3];
    const [ex, ey] = frames[2];
    if (hx * ex + hy * ey < 0) flat[1][0] *= -1;
    map.path([[0, 0, 0], ...flat], colors.ink, 3, { lift: 2 });
    for (const p of flat.slice(0, 2)) map.dot(p, 5, colors.ink, { lift: 3 });
    map.dot(flat[2], 8, colors.s3, { lift: 4 });
    map.flush();
  }

  function draw() {
    const [axes, sizes] = split(arm.ellipsoid(positions));
    const force = kind.value === "force";
    const real = force ? sizes.map((s) => 1 / Math.max(s, 1e-9)) : sizes;
    const shown = real.map((s) => Math.max(0.006, Math.min(MOST, s * SCALE[kind.value])));
    const at = up(hand());
    view.clear();
    view.floor(1.5, 0.25);
    const frames = poseList(arm.frames(positions));
    drawArm(view, partsOf(frames, rows, positions), mix(colors.shape, colors.ink, 0.15), { size: 0.055 });
    const own = axes.map(up);
    ellipsoid(view, at, own, shown, colors.s2, { alpha: 0.3 });
    own.forEach((axis, k) => view.line(mulAdd(at, axis, -shown[k]), mulAdd(at, axis, shown[k]), mix(colors.s2, colors.ink, 0.25), 2, { lift: 1 }));
    view.dot(at, 8, colors.s3, { lift: 6 });
    view.flush();

    const unit = force ? "N per N·m" : "m/s per rad/s";
    const [long, short] = [Math.max(...real), Math.min(...real)];
    numbers.set({
      long: long > 1e4 ? "no end" : `${digits(long, 2)} ${unit}`,
      short: `${digits(short < 1e-4 ? 0 : short, 2)} ${unit}`,
      measure: digits(sizes[0] * sizes[1] * sizes[2] < 1e-6 ? 0 : sizes[0] * sizes[1] * sizes[2], 2),
    });
    const [x, y] = hand();
    const stuck = sizes[2] < 0.07;
    const over = Math.hypot(x, y) < 0.09;
    const why = over ? "The hand is above the waist, so turning the waist does not move it sideways any more." : "The elbow is almost straight, or folded, so the hand can hardly move along the forearm.";
    if (stuck) say(`${why} ${force ? "But in this direction the arm holds a large load with little effort, like your leg when you stand." : "The ellipsoid is flat. This is a singular pose."}`);
    else say(force
      ? "Long means strong. With the same torque in the joints, the hand can push hard in this direction, but there it is slow."
      : "Long means fast. If the joints turn with a total speed of 1 rad/s, the hand gets to the surface of the ellipsoid.");
  }

  paint();
  return {
    redraw() {
      paint();
      dirty = true;
    },
    frame() {
      if (!dirty && !view.dirty && !map.dirty) return;
      draw();
      drawMap();
      dirty = view.dirty = map.dirty = false;
    },
  };
}

/** Three axes, and then three sizes. */
function split(flat) {
  const axes = [0, 1, 2].map((k) => [...flat.subarray(3 * k, 3 * k + 3)]);
  return [axes.map((axis) => scale(axis, 1 / (length(axis) || 1))), [...flat.subarray(9, 12)]];
}
