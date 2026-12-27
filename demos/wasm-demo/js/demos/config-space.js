// The same pose twice: as an arm in a room, and as one point on the map of its two angles.

import { View, colors, draggable, mix } from "../view.js";
import { caption, controls, h, legend, readouts } from "../ui.js";
import { AngleMap, MAP_VIEW, ROOM_VIEW, degrees, drawArm, drawFoot, drawObstacles, flatten, obstacleHandles } from "../arm-map.js";

const OBSTACLES = () => [{ at: [1.05, 1.0], radius: 0.25 }, { at: [1.1, -0.75], half: [0.45, 0.12] }, { at: [-1.0, 0.75], radius: 0.2 }];
const ROOM = [1.75, 1.75];

export function mount(root, { ArmMap }) {
  const obstacles = OBSTACLES();
  const map = new ArmMap(flatten(obstacles));
  const pair = h("div", { class: "pair" });
  root.append(pair);
  const canvas = (label) => {
    const el = h("canvas", { class: "stage square", role: "img", "aria-label": label });
    pair.append(el);
    return el;
  };
  const room = new View(canvas("The arm among three obstacles. Drag its hand or an obstacle."), ROOM_VIEW);
  const chart = new View(canvas("The map of the two angles. Drag the dot."), MAP_VIEW);
  const angles = new AngleMap(chart, map);
  legend(root, [["s1", "The arm, and the dot of its pose"], ["shape", "The other way to bring the hand to the same place"]]);
  const say = caption(root);
  const bar = controls(root);
  const turn = (label, low, high, value) => bar.slider(label, { min: Math.ceil((180 * low) / Math.PI), max: Math.floor((180 * high) / Math.PI), value, format: (v) => `${v}°`.replace("-", "−") }, () => read());
  const [x0, x1, y0, y1] = map.limits();
  const [first, second] = [turn("Angle of the shoulder", x0, x1, -15), turn("Angle of the elbow", y0, y1, 60)];
  bar.button("Other elbow", () => take(other()));
  const numbers = readouts(root, { pose: "The dot", hand: "The hand", room: "Free space around the arm" });

  let pose = [0, 0];
  let dirty = true;

  function read() {
    pose = [first.value, second.value].map((v) => (v * Math.PI) / 180);
    dirty = true;
  }

  function take(next) {
    pose = angles.inside(next);
    [first.value, second.value] = pose.map((v) => (180 * v) / Math.PI);
    dirty = true;
  }

  /** The pose with the elbow on the other side. */
  function other() {
    const [, , x, y] = map.joints(...pose);
    const flat = map.reach(x, y);
    return pose[1] > 0 ? [flat[0], flat[1]] : [flat[2], flat[3]];
  }

  const inside = ([x, y]) => x >= x0 && x <= x1 && y >= y0 && y <= y1;

  function follow([x, y]) {
    const flat = map.reach(x, y);
    // The elbow stays on its side, so that the arm does not jump.
    const two = [[flat[0], flat[1]], [flat[2], flat[3]]];
    take(two[pose[1] < 0 ? 0 : 1]);
  }

  function draw() {
    const joints = map.joints(...pose);
    const [space, hit] = map.clearance(...pose);
    const touches = space <= 0;
    const twin = other();
    const possible = inside(twin) && Math.abs(pose[1]) > 0.02;

    room.clear();
    drawObstacles(room, obstacles);
    drawFoot(room, map.radius);
    if (possible) drawArm(room, map.joints(...twin), map.radius, colors.shape, { alpha: 0.6, lift: 1 });
    drawArm(room, joints, map.radius, colors.s1, { lift: 2 });
    room.dot([joints[2], joints[3], 0], 6, touches ? colors.bad : colors.ink, { lift: 3 });
    room.flush();

    chart.clear();
    angles.draw();
    if (possible) chart.dot([...twin, 0], 7, mix(colors.shape, colors.ink, 0.25), { lift: 1 });
    chart.dot([...pose, 0], 9, colors.s1, { lift: 2 });
    chart.flush();

    say(touches
      ? `The arm touches obstacle ${"ABC"[hit]}. On the map, the dot is inside of the region ${"ABC"[hit]}.`
      : "Nothing is in the way. The dot is in the free part of the map.");
    numbers.set({
      pose: pose.map(degrees).join(" and "),
      hand: `x ${joints[2].toFixed(2)} m, y ${joints[3].toFixed(2)} m`.replaceAll("-", "−"),
      room: touches ? "none" : `${(100 * space).toFixed(0)} cm`,
    });
  }

  draggable(room, () => {
    const joints = map.joints(...pose);
    return [
      { at: [joints[2], joints[3], 0], move: follow },
      ...obstacleHandles(obstacles, ROOM, () => {
        map.setObstacles(flatten(obstacles));
        angles.changed();
      }),
    ];
  });
  draggable(chart, () => [{ at: [...pose, 0], reach: 1e4, move: take }]);
  read();
  return {
    redraw() {
      angles.paint();
      draw();
    },
    frame() {
      const more = angles.work();
      if (more || dirty || room.dirty || chart.dirty) draw();
      dirty = room.dirty = chart.dirty = false;
    },
  };
}
