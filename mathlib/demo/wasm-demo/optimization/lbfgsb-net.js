// Many unknowns with walls: a rope over hills and a cloth over a hill, pulled tight by L-BFGS-B.

import { View, colors, draggable, fade } from "../../demos/js/view.js";
import { Plot } from "../../demos/js/plot.js";
import { Ground, banded, blockShape } from "../../demos/js/ground.js";
import { landHeights } from "../../demos/js/relief.js";
import { caption, choice, controls, digits, h, legend, player, readouts, stage } from "../../demos/js/ui.js";

const KNOTS = 61;
/** Knots of the cloth, and its half width. */
const [ACROSS, DEEP, WIDE, HIGH] = [33, 25, 2, 1.5];
const NONE = -1e9;
const MOST = 200;

export function mount(root, lib) {
  const kind = choice(root, "What is pulled tight", [["rope", "Rope"], ["cloth", "Cloth"]], "rope", () => {
    steps.restart();
    change();
  });
  const [rope, cloth] = [h("div"), h("div")];
  root.append(rope, cloth);
  const view = new View(stage(rope, "A rope over hills, with the places where it touches the ground", "net-stage"), { flat: true });
  const land = new Ground(cloth, "A cloth over a hill", { className: "net-stage", target: [0, 0, 0], fit: [WIDE + 0.15, HIGH + 0.1], tall: 0.9, pitch: 0.62, yaw: 0.45 });
  legend(rope, [["s1", "Rope"], ["s2", "Knots at their wall: they touch the ground"], ["muted", "Walls ignored, then moved back"]]);
  legend(cloth, [["s1", "Cloth"], ["s2", "Knots at their wall: they touch the ground"]]);
  const say = caption(root);
  const steps = player(root, { label: "Step", interval: 0.12, onChange: () => explain() });
  const row = controls(root);
  const compare = row.toggle("Show the rope that ignored the walls and was moved back", true, () => (view.dirty = true));
  const out = readouts(root, { unknowns: "Unknowns", touching: "At their wall", energy: "Energy", naive: "Energy if you ignore the walls and move back" });

  /** Middle, height and width of the hills under the rope, and the height of its two ends. */
  const hills = [{ at: 0.3, height: 0.62, width: 0.085 }, { at: 0.68, height: 0.86, width: 0.1 }];
  const ends = [0.2, 0.42];
  let ground = [];
  let states = [];
  let naive = [];
  let naiveEnergy = 0;

  const isRope = () => kind.value === "rope";

  function change() {
    rope.hidden = row.row.hidden = !isRope();
    cloth.hidden = isRope();
    const [columns, rows] = isRope() ? [KNOTS, 1] : [ACROSS, DEEP];
    let start;
    if (isRope()) {
      ground = Array.from({ length: KNOTS }, (_, i) => 0.05 + hills.reduce((sum, { at, height, width }) => sum + height * Math.exp(-0.5 * ((i / (KNOTS - 1) - at) / width) ** 2), 0));
      // A rope that hangs far too high.
      start = ground.map((_, i) => 1.15);
      [start[0], start[KNOTS - 1]] = ends.map((v, i) => Math.max(v, ground[i ? KNOTS - 1 : 0]));
    } else {
      ground = [];
      for (let j = 0; j < DEEP; j++) for (let i = 0; i < ACROSS; i++) {
        const [x, y] = [WIDE * ((2 * i) / (ACROSS - 1) - 1), HIGH * (1 - (2 * j) / (DEEP - 1))];
        ground.push(0.95 * Math.exp(-1.6 * ((x + 0.75) ** 2 + (y - 0.25) ** 2)) + 0.62 * Math.exp(-2.6 * ((x - 0.95) ** 2 + (y + 0.35) ** 2)));
      }
      start = ground.map((_, k) => {
        const [i, j] = [k % ACROSS, Math.floor(k / ACROSS)];
        return i && j && i < ACROSS - 1 && j < DEEP - 1 ? 1.05 : 0.25;
      });
    }
    const run = (limits) => {
      const flat = lib.tightNet(columns, rows, Float64Array.from(start), Float64Array.from(limits), MOST);
      const size = columns * rows + 2;
      return Array.from({ length: flat.length / size }, (_, i) => ({ energy: flat[size * i], touching: flat[size * i + 1], heights: flat.subarray(size * i + 2, size * (i + 1)) }));
    };
    states = run(ground);
    naive = Array.from(run(ground.map(() => NONE)).at(-1).heights, (v, i) => Math.max(v, ground[i]));
    naiveEnergy = lib.tightNet(columns, rows, Float64Array.from(naive), Float64Array.from(ground), 0)[0];
    steps.setMax(states.length - 1, states.length - 1);
    explain();
  }

  function explain() {
    view.dirty = land.dirty = true;
    if (!states.length) return;
    const now = states[steps.step];
    const inside = isRope() ? KNOTS - 2 : (ACROSS - 2) * (DEEP - 2);
    out.set({ unknowns: inside, touching: now.touching, energy: digits(now.energy), naive: digits(naiveEnergy) });
    const it = isRope() ? "rope" : "cloth";
    if (steps.step === 0) return say(`Each of the ${inside} knots has a height, and the ground is its lower wall. The ${it} starts high above the ground. Its energy is the sum of the squared differences between neighbors.`);
    if (steps.step < states.length - 1) return say(`The ${it} pulls itself together. As soon as a knot reaches the ground, the wall holds it.`);
    return say(isRope() ? "Tight. Where the rope is free, it is straight. Where it touches, it follows the hill and leaves it without a bend. The gray rope has bends there, so it is not the shortest way."
      : "Tight. The cloth lies on the tops of the hills and is stretched evenly everywhere else.");
  }

  function plot() {
    return new Plot(view, { x: [0, 1], y: [0, 1.25], box: [10, 12, -10, -10] });
  }

  function drawRope() {
    view.clear();
    const p = plot();
    const x = (i) => i / (KNOTS - 1);
    p.band(ground.map((v, i) => [x(i), 0, v]), fade(colors.muted, 0.35));
    p.line(ground.map((v, i) => [x(i), v]), colors.muted, 2);
    const done = steps.step === states.length - 1;
    if (compare.checked && done) p.line(naive.map((v, i) => [x(i), v]), colors.muted, 3, [3, 7]);
    const { heights } = states[steps.step];
    p.line(Array.from(heights, (v, i) => [x(i), v]), colors.s1, 3.5);
    heights.forEach((v, i) => {
      if (i === 0 || i === KNOTS - 1) return;
      const touches = v <= ground[i] + 1e-9;
      p.dot([x(i), v], touches ? 4.5 : 2.5, touches ? colors.s2 : colors.s1, { ring: false });
    });
    ends.forEach((_, i) => p.dot([i, heights[i ? KNOTS - 1 : 0]], 7, colors.ink));
    hills.forEach(({ at, height }) => {
      p.dot([at, 0.5 * height], 5, colors.ink);
      p.label(p.px(at), p.py(0.5 * height) + 20, "Drag", { align: "center", light: true });
    });
    view.flush();
  }

  function drawCloth() {
    const { heights } = states[steps.step];
    const area = [-WIDE, -HIGH, WIDE, HIGH];
    const place = (k) => [WIDE * ((2 * (k % ACROSS)) / (ACROSS - 1) - 1), HIGH * (1 - (2 * Math.floor(k / ACROSS)) / (DEEP - 1))];
    land.clear();
    // The cloth starts above the hills, so the picture needs room for it.
    land.setShape("hill", () => ({ ...blockShape(area, ACROSS, DEEP, ground), ends: Array.from(states[0].heights, (v, k) => [...place(k), k % 2 ? v : -0.08]) }));
    if (land.solid) {
      land.drawShape(banded(landHeights(), 14));
      land.sheet(Array.from(heights, (v, k) => land.above(...place(k), v + 0.004)), DEEP, colors.s1, { alpha: 0.38, lift: 2 });
    } else {
      const top = Math.max(...ground);
      ground.forEach((v, k) => {
        const [x, y] = place(k);
        const [dx, dy] = [WIDE / (ACROSS - 1), HIGH / (DEEP - 1)];
        land.polygon([[x - dx, y - dy, 0], [x + dx, y - dy, 0], [x + dx, y + dy, 0], [x - dx, y + dy, 0]], { fill: fade(colors.s1, 0.08 + 0.4 * (v / top)), lift: -5 });
      });
    }
    heights.forEach((v, k) => {
      if (v > ground[k] + 1e-9) return;
      const [i, j] = [k % ACROSS, Math.floor(k / ACROSS)];
      if (i && j && i < ACROSS - 1 && j < DEEP - 1) land.dot([...place(k), 0], 2.8, colors.s2, { ring: false, lift: 4 });
    });
    land.flush();
  }

  const draw = () => (isRope() ? drawRope() : drawCloth());

  draggable(view, () => {
    const p = plot();
    const clamp = (v, low, high) => Math.max(low, Math.min(high, v));
    return [
      ...ends.map((v, i) => p.handle([i, Math.max(v, ground[i ? KNOTS - 1 : 0])], (_, y) => {
        ends[i] = clamp(y, 0.05, 1.15);
        change();
      })),
      ...hills.map((hill) => p.handle([hill.at, 0.5 * hill.height], (x, y) => {
        hill.at = clamp(x, 0.12, 0.88);
        hill.height = clamp(2 * y, 0.1, 1.05);
        change();
      })),
    ];
  });

  change();
  return {
    redraw: draw,
    frame(dt) {
      steps.tick(dt);
      const now = isRope() ? view : land;
      if (now.dirty) draw();
      now.dirty = false;
    },
  };
}
