// Runs ICP to the end, keeps every step, and lets the player show them.

import { caption, choice, controls, digits, legend, player, readouts, stage } from "../learn/js/ui.js";
import { colors, fade, readColors, View } from "../learn/js/view.js";

const MAX_STEPS = 40;
const root = document.getElementById("icp");

/** Random numbers that are the same on every visit. */
function randomness(seed) {
  return () => {
    seed = (seed * 1664525 + 1013904223) >>> 0;
    return seed / 2 ** 32;
  };
}

/** Points on the surface of an ellipsoid. */
function surface(random, count, [x, y, z], [a, b, c]) {
  return Array.from({ length: count }, () => {
    const height = 2 * random() - 1;
    const angle = 2 * Math.PI * random();
    const ring = Math.sqrt(1 - height * height);
    return [x + a * ring * Math.cos(angle), y + b * height, z + c * ring * Math.sin(angle)];
  });
}

const SHAPES = {
  rabbit: () => {
    const random = randomness(7);
    return [
      ...surface(random, 150, [-0.1, -0.35, 0], [0.75, 0.5, 0.45]),
      ...surface(random, 70, [0.6, 0.3, 0], [0.34, 0.32, 0.28]),
      ...surface(random, 35, [0.5, 0.85, 0.13], [0.09, 0.4, 0.06]),
      ...surface(random, 35, [0.5, 0.85, -0.13], [0.09, 0.4, 0.06]),
      ...surface(random, 15, [-0.88, -0.2, 0], [0.13, 0.13, 0.13]),
    ];
  },
  wave: () => Array.from({ length: 240 }, (_, i) => {
    const [u, v] = [(i % 24) / 11.5 - 1, Math.floor(i / 24) / 4.5 - 1];
    return [1.4 * u, 0.35 * Math.sin(3 * u) * Math.cos(2 * v), 0.9 * v];
  }),
};

/** The second scan: turned, shifted and with noise. */
function scan(points, turn, noise) {
  const random = randomness(23);
  const [c, s] = [Math.cos(turn), Math.sin(turn)];
  const wobble = () => noise * (2 * random() - 1);
  return points.map(([x, y, z]) => [c * x + s * z + 0.35 + wobble(), y + 0.25 + wobble(), c * z - s * x + 0.15 + wobble()]);
}

const triples = (flat) => Array.from({ length: flat.length / 3 }, (_, i) => [...flat.slice(3 * i, 3 * i + 3)]);

/** Every step of ICP: where the points are, and the partners that led there. */
function run(icp, target, source) {
  icp.setReferencePoints(target.length, new Float64Array(target.flat()));
  icp.setSourcePoints(source.length, new Float64Array(source.flat()));
  icp.resetIcp();
  const steps = [{ points: source, partners: [], error: NaN }];
  while (steps.length <= MAX_STEPS) {
    const error = icp.stepIcp();
    const partners = triples(icp.getLastCorrespondenceA());
    steps.push({ points: triples(icp.getTransformedSource()), partners, error });
    const before = steps.at(-2).error;
    if (Math.abs(before - error) < 1e-9) break;
  }
  return steps;
}

function mount(icp) {
  let steps = [];
  let target = [];
  let dirty = true;
  const again = () => {
    target = SHAPES[shape.value]();
    steps = run(icp, target, scan(target, (turn.value * Math.PI) / 180, noise.value));
    dirty = true;
    play.restart();
    play.setMax(steps.length - 1);
  };
  const shape = choice(root, "Shape", [["rabbit", "Rabbit"], ["wave", "Wave"]], "rabbit", () => again());
  const view = new View(stage(root, "Two sets of points in 3D with lines between partners"), { fit: [3.4, 2.4], target: [0.1, 0.15, 0], yaw: 0.5, pitch: 0.25 });
  legend(root, [["s1", "First scan"], ["s2", "Second scan, which moves"], ["muted", "Partners"]]);
  const play = player(root, { label: "Step", interval: 0.45, onChange: () => (dirty = true) });
  const say = caption(root);
  const bar = controls(root);
  const turn = bar.slider("Turned by", { min: 0, max: 180, value: 45, format: (v) => `${v}°` }, again);
  const noise = bar.slider("Noise", { min: 0, max: 0.1, step: 0.01, value: 0.01, format: (v) => v.toFixed(2) }, again);
  const numbers = readouts(root, { error: "Error", steps: "Steps until it stopped" });

  function draw() {
    const now = steps[play.step];
    const next = steps[play.step + 1];
    view.clear();
    // The partners that the next move is based on.
    if (next) now.points.forEach((p, i) => view.line(p, next.partners[i], fade(colors.muted, 0.55), 1));
    for (const p of target) view.dot(p, 2.6, colors.s1, { ring: false });
    for (const p of now.points) view.dot(p, 2.6, colors.s2, { ring: false });
    view.flush();
    numbers.set({ error: digits(now.error), steps: steps.length - 1 });
    if (play.step === 0) say("The start. The gray lines join each orange point to the closest blue one. Many of these partners are wrong.");
    else if (next) say(`After ${play.step} move${play.step === 1 ? "" : "s"}, the orange points are closer, so more of the partners are right.`);
    else if (now.error > 4 * noise.value ** 2 + 1e-3) say("It stopped in a wrong place: every point has a partner nearby, and no small move improves that. Start with a smaller turn.");
    else say("It stopped, because the last move changed nothing. The two scans lie on top of each other.");
  }

  again();
  let last = performance.now();
  requestAnimationFrame(function frame(now) {
    play.tick(Math.min((now - last) / 1000, 0.1));
    last = now;
    if (dirty || view.dirty) draw();
    dirty = view.dirty = false;
    requestAnimationFrame(frame);
  });
  new MutationObserver(() => {
    readColors();
    dirty = true;
  }).observe(document.documentElement, { attributeFilter: ["data-theme"] });
}

readColors();
try {
  const icp = await import("./pkg/pointsetregistration_wasm.js");
  await icp.default();
  mount(icp);
  root.dataset.state = "ready";
} catch (error) {
  console.error(error);
  root.dataset.state = "failed";
  root.textContent = `The demo could not start: ${error.message ?? error}. If its WebAssembly is missing, build it with “just build-pointsetregistration-wasm”.`;
}
