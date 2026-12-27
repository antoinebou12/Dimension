// RRT-Connect: two trees grow through the map of the angles until they meet.

import { View, colors, draggable, mix } from "../view.js";
import { groups, strokePath, strokePieces } from "../fields.js";
import { caption, controls, digits, h, legend, player, readouts } from "../ui.js";
import { AngleMap, MAP_VIEW, ROOM_VIEW, drawArm, drawFoot, drawObstacles, flatten, obstacleHandles } from "../arm-map.js";

const OBSTACLES = () => [{ at: [1.1, 0.95], radius: 0.25 }, { at: [1.1, -0.75], half: [0.45, 0.12] }, { at: [-0.95, 0.8], radius: 0.25 }];
const ROOM = [1.75, 1.75];
/** After this many rounds, there is most likely no way. */
const MOST = 6000;
/** Poses for each step of the player. */
const EACH = 3;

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
  const room = new View(canvas("The arm on its way from the start to the goal"), ROOM_VIEW);
  const chart = new View(canvas("The map of the angles with both trees and the path"), MAP_VIEW);
  const angles = new AngleMap(chart, map);
  legend(root, [["s1", "Start and its tree"], ["seq-1", "Goal and its tree"], ["ink", "The path"]]);
  const say = caption(root);
  const steps = player(root, { label: "Step", interval: 0.05, onChange: () => (dirty = true) });
  const bar = controls(root);
  const length = bar.slider("Longest step", { min: 3, max: 40, value: 10, format: (v) => `${v}°` }, () => search());
  const tries = bar.slider("Tries of a shortcut", { min: 0, max: 200, step: 5, value: 0 }, () => shorten());
  const hide = bar.toggle("Hide the map, as for the planner", false, () => {
    angles.hidden = hide.checked;
    dirty = true;
  });
  bar.button("Other random numbers", () => {
    seed++;
    steps.restart();
    search();
  });
  const numbers = readouts(root, { poses: "Poses in both trees", raw: "Path of the trees", short: "Path after the shortcuts" });

  let seed = 1;
  let ends = [[1.55, 0.35], [-0.12, 0.25]];
  let dirty = true;
  let found = null;
  let branches = [];
  let raw = [];
  let path = [];
  let run = 0;
  let problem = "";

  function search() {
    found?.free();
    found = null;
    [branches, raw, path] = [[], [], []];
    problem = "";
    try {
      found = map.search(Float64Array.from(ends[0]), Float64Array.from(ends[1]), (length.value * Math.PI) / 180, seed);
      if (!found.grow(MOST)) problem = `No way after ${MOST.toLocaleString("en")} rounds. RRT-Connect never knows for sure that there is none.`;
      branches = groups(found.branches(), 5);
      raw = groups(found.path(), 2);
    } catch {
      problem = "The arm touches something at the start or at the goal. Move it, or move the obstacle.";
    }
    shorten(true);
  }

  /** The shortcuts always begin with the path of the trees, so the same number gives the same path. */
  function shorten(fresh = false) {
    if (found && raw.length) {
      if (!fresh) {
        found.free();
        found = map.search(Float64Array.from(ends[0]), Float64Array.from(ends[1]), (length.value * Math.PI) / 180, seed);
        found.grow(MOST);
      }
      const before = found.length;
      found.shorten(tries.value);
      path = groups(found.path(), 2);
      numbers.set({ poses: branches.length + 2, raw: turned(before), short: tries.value ? turned(found.length) : "–" });
    } else {
      numbers.set({ poses: branches.length ? branches.length + 2 : "–", raw: "–", short: "–" });
    }
    run = 0;
    const last = Math.ceil(branches.length / EACH);
    steps.setMax(last, fresh ? last : steps.step);
    dirty = true;
  }

  const turned = (radians) => `${digits((180 * radians) / Math.PI)}°`;

  function draw() {
    const shown = steps.step * EACH;
    const done = shown >= branches.length;
    const color = [colors.s1, colors["seq-1"]];
    room.clear();
    drawObstacles(room, obstacles);
    drawFoot(room, map.radius);
    ends.forEach((pose, i) => {
      const joints = map.joints(...pose);
      drawArm(room, joints, map.radius, color[i], { alpha: 0.35, lift: i });
      room.dot([joints[2], joints[3], 0], 6, color[i], { lift: 5 });
      room.text([joints[2], joints[3], 0], ["start", "goal"][i], { dx: 0, dy: -12, align: "center" });
    });
    chart.clear();
    angles.draw();
    for (const tree of [0, 1]) {
      const own = branches.slice(0, shown).filter(([which]) => which === tree);
      strokePieces(chart, own.map(([, a, b, c, d]) => [a, b, c, d]), color[tree], 1.4, { lift: 1 });
      for (const [, a, b] of own) chart.dot([a, b, 0], 2, color[tree], { ring: false, lift: 1.5 });
    }
    ends.forEach((pose, i) => {
      chart.dot([...pose, 0], 8, color[i], { lift: 10 });
      chart.text([...pose, 0], ["start", "goal"][i], { dx: 12, dy: -10 });
    });
    let pose = null;
    if (done && path.length) {
      if (tries.value) strokePath(chart, raw, mix(colors.stage, colors.ink, 0.35), 2, { lift: 2, dash: [5, 5] });
      strokePath(chart, path, colors.ink, 3, { lift: 3 });
      // The hand waits a moment at both ends.
      pose = found.along(Math.min(1, Math.max(0, 1.2 * run - 0.1)));
      strokePath(room, trace(), mix(colors.stage, colors.ink, 0.6), 2, { lift: 3 });
    } else if (shown > 0 && !problem) {
      pose = branches[Math.min(shown, branches.length) - 1].slice(1, 3);
    }
    if (pose) {
      const joints = map.joints(...pose);
      drawArm(room, joints, map.radius, colors.ink, { lift: 8 });
      chart.dot([...pose, 0], 6, colors.ink, { lift: 12 });
    }
    room.flush();
    chart.flush();
    if (problem) say(problem);
    else if (!done) say(shown ? "One tree takes a step towards a random pose. Then the other tree walks towards the new pose until something is in the way." : "Two trees, each with one pose: the start and the goal.");
    else if (tries.value) say("The dashed line is the path of the trees. Each try picks two places on the path and goes straight between them if that way is free.");
    else say("The trees have met. The path goes back from there to both roots. It is free, but it has many corners. Try some shortcuts.");
  }

  /** The way of the hand in the room. */
  function trace() {
    return Array.from({ length: 81 }, (_, i) => {
      const [, , x, y] = map.joints(...found.along(i / 80));
      return [x, y];
    });
  }

  const inside = (k) => (at) => {
    ends[k] = angles.inside(at);
    search();
  };
  draggable(chart, () => ends.map((pose, k) => ({ at: [...pose, 0], move: inside(k) })));
  draggable(room, () => [
    ...ends.map((pose, k) => {
      const [, , x, y] = map.joints(...pose);
      return {
        at: [x, y, 0],
        reach: 26,
        move: ([px, py]) => {
          const flat = map.reach(px, py);
          inside(k)(pose[1] < 0 ? [flat[0], flat[1]] : [flat[2], flat[3]]);
        },
      };
    }),
    ...obstacleHandles(obstacles, ROOM, () => {
      map.setObstacles(flatten(obstacles));
      angles.changed();
      search();
    }),
  ]);
  search();
  return {
    redraw() {
      angles.paint();
      draw();
    },
    frame(dt) {
      steps.tick(dt);
      const moves = path.length && steps.step * EACH >= branches.length;
      if (moves) run = (run + dt / 5) % 1;
      if (angles.work() || moves || dirty || room.dirty || chart.dirty) draw();
      dirty = room.dirty = chart.dirty = false;
    },
  };
}
