// One step of the character from above: go until something is in the way, drop the part of the way that
// leads into it, and go on with the rest.

import { View, colors, fade } from "../view.js";
import { caption, choice, digits, player, readouts, stage } from "../ui.js";
import { axisAngle, clamp, dot, rotate, scale, sub } from "../math.js";

const RADIUS = 0.3;
const HEIGHT = 0.92;
/** Walls from above: middle, half of the sides, and the angle. The map has z downward. */
const PLACES = {
  wall: { name: "A wall", from: [-1.6, 0.9], to: [1.5, -0.9], walls: [[0.6, -0.4, 1.8, 0.12, -0.25]] },
  corner: { name: "A corner", from: [-1.7, 0.2], to: [1.9, -1.0], walls: [[0.2, -0.75, 1.9, 0.12, 0], [1.4, 0.3, 0.12, 1.1, 0]] },
  narrow: { name: "A narrow corner", from: [-1.6, 0.1], to: [1.9, 0.2], walls: [[0.55, -0.62, 1.5, 0.12, 0.42], [0.55, 0.72, 1.5, 0.12, -0.42]] },
};

export function mount(root, { WorldLab }) {
  const place = choice(root, "What is in the way", Object.entries(PLACES).map(([id, { name }]) => [id, name]), "corner", () => load());
  const canvas = stage(root, "A character from above that slides along walls. Drag the end of its way.");
  const steps = player(root, { label: "Step", interval: 1.1, onChange: () => (dirty = true) });
  const say = caption(root);
  const numbers = readouts(root, { wished: "Wanted way", went: "Way so far", lost: "Lost at walls" });
  const view = new View(canvas, { flat: true, target: [0, 0, 0], fit: [2.7, 1.45] });
  let lab = null;
  let end = [0, 0];
  let path = [];
  let dirty = true;
  const flat = ([x, , z]) => [x, -z, 0];
  const { max, hypot } = Math;

  function load() {
    lab?.free();
    lab = new WorldLab();
    const { walls, to } = PLACES[place.value];
    for (const [x, z, a, b, angle] of walls) lab.addBody("box", [a, 1, b], [x, 1, z], axisAngle([0, 1, 0], angle), 0);
    end = [...to];
    steps.restart();
    solve();
  }

  function solve() {
    const [x, z] = PLACES[place.value].from;
    const from = [x, HEIGHT, z];
    const way = [end[0] - x, 0, end[1] - z];
    const numbers = [...lab.slide(from, way)];
    path = [{ at: from, left: way }];
    const planes = [];
    let left = way;
    for (let i = 0; i + 3 < numbers.length; i += 9) {
      const [at, point, normal] = [0, 3, 6].map((k) => numbers.slice(i + k, i + k + 3));
      const before = path.at(-1);
      const went = sub(at, before.at);
      left = sub(left, went);
      before.to = at;
      path.push({ at, point, normal, ahead: left });
      planes.push(normal);
      // What is left is what the next part of the picture starts with.
      const next = numbers.slice(i + 9, i + 12);
      const goal = i + 12 < numbers.length ? next : numbers.slice(-3);
      const rest = sub(goal, at);
      const along = hypot(...rest) > 1e-4 ? scale(rest, 1 / hypot(...rest)) : [0, 0, 0];
      left = scale(along, max(0, dot(left, along)));
      path.at(-1).left = left;
    }
    path.push({ at: numbers.slice(-3), last: true });
    steps.setMax(path.length - 1);
    dirty = true;
  }

  function draw() {
    const now = Math.min(steps.step, path.length - 1);
    const { walls, from } = PLACES[place.value];
    const spot = path[now];
    view.clear();
    for (const [x, z, a, b, angle] of walls) {
      const corners = [[-a, -b], [a, -b], [a, b], [-a, b]].map(([u, v]) => {
        const [p, , q] = rotate(axisAngle([0, 1, 0], angle), [u, 0, v]);
        return flat([x + p, 0, z + q]);
      });
      view.polygon(corners, { fill: fade(colors.muted, 0.35), stroke: colors.ink, width: 1.5, lift: -6 });
    }
    const goal = [end[0], 0, end[1]];
    view.line(flat([from[0], 0, from[1]]), flat(goal), fade(colors.muted, 0.7), 1.5, { dash: [5, 5], lift: -5 });
    view.dot(flat(goal), 7, colors.muted, { lift: 8 });
    const circle = (at, options) => view.polygon(Array.from({ length: 48 }, (_, i) => {
      const angle = (Math.PI * i) / 24;
      return [at[0] + RADIUS * Math.cos(angle), -at[2] + RADIUS * Math.sin(angle), 0];
    }), options);
    for (let i = 0; i < now; i++) {
      circle(path[i].at, { stroke: fade(colors.s1, 0.45), width: 1.5, lift: -3 });
      view.line(flat(path[i].at), flat(path[i + 1].at), colors.s1, 3, { lift: -2 });
    }
    circle(spot.at, { fill: fade(colors.s1, 0.75), stroke: colors.s1, width: 2 });
    if (spot.normal) {
      const [p, ahead] = [flat(spot.at), spot.ahead];
      view.arrow(flat(spot.point), flat(scale(spot.normal, 0.5)), colors.s3, 3, 5);
      if (hypot(...ahead) > 0.02) view.arrow(p, flat(ahead), fade(colors.s2, 0.45), 2.5, 4);
      if (hypot(...spot.left) > 0.02) view.arrow(p, flat(spot.left), colors.s2, 3, 6);
    } else if (!spot.last) {
      view.arrow(flat(spot.at), flat(spot.left), colors.s2, 3, 6);
    }
    view.flush();
    let went = 0;
    for (let i = 0; i < now; i++) went += hypot(...sub(path[i + 1].at, path[i].at));
    const wished = hypot(...path[0].left);
    const total = path.slice(1).reduce((sum, p, i) => sum + hypot(...sub(p.at, path[i].at)), 0);
    numbers.set({ wished: `${digits(wished, 3)} m`, went: `${digits(went, 3)} m`, lost: `${digits(max(0, wished - total), 3)} m` });
    say(now === 0 ? "The orange arrow is the wanted way. A sweep tells how far it is free."
      : spot.last ? "Nothing is left of the way, or nothing is in the way anymore. The character stands here at the end of the step."
        : hypot(...spot.left) > 0.02 ? "Something is here, and the green arrow is its normal. The faint arrow is the rest of the way. Only the part along the wall stays."
          : "Every direction that is left leads into a wall. The character stops.");
  }

  let held = false;
  const move = (e) => {
    const [x, y] = view.unproject(e, [0, 0, 0]);
    end = [clamp(x, -2.5, 2.5), clamp(-y, -1.35, 1.35)];
    solve();
  };
  canvas.addEventListener("pointerdown", (e) => {
    const [x, y] = view.unproject(e, [0, 0, 0]);
    held = Math.hypot(x - end[0], -y - end[1]) < 0.4;
    if (held) canvas.setPointerCapture(e.pointerId);
  });
  canvas.addEventListener("pointermove", (e) => held && move(e));
  const stop = () => (held = false);
  canvas.addEventListener("pointerup", stop);
  canvas.addEventListener("pointercancel", stop);
  canvas.style.cursor = "grab";

  load();
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      steps.tick(dt);
      if (dirty || view.dirty) draw();
      dirty = view.dirty = false;
    },
  };
}
