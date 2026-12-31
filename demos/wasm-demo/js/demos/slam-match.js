// A scan slides onto the walls of another one. Drag it away, or turn it, and let it slide back.

import { View, colors, draggable, fade } from "../view.js";
import { groups, strokePieces } from "../fields.js";
import { caption, choice, controls, digits, legend, player, readouts, stage } from "../ui.js";
import { robot } from "./slam-drive.js";

/** The ellipse is drawn this many times larger, so that you can see it. */
const LARGER = 60;
const MOST = 30;

export function mount(root, { SlamMatch }) {
  const place = choice(root, "Place", [["room", "A room"], ["corridor", "A long corridor"]], "room", () => begin());
  const canvas = stage(root, "The walls of a first scan, and the points of a second one that is moved onto them. Drag the robot in the middle of the scan", "photo-low");
  legend(root, [["ink", "Walls of the first scan"], ["s2", "Points of the second scan"], ["s1", "How sure the place is, much enlarged"]]);
  const say = caption(root);
  const rounds = player(root, { label: "Round", onChange: () => (view.dirty = true), interval: 0.45 });
  const turn = controls(root).slider("Turn the scan", { min: -40, max: 40, value: 25, format: (v) => `${v}°` }, (v) => put(start[0], start[1], (v * Math.PI) / 180));
  const numbers = readouts(root, { error: "Mean distance to the walls", share: "Points with a wall", across: "Unsure by, at best", along: "Unsure by, at worst" });

  const view = new View(canvas, { flat: true, fit: [4.6, 2.5] });
  let match = null;
  let start = [-0.5, -0.4, 0.44];
  let steps = [];

  function begin() {
    match?.free();
    match = new SlamMatch(place.value);
    rounds.restart();
    put(...start);
  }

  /** Computes all rounds from this start at once, so that the player can go back. */
  function put(x, y, angle) {
    start = [x, y, angle];
    match.start(x, y, angle);
    const now = () => ({ pose: Array.from(match.pose()), pairs: groups(match.pairs(), 5), result: Array.from(match.result()) });
    steps = [now()];
    for (let i = 0; i < MOST; i++) {
      const way = match.round();
      steps.push(now());
      if (i > 8 && way < 1e-3) break;
    }
    rounds.setMax(steps.length - 1, 0);
    view.dirty = true;
  }

  draggable(view, () => [{
    at: [steps[rounds.step].pose[0], steps[rounds.step].pose[1], 0],
    reach: 60,
    move: ([x, y]) => put(Math.max(-2, Math.min(2, x)), Math.max(-1, Math.min(1, y)), steps[rounds.step].pose[2]),
  }]);

  function redraw() {
    view.clear();
    const { pose, pairs, result: [error, share, long, short, dx, dy] } = steps[rounds.step];
    const walls = groups(match.walls(), 4);
    strokePieces(view, walls.map(([x, y, nx, ny]) => [x - 0.1 * ny, y + 0.1 * nx, x + 0.1 * ny, y - 0.1 * nx]), colors.ink, 3);
    strokePieces(view, pairs.filter((p) => p[4]), fade(colors.s2, 0.7), 1.5, { lift: 2 });
    for (const [x, y, , , found] of pairs) view.dot([x, y, 0], 3, found ? colors.s2 : fade(colors.s2, 0.35), { ring: false, lift: 3 });
    if (Number.isFinite(long)) {
      const [x, y, , scale] = view.project([pose[0], pose[1], 0]);
      view.push(5, (c) => {
        c.beginPath();
        c.ellipse(x, y, Math.min(4000, LARGER * long * scale), LARGER * short * scale, -Math.atan2(dy, dx), 0, 7);
        c.fillStyle = fade(colors.s1, 0.2);
        c.fill();
        c.strokeStyle = colors.s1;
        c.lineWidth = 1.5;
        c.stroke();
      });
    }
    robot(view, pose, colors.s2, { size: 0.22 });
    view.flush();
    const length = (m) => (m < 0.01 ? `${digits(1000 * m, 2)} mm` : `${digits(100 * m, 2)} cm`);
    const known = Number.isFinite(error);
    const sure = Number.isFinite(long);
    numbers.set({ error: known ? length(error) : "–", share: known ? `${Math.round(100 * share)}%` : "–", across: sure ? length(short) : "–", along: sure ? length(long) : "–" });
    const last = rounds.step === steps.length - 1;
    say(rounds.step === 0 ? "Each point looks for the closest wall. The lines show how far it has to go across the wall."
      : !last ? "All points have pulled together, and the scan moved. Now they look for their walls again."
      : place.value === "corridor" ? "The scan lies on the walls. But nobody can tell how far along the corridor it is."
      : share > 0.8 ? "The scan lies on the walls. The place of the robot is known to within millimeters."
      : "The scan rests, but at a wrong place. It started too far away, so many points chose the wrong wall.");
  }

  begin();
  turn.value = Math.round((start[2] * 180) / Math.PI);
  return {
    frame(dt) {
      rounds.tick(dt);
      if (!view.dirty) return;
      redraw();
      view.dirty = false;
    },
    redraw,
  };
}
