// One joint of a small roof, with its forces put one after the other to a closed chain.

import { View, colors, draggable, fade } from "../view.js";
import { caption, choice, controls, h, player, stage } from "../ui.js";

const JOINTS = [[0, 0], [4, 0], [8, 0], [2, 3], [6, 3]];
const BARS = [[0, 1], [1, 2], [3, 4], [0, 3], [3, 1], [1, 4], [4, 2]];
const NAMES = "ABCDE";
/** The weight hangs here, and the wind blows there. */
const HUNG = 1;
const WINDY = 3;

export function mount(root, { TrussModel }) {
  const joint = choice(root, "Joint", [...NAMES].map((name, i) => [String(i), `Joint ${name}`]), "3", () => pick());
  const row = h("div", { class: "pair" });
  root.append(row);
  const cells = ["The roof", "The forces on the joint, head to tail"].map((title) => {
    const cell = h("div", {}, h("h3", {}, title));
    row.append(cell);
    return cell;
  });
  const roof = new View(stage(cells[0], "A roof with five joints and seven bars"), { flat: true, target: [4, 0.9, 0], fit: [5.4, 3.5] });
  const chain = new View(stage(cells[1], "The forces on one joint as a chain of arrows that ends where it starts"), { flat: true });
  const steps = player(root, { label: "Force", interval: 0.9, onChange: () => (dirty = true) });
  const say = caption(root);
  const bar = controls(root);
  const weight = bar.slider("Weight at B", { min: 0, max: 100, step: 5, value: 60, format: (x) => `${x} kN` }, () => solve());
  const wind = bar.slider("Wind at D", { min: -50, max: 50, step: 5, value: 20, format: (x) => `${x} kN` }, () => solve());

  const model = new TrussModel(new Float64Array(JOINTS.flat()), new Uint32Array(BARS.flat()), 0, 2);
  let forces = [];
  let bars = [];
  let dirty = true;

  function solve() {
    model.setLoad(HUNG, 0, -weight.value);
    model.setLoad(WINDY, wind.value, 0);
    model.solve();
    bars = [...model.barForces()];
    pick();
  }

  const nameOf = (id) => {
    if (id === -1) return Number(joint.value) === HUNG ? "weight" : "wind";
    if (id === -2) return "ground";
    return BARS[id].map((j) => NAMES[j]).join("");
  };
  const sentence = ({ id, x, y }) => {
    const who = id === -1 ? `The ${nameOf(id)}` : id === -2 ? "The ground" : `Bar ${nameOf(id)}`;
    return `${who} ${bars[id] > 0 ? "pulls" : "pushes"} with ${Math.hypot(x, y).toFixed(1)} kN`;
  };
  const colorOf = (id) => (id === -1 ? colors.ink : id === -2 ? colors.s3 : bars[id] > 0 ? colors.s1 : colors.s2);

  function pick() {
    const flat = model.forcesAt(Number(joint.value));
    forces = Array.from({ length: flat.length / 3 }, (_, i) => ({ id: flat[3 * i], x: flat[3 * i + 1], y: flat[3 * i + 2] }))
      .filter((f) => Math.hypot(f.x, f.y) > 1e-6)
      // In the order of their directions, the chain does not cross itself.
      .sort((a, b) => Math.atan2(a.y, a.x) - Math.atan2(b.y, b.x));
    steps.setMax(forces.length, forces.length);
    dirty = true;
  }

  draggable(roof, () => JOINTS.map(([x, y], i) => ({ at: [x, y, 0], reach: 26, move: () => joint.value !== String(i) && ((joint.value = String(i)), pick()) })));

  function drawRoof() {
    roof.clear();
    const strongest = Math.max(1, ...bars.map(Math.abs));
    const chosen = Number(joint.value);
    BARS.forEach(([a, b], i) => {
      const own = a === chosen || b === chosen;
      const quiet = Math.abs(bars[i]) < 1e-6;
      const color = quiet ? colors.shape : bars[i] > 0 ? colors.s1 : colors.s2;
      const [p, q] = [[...JOINTS[a], 0], [...JOINTS[b], 0]];
      roof.line(p, q, own || quiet ? color : fade(color, 0.35), quiet ? 3 : 3 + (8 * Math.abs(bars[i])) / strongest, { lift: -2 });
      const middle = [0, 1, 2].map((k) => (p[k] + q[k]) / 2);
      if (!quiet) roof.text(middle, Math.abs(bars[i]).toFixed(0), { dx: 0, dy: 4, align: "center", color: own ? colors.ink : colors.muted });
    });
    JOINTS.forEach(([x, y], i) => {
      roof.dot([x, y, 0], i === chosen ? 9 : 5, i === chosen ? colors.s3 : colors.ink, { lift: 2 });
      const label = [[-14, 5, "right"], [0, 24, "center"], [14, 5, "left"], [0, -14, "center"], [0, -14, "center"]][i];
      roof.text([x, y, 0], NAMES[i], { dx: label[0], dy: label[1], align: label[2], color: i === chosen ? colors.s3 : colors.ink });
    });
    const ground = (x, y, sides) => roof.polygon(Array.from({ length: sides }, (_, i) => {
      const angle = Math.PI / 2 + (2 * Math.PI * i) / sides;
      return [x + 0.42 * Math.cos(angle), y + 0.42 * Math.sin(angle), 0];
    }), { fill: colors.shape, lift: -3 });
    ground(0, -0.45, 3);
    ground(8, -0.45, 24);
    if (weight.value) roof.arrow([4, -0.85, 0], [0, -0.5 - weight.value / 70, 0], colors.ink, 4, 4);
    const side = Math.sign(wind.value);
    const long = 0.5 + Math.abs(wind.value) / 40;
    if (side) roof.arrow([2 - side * (long + 0.3), 3, 0], [side * long, 0, 0], colors.ink, 4, 4);
    roof.flush();
  }

  function drawChain() {
    const places = [[0, 0, 0]];
    for (const f of forces) places.push([places.at(-1)[0] + f.x, places.at(-1)[1] + f.y, 0]);
    const [low, high] = [Math.min, Math.max].map((pick) => [0, 1].map((k) => pick(...places.map((p) => p[k]))));
    chain.target = [(low[0] + high[0]) / 2, (low[1] + high[1]) / 2, 0];
    const need = [0, 1].map((k) => Math.max(8, (high[k] - low[k]) / 2));
    chain.scale = Math.min((chain.width / 2 - 56) / need[0], (chain.height / 2 - 44) / need[1]);
    chain.clear();
    const n = steps.step;
    // Move forces that go back over the same line a bit apart, so that both can be seen.
    const flat = forces.every((f) => Math.abs(f.x * forces[0].y - f.y * forces[0].x) < 1e-6);
    forces.forEach((f, i) => {
      const ahead = i >= n;
      const side = flat && i % 2 ? 12 / chain.scale : 0;
      const size = Math.hypot(f.x, f.y);
      const from = [places[i][0] - (f.y / size) * side, places[i][1] + (f.x / size) * side, 0];
      chain.arrow(from, [f.x, f.y, 0], ahead ? fade(colors.shape, 0.4) : colorOf(f.id), 4, i);
      if (ahead) return;
      const middle = [from[0] + f.x / 2, from[1] + f.y / 2, 0];
      const out = [middle[0] - chain.target[0], middle[1] - chain.target[1]];
      const far = Math.hypot(...out) || 1;
      const right = out[0] / far;
      chain.text(middle, `${nameOf(f.id)} ${size.toFixed(0)}`, {
        dx: 12 * right, dy: 4 - (14 * out[1]) / far, align: right > 0.35 ? "left" : right < -0.35 ? "right" : "center", color: colorOf(f.id),
      });
    });
    chain.dot(places[0], 6, colors.ink, { lift: 50 });
    chain.flush();
    const name = NAMES[Number(joint.value)];
    if (!forces.length) say(`No force acts on joint ${name}.`);
    else if (n === 0) say("Start at the round dot. Each force is one arrow, as long as the force is strong.");
    else if (n < forces.length) say(`${sentence(forces[n - 1])}. The next arrow starts at the head of this one.`);
    else say(`The last arrow ends at the round dot, where the first one started, so all forces on joint ${name} add up to zero and it stays at rest.`);
  }

  solve();
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      steps.tick(dt);
      if (!dirty && !roof.dirty && !chain.dirty) return;
      drawRoof();
      drawChain();
      dirty = roof.dirty = chain.dirty = false;
    },
  };
}
