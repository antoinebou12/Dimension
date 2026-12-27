// One round in a flat mesh: new points in faces and at edges, moved corners, and their weights.

import { Board } from "../points.js";
import { clickable } from "../surface.js";
import { mover } from "../mover.js";
import { groups } from "../fields.js";
import { caption, controls, legend, player } from "../ui.js";
import { colors, fade } from "../view.js";

/** x and y of the old points, from −1 to 1. */
const PLACES = [
  [-0.86, -0.78], [-0.44, -0.84], [-0.02, -0.78], [-0.9, 0], [-0.44, 0], [0.02, 0], [-0.86, 0.78], [-0.44, 0.84],
  [-0.02, 0.78], [0.42, -0.84], [0.46, -0.24], [0.42, 0.3], [0.46, 0.84], [0.84, -0.4], [0.92, 0.46],
];
const FACES = 8;
const EDGES = 22;
/** Which new point is explained when a step begins. */
const EXAMPLES = [null, PLACES.length + 7, null, 4, 5, null];
const LAST = 5;

/** A number as a fraction, such as 3/32. */
function fraction(x) {
  for (let below = 1; below <= 2000; below++) {
    const above = Math.round(x * below);
    if (Math.abs(above / below - x) < 1e-9) return below === 1 ? String(above) : `${above}/${below}`;
  }
  return x.toFixed(4);
}

