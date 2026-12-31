// Three equal hairs that hang from bars. Only the way in which they keep their length differs.

import { View, colors } from "../view.js";
import { caption, controls, readouts, stage } from "../ui.js";
import { clock } from "../world-scene.js";
import { iconButton } from "../icons.js";
import { mulAdd } from "../math.js";

const DT = 1 / 60;
const LENGTH = 0.3;
const WAYS = [["rounds", "Rounds only", "s1", -0.24], ["tether", "With a tether", "s2", 0], ["exact", "Solved at once", "s3", 0.24]];

export function mount(root, { HairLab }) {
  const canvas = stage(root, "Three hairs of the same length hang from bars that shake. The one without a tether stretches like rubber.");
  const say = caption(root);
  const numbers = readouts(root, Object.fromEntries(WAYS.map(([id, name]) => [id, name])));
  const bar = controls(root);
  const rounds = bar.slider("Rounds in each small step", { min: 1, max: 20, step: 1, value: 1 }, () => hold());
  const pieces = bar.slider("Pieces of a hair", { min: 10, max: 80, step: 5, value: 40 }, () => load());
  iconButton(bar, "shake", "Shake the bars", () => (shake = 1.5));
  const view = new View(canvas, { target: [0, -0.13, 0], fit: [0.46, 0.25], flat: true });
  const due = clock(DT);
  let labs = [];
  let most = [1, 1, 1];
  let shake = 1.5;
  let place = 0;
  let dirty = true;

  function load() {
    labs.forEach((lab) => lab.free());
    labs = WAYS.map(([, , , x]) => {
      const lab = HairLab.single(pieces.value);
      lab.setStyle([LENGTH, 0.03, 0, 0.1, 0]);
      lab.setAir(0, 0, 0, 0);
      lab.step([x, 0, 0], [], DT);
      lab.comb();
      return lab;
    });
    shake = 1.5;
    hold();
  }

  function hold() {
    labs.forEach((lab, i) => lab.setHold(WAYS[i][0], rounds.value));
    most = [1, 1, 1];
    say(rounds.value < 6
      ? "In each round, a piece only pulls at its two neighbors. News from the tip needs many rounds to reach the root, and until then the hair gives way. The tether tells every point directly how far it may go."
      : "With many rounds, the first hair keeps its length, too. But each round costs time, for every hair.");
    dirty = true;
  }

  function step() {
    shake = Math.max(0, shake - DT);
    place = 0.045 * Math.min(1, 3 * shake) * Math.sin(13 * shake);
    labs.forEach((lab, i) => {
      lab.step([WAYS[i][3] + place, 0, 0], [], DT);
      most[i] = Math.max(1, most[i] - 0.15 * DT, lab.stretch());
    });
    dirty = true;
  }

  function draw() {
    view.clear();
    labs.forEach((lab, i) => {
      const [, name, color, home] = WAYS[i];
      const flat = lab.points();
      const points = Array.from({ length: flat.length / 3 }, (_, k) => [...flat.subarray(3 * k, 3 * k + 3)]);
      const x = home + place;
      view.box([x, 0, 0], [0.025, 0.01, 0.025], [1, 0, 0, 0], colors.shape);
      // No tip gets below this line if the hair keeps its length.
      const low = -0.01 - LENGTH;
      view.line([x - 0.05, low, 0], [x + 0.05, low, 0], colors.muted, 1.5, { dash: [5, 4] });
      if (WAYS[i][0] === "tether") view.line(points[0], points.at(-1), colors.muted, 1.2, { dash: [2, 4] });
      view.path(points, colors[color], 3, { lift: 1 });
      points.forEach((p) => view.dot(mulAdd(p, [0, 0, 1], 0.01), 2, colors[color], { ring: false, lift: 2 }));
      view.text([home, 0.05, 0], name, { dx: 0, dy: 0, align: "center" });
    });
    view.flush();
    numbers.set(Object.fromEntries(WAYS.map(([id], i) => [id, `+${(100 * (most[i] - 1)).toFixed(1)} %`])));
  }

  load();
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      for (let i = due(dt); i > 0; i--) step();
      if (dirty || view.dirty) draw();
      dirty = view.dirty = false;
    },
  };
}