export function mount(root, { SubdivisionRound }) {
  const board = new Board(root, "A flat mesh with new points in its faces and at its edges, and the weights of the old corners", "tall", (i) => {
    if (steps.step >= 3) choose(i);
    change();
    panel.update(i);
  });
  const { view } = board;
  legend(root, [["ink", "Old corners"], ["s2", "New points in faces"], ["s1", "New points at edges"], ["s3", "Moved corners"]]);
  const say = caption(root);
  const steps = player(root, { label: "Step", interval: 3.2, onChange: (step) => {
    chosen = EXAMPLES[step];
    if (step === 2) chosen = middleEdge;
    show();
  } });
  const row = controls(root);
  const pick = row.slider("Explain new point", { min: 1, max: PLACES.length + FACES + EDGES, value: 1, format: (v) => `${v}, ${["a moved corner", "in a face", "at an edge"][kind(v - 1)]}` }, (v) => {
    const wanted = v - 1;
    const step = [3, 1, 2][kind(wanted)];
    steps.go(steps.step < step || steps.step === LAST ? step : steps.step);
    choose(wanted);
  });
  row.button("Start again", () => {
    board.places = PLACES.map((p) => [...p]);
    change();
    panel.update(0);
    steps.go(0);
    steps.play();
  });
  const panel = mover(root, {
    title: "Move an old corner with sliders", name: "Corner", axes: ["Left to right", "Down to up"], low: -0.96, high: 0.96,
    count: () => PLACES.length,
    get: (i) => board.places[i],
    move: (i, place) => {
      board.place(i, place);
      change();
    },
  });

  let chosen = null;
  let round = null;
  let flat = null;
  let fresh = null;
  let edges = [];
  let faces = [];
  let middleEdge = null;

  /** 0 for a moved corner, 1 for a point in a face, 2 for one at an edge. */
  function kind(point) {
    return point < PLACES.length ? 0 : point < PLACES.length + FACES ? 1 : 2;
  }

  function choose(point) {
    chosen = point;
    show();
  }

  function show() {
    if (chosen !== null) pick.value = chosen + 1;
    view.dirty = true;
  }

  function change() {
    round?.free();
    flat = board.flat();
    round = new SubdivisionRound(flat);
    fresh = round.newPoints();
    edges = groups(round.edges(), 2);
    faces = [];
    const all = round.faces();
    for (let i = 0; i < all.length; i += all[i] + 1) faces.push([...all.slice(i + 1, i + 1 + all[i])]);
    middleEdge = PLACES.length + FACES + edges.findIndex((edge) => edge.includes(4) && edge.includes(5));
    view.dirty = true;
  }

  const at = (i) => [fresh[2 * i], fresh[2 * i + 1], 0];
  /** Faces on both sides of an edge, or on one side at the border. */
  const beside = ([a, b]) => faces.filter((face) => face.includes(a) && face.includes(b) && [1, face.length - 1].includes(Math.abs(face.indexOf(a) - face.indexOf(b))));

  function sentence() {
    const step = steps.step;
    if (step === 0) return "This mesh has faces with three, four and five corners. One round has three rules for new points.";
    if (step === LAST) return "The same three rules again and again: after three more rounds, the lines are almost smooth. The border is a smooth curve between the corners that stay.";
    if (chosen === null) return "";
    const which = kind(chosen);
    if (which === 1) {
      const n = faces[chosen - PLACES.length].length;
      return `First rule: a new point in the middle of each face. This face has ${n} corners, and each of them counts 1/${n}.`;
    }
    if (which === 2) {
      return beside(edges[chosen - PLACES.length - FACES]).length === 2
        ? "Second rule: a new point for each edge. It is the average of four points: the two ends and the orange points on both sides."
        : "Second rule on the border: the new point is in the middle of the edge. Only the two ends count.";
    }
    const own = edges.filter((edge) => edge.includes(chosen));
    const border = own.some((edge) => beside(edge).length === 1);
    const around = faces.filter((face) => face.includes(chosen)).length;
    const start = step === LAST - 1 ? "All old and new points connect to faces with four corners. " : "";
    if (around === 1) return `${start}This corner belongs to one face only, so it stays where it is.`;
    if (border) return `${start}Third rule on the border: the corner keeps 6/8 of its place and takes 1/8 from each neighbor on the border.`;
    const n = own.length;
    return `${start}Third rule: ${n} edges meet here, so the corner keeps ${n - 2}/${n} of its place. The ${n} neighbors and the ${n} orange points around it count 1/${n * n} each.`;
  }

  function draw() {
    view.clear();
    const step = steps.step;
    const old = edges.flat();
    const quads = step >= 4 ? [...round.newFaces()] : [];
    if (step === LAST) {
      const lines = round.later(4);
      const all = Array.from({ length: lines.length / 2 }, (_, i) => i);
      board.shapes(flat, old, 2, { stroke: fade(colors.ink, 0.35), dash: [4, 5] });
      board.shapes(lines, all, 2, { stroke: colors.s3, width: 1, lift: 1 });
      board.dots();
    } else {
      for (const face of faces) board.shapes(flat, face, face.length, { fill: fade(colors.s1, 0.07) });
      board.shapes(flat, old, 2, { stroke: fade(colors.ink, step >= 4 ? 0.25 : 0.7), width: 1.8, dash: step >= 4 ? [4, 5] : [], lift: 1 });
      if (step >= 4) board.shapes(fresh, quads, 4, { stroke: colors.s3, fill: fade(colors.s3, 0.1), width: 1.8, lift: 2 });
      if (step === 3) PLACES.forEach((_, i) => view.line(board.at(i), at(i), colors.s3, 1.5, { lift: 3 }));
      board.dots({ color: step >= 3 ? fade(colors.ink, 0.55) : colors.ink, radius: 4.5 });
      const count = [0, PLACES.length + FACES, fresh.length / 2, fresh.length / 2, fresh.length / 2][step];
      for (let i = step >= 3 ? 0 : PLACES.length; i < count; i++) view.dot(at(i), 4.5, colors[["s3", "s2", "s1"][kind(i)]], { lift: 51 });
    }
    if (step > 0 && step < LAST && chosen !== null) explain();
    view.flush();
    say(sentence());
  }

  /** The old corners that are in the new point, each with a disk whose area is its weight. */
  function explain() {
    const color = colors[["s3", "s2", "s1"][kind(chosen)]];
    round.weights(chosen).forEach((weight, i) => {
      if (weight === 0) return;
      const p = board.at(i);
      if (i !== chosen) view.line(p, at(chosen), fade(color, 0.8), 1.2, { lift: 40 });
      view.dot(p, 34 * Math.sqrt(weight), fade(color, 0.28), { lift: 41, ring: false });
      // Below for corners at the top, so that all numbers are inside of the picture.
      view.text(p, fraction(weight), { dx: 0, dy: p[1] > 0.6 ? 24 : -14, align: "center" });
    });
    view.dot(at(chosen), 8.5, color, { lift: 60 });
  }

  clickable(view, (event) => {
    if (steps.step === 0 || steps.step === LAST) return;
    const [x, y] = view.unproject(event);
    let best = { far: 22 / view.scale };
    for (let i = steps.step >= 3 ? 0 : PLACES.length; i < fresh.length / 2; i++) {
      if (steps.step === 1 && kind(i) === 2) continue;
      const far = Math.hypot(fresh[2 * i] - x, fresh[2 * i + 1] - y);
      if (far < best.far) best = { far, point: i };
    }
    if (best.point === undefined) return;
    steps.go(steps.step);
    choose(best.point);
  });

  board.places = PLACES.map((p) => [...p]);
  return {
    redraw: () => (view.dirty = true),
    frame(dt) {
      if (board.fit()) {
        const first = !round;
        change();
        if (first) {
          steps.setMax(LAST);
          panel.update(0);
        }
      }
      steps.tick(dt);
      if (view.dirty) draw();
      view.dirty = false;
    },
  };
}
