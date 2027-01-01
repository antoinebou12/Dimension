// Takes the pictures for the boxes of the start page (website/index.html) from the running demos.
// Usage: node e2e/pictures.mjs [name ...]      (all pictures without a name)
//
// Needs the WASM of the demos. CHROMIUM_PATH works as for the tests.

import { spawn } from "node:child_process";
import { mkdirSync, writeFileSync } from "node:fs";
import { constants, setPriority } from "node:os";
import { fileURLToPath } from "node:url";
import { chromium } from "@playwright/test";

const PORT = 3190;
const OUT = fileURLToPath(new URL("../website/pictures/", import.meta.url));
const [WIDTH, HEIGHT] = [640, 360];

// Demos of demos/: which canvases to put side by side, what to do first, how long to wait, and how
// much to enlarge the middle. `card` needs a browser that can reach the graphics card.
const slide = (name, value) => async (demo) => {
  const slider = demo.getByRole("slider", { name }).first();
  await slider.fill(String(Math.min(value, Number(await slider.getAttribute("max")))));
};
// Waits until the piles are calm.
const throwBall = async (demo) => {
  await demo.page().waitForTimeout(2500);
  await demo.getByRole("button", { name: "Throw a ball" }).click();
};
/** Waits for a number of drawn frames, for scenes that move by the same time in each one. */
const frames = (count) => (demo) => demo.evaluate((_, left) => new Promise((done) => {
  const next = () => (left-- > 0 ? requestAnimationFrame(next) : done());
  next();
}), count);
const press = (name, next) => async (demo) => {
  await demo.getByRole("button", { name }).first().click();
  await next?.(demo);
};
const choose = (name, value, next) => async (demo) => {
  await demo.getByLabel(name, { exact: true }).selectOption(value);
  await next(demo);
};
const DEMOS = {
  excavation: { studio: true },
  bvh: { act: slide("Test", 14) },
  kdop: { zoom: 1.25 },
  sat: { act: slide("Axis", 2), zoom: 1.1 },
  gjk: { act: async (demo) => demo.getByRole("button", { name: "Show an overlap" }).click(), wait: 1500, zoom: 1.5 },
  contacts: { zoom: 1.25 },
  sdf: { canvas: 1 },
  playground: { wait: 1600 },
  solvers: { count: 3, zoom: 1.8 },
  iterations: { count: 3, act: slide("Iterations", 5), zoom: 1.65 },
  soft: { demo: "soft-live", count: 3, wait: 500, zoom: 1.4 },
  nedo: { demo: "nedo-live", wait: 700 },
  fluid: { wait: 1700 },
  "ik-fabrik": { page: "ik/#fabrik", act: slide("Step", 1), zoom: 1.45 },
  "ik-fabrik-sqp": { page: "ik/#fabrik-sqp", act: slide("Step", 6), zoom: 1.45 },
  "ik-ccd": { page: "ik/#ccd", act: slide("Step", 2), zoom: 1.45 },
  "ik-jacobian": { page: "ik/#jacobian", act: slide("Step", 2), zoom: 1.45 },
  "ik-halley": { page: "ik/#halley", act: slide("Step", 1), zoom: 1.45 },
  "ik-hessian": { page: "ik/#hessian", act: slide("Step", 3), zoom: 1.45 },
  "ik-compare": { act: press("Over each other"), wait: 2600, zoom: 1.35 },
  "forward-kinematics": { act: slide(/^Joint$/, 3), wait: 1400, zoom: 1.35 },
  workspace: { wait: 6000, zoom: 1.12 },
  manipulability: { zoom: 1.5 },
  redundancy: { wait: 2200, zoom: 1.35 },
  "parallel-robot": { wait: 2500, zoom: 1.15 },
  mis: { wait: 4000 },
  "photon-mapping": { wait: 4000 },
  "offline-rendering": { count: 2, wait: 5000 },
  particles: { wait: 3500 },
  "render-styles": { wait: 600 },
  clouds: { wait: 1500 },
  "sdf-modeling": { wait: 1500 },
  "mesh-generation": { canvas: 2, wait: 3500 },
  smoothing: { act: slide("Step", 0), zoom: 1.05 },
  remesh: { act: slide("Pass", 4), zoom: 1.05 },
  voxels: { act: slide("Step", 99), zoom: 1.05 },
  "marching-cubes": { demo: "marching-cell", zoom: 0.95 },
  "surface-reconstruction": { act: slide("Step", 3), wait: 1500, zoom: 1.05 },
  tetrahedra: { zoom: 1.05 },
  winding: { act: slide("Crossing", 99), zoom: 1.05 },
  csg: { act: slide("Step", 4) },
  cutting: { wait: 6500, zoom: 1.25 },
  "soft-cutting": { demo: "soft-cut", wait: 6500, zoom: 1.35 },
  topology: { act: slide("Step", 18), demo: "topology-loops", zoom: 0.95 },
  "partial-cutting": { demo: "partial-cut", wait: 6500, zoom: 1.25 },
  "convex-pieces": { demo: "convex-pieces-drop", canvas: 1, act: async (demo) => demo.getByLabel("Show what collides").check(), wait: 9000, zoom: 1.2 },
  slicing: { demo: "slicing-print", act: slide("Layer", 36), wait: 900, zoom: 1.02 },
  "resin-slicing": { demo: "resin-print", act: slide("Layer", 24), wait: 900, zoom: 1.15 },
  morton: { act: slide("Position", 63), zoom: 1.85 },
  quadtree: { act: slide("Cell", 99), zoom: 1.75 },
  "path-tracing": { wait: 25000, zoom: 1.75 },
  sky: { act: (root) => root.evaluate(async (demo) => {
    while (demo.dataset.sharp !== "true") await new Promise((done) => setTimeout(done, 200));
  }), zoom: 1.02 },
  "water-surface": { wait: 1500, zoom: 1.05 },
  "hdr-lighting": { demo: "hdr-lighting-ball", wait: 25000, zoom: 1.1 },
  decals: { wait: 600, zoom: 1.12 },
  lettering: { demo: "lettering-distance", act: press("R", async () => {}), zoom: 1.02 },
  "edge-shader": { wait: 1500, zoom: 1.2 },
  // The new size moves the third demo of the page out of view, where it does not draw.
  dithering: { demo: "dithering-live", act: (root) => root.locator("canvas").scrollIntoViewIfNeeded(), wait: 1500, zoom: 1.2 },
  materials: { wait: 60000, zoom: 1.19 },
  rasterizer: { zoom: 1.15 },
  microfacet: { wait: 2500, zoom: 1.8 },
  jpeg: { count: 2, act: slide("Quality", 15), wait: 800, zoom: 1.35 },
  edges: { demo: "edges-canny", count: 2, act: slide("Step", 0), zoom: 1.5 },
  statistics: { wait: 7000 },
  markov: { wait: 1500, zoom: 0.95 },
  pagerank: { act: slide("Round", 30) },
  rag: { act: async (demo) => { await demo.getByRole("button", { name: "How do children pay?" }).click(); await slide("Step", 7)(demo); } },
  torrent: { wait: 3500 },
  recommender: {},
  "sound-wavelet": { act: async (demo) => demo.getByRole("button", { name: "Wavelets", exact: true }).click() },
  filters: { act: slide("Tone", 7000) },
  circuit: { wait: 1500, zoom: 0.95 },
  plc: { wait: 2500, zoom: 1.2 },
  drawing: { zoom: 1.15 },
  packets: {
    act: async (demo) => {
      await demo.getByRole("button", { name: "TCP", exact: true }).click();
      await demo.getByLabel("Text", { exact: true }).fill("Hello, network! Here are a few more words.");
      await slide("Field", 15)(demo);
    },
  },
  routing: { act: slide("Bit", 99) },
  tcp: { act: slide("Time", 287) },
  udp: { demo: "udp-stream", act: slide("Time", 185) },
  "nat-traversal": { demo: "nat-table", act: slide("Letter", 4), wait: 1400 },
  p2p: { demo: "gossip", act: slide("Round", 4), wait: 1500 },
  dht: { demo: "dht-lookup", act: slide("Round", 3), wait: 2300 },
  sha256: { demo: "sha256-avalanche", act: slide("Round", 99) },
  blockchain: { page: "blockchain/#proof", demo: "blockchain-merkle", act: slide("Step", 4) },
  raft: {
    act: async (demo) => {
      await demo.page().waitForTimeout(5000);
      await demo.getByRole("button", { name: "Cut the network" }).click();
    },
    wait: 9500,
  },
  truss: { zoom: 0.98 },
integrators: { demo: "integrators-comet", act: slide("Step", 101) },
  "contact-reduction": { demo: "contact-reduction-pile", act: throwBall, wait: 900, zoom: 1.3 },
  "contact-clustering": { demo: "contact-clustering-3d", wait: 2500, zoom: 1.25 },
  islands: { demo: "islands-3d", act: throwBall, wait: 1100, zoom: 1.15 },
  sweeps: { act: slide("Step", 3), zoom: 1.12 },
  "sweep-prune": { act: slide("Stop", 4), zoom: 1.5 },
  motors: { demo: "motors-machine", act: press("Rail"), wait: 2300, zoom: 1.25 },
  character: { wait: 6500, zoom: 1.25 },
  vehicle: { wait: 7000, zoom: 1.5 },
  ragdoll: { act: press("Limp"), wait: 1300, zoom: 1.4 },
  buoyancy: { act: press("Ship"), wait: 4500, zoom: 1.35 },
  events: { wait: 7000, zoom: 1.05 },
  hair: { act: press("Wavy"), wait: 2500, zoom: 1.3 },
  "gpu-rigid": { card: true, act: press("Drum"), wait: 7000 },
  "gpu-fluid": { card: true, wait: 2600 },
  bdf2: { act: slide("Part", 11), wait: 400 },
"electric-field": {},
"magnetic-field": { wait: 1500 },
waves: { wait: 7000 },
diffusion: { wait: 4000 },
  sorting: { act: slide("Step", 150), zoom: 1.05 },
  "game-of-life": { act: async (demo) => demo.getByRole("button", { name: "Random" }).click(), wait: 4000, zoom: 1.4 },
  "balanced-tree": { count: 2, act: slide("Picture", 99) },
  "b-tree": { act: slide("Change", 99) },
  "hash-table": { act: slide("Step", 99) },
  "bloom-filter": { act: slide("Bits", 256) },
  cache: { act: async (demo) => { await demo.getByRole("button", { name: "Columns" }).click(); await slide("Read", 70)(demo); } },
  ecs: { act: slide("Step", 4) },
  compression: { demo: "compression-huffman", act: slide("Step", 99) },
  "string-search": { act: async (demo) => { await demo.getByRole("button", { name: "Horspool" }).first().click(); await demo.getByLabel("Text to search in").fill("a hash table is fast, a tree keeps the order, and a list is simple. a stack is small, and a queue is fair. so which one is a good structure for this question? it depends on what you ask, how often you ask, and how much data you have"); await slide("Step", 99)(demo); } },
  bm25: { demo: "bm25-index", act: slide("Step", 99) },
  tokenizer: { demo: "tokenizer-train", act: slide("Step", 99) },
  "word-vectors": { demo: "word-vectors-train", wait: 9500 },
  attention: { demo: "attention-steps", act: slide("Step", 5) },
  "language-model": { demo: "language-model-train", wait: 8000 },
  "edit-distance": { act: slide("Step", 99) },
  "naive-bayes": {},
  "n-grams": {},
  adhesion: { wait: 900, zoom: 1.15 },
  kmeans: { act: slide("Step", 11) },
  "gaussian-mixture": { act: slide("Step", 17) },
  magnets: { demo: "magnets-flat", wait: 2500 },
  friction: { act: slide("Angle of the ground", 20), wait: 500, zoom: 1.15 },
  stability: { act: async (demo) => demo.getByRole("button", { name: "Runge-Kutta 4" }).click(), wait: 500, zoom: 1.6 },
  geodesics: { act: slide("Step", 4), zoom: 1.2 },
"exact-cutting": { act: slide("Cut", 10), zoom: 1.05 },
  wear: { demo: "wear-space", wait: 5000, zoom: 1.15 },
  "rigid-2d": {
    act: async (demo) => {
      const { x, y, width, height } = await demo.locator("canvas").boundingBox();
      const { mouse } = demo.page();
      for (const [a, b] of [[[0.2, 0.55], [0.8, 0.85]], [[0.5, 0.1], [0.42, 0.95]]]) {
        await mouse.move(x + a[0] * width, y + a[1] * height);
        await mouse.down();
        await mouse.move(x + b[0] * width, y + b[1] * height, { steps: 4 });
        await mouse.up();
      }
    },
    wait: 500, zoom: 1.1,
  },
  gaussian: {},
  "gaussian-splatting": { act: async (demo) => demo.getByLabel("Keep turning").uncheck(), wait: 1500, zoom: 1.05 },
  springs: { page: "springs/#net", demo: "springs-net", wait: 900, zoom: 1.2 },
  damping: { act: slide("Time", 2.2) },
  cloth: { wait: 2500, zoom: 1.45 },
  balloon: { act: slide("Height of the plate", 12), wait: 2500, zoom: 1.3 },
  trampoline: { act: slide("Time", 0.36), zoom: 1.25 },
  joints: {
    page: "joints/#machine", demo: "joints-machine",
    act: async (demo) => demo.getByRole("button", { name: "Gears and screw" }).click(),
    wait: 1500, zoom: 1.15,
  },
  "joint-system": { count: 2, wait: 2600, zoom: 1.7 },
  "self-collision": {
    act: async (demo) => {
      await slide("Pull", 0)(demo);
      await demo.getByRole("button", { name: "Start with a loose knot" }).click();
    },
    wait: 300, zoom: 1.9,
  },
  rods: { wait: 7500, zoom: 1.1 },
  shells: { wait: 700, zoom: 1.6 },
  metal: {
    demo: "metal-cans",
    act: async (demo) => {
      await slide("Speed", 24)(demo);
      await demo.getByRole("button", { name: "Shoot at the next can" }).click();
    },
    wait: 11000, zoom: 1.05,
  },
  fracture: { demo: "fracture-3d", act: async (demo) => demo.getByRole("button", { name: "Throw the ball" }).click(), wait: 11000, zoom: 1.1 },
  skinning: { page: "skinning/#methods", demo: "skinning-methods", act: slide("Bend", 60), wait: 2500 },
  "dual-quaternions": { wait: 500, zoom: 1.1 },
  "rotation-centers": { wait: 500, zoom: 1.1 },
  "delta-mush": { act: slide("Step", 3), wait: 1500, zoom: 1.2 },
  "twist-bend": { act: slide("Part", 2), wait: 2500 },
  "soft-skin": { wait: 2500, zoom: 1.05 },
  "simulation-methods": { page: "simulation-methods/#meet", demo: "methods-meet", wait: 750, zoom: 1.9 },
  "height-field": { wait: 2500, zoom: 1.2 },
  "shallow-water": { act: async (demo) => demo.getByRole("button", { name: "Break the dam" }).click(), wait: 4500, zoom: 1.3 },
  "burning-wood": {
    demo: "burning-wood-3d",
    act: (demo) => demo.locator('[data-value="time"]').filter({ hasText: /^4[.]/ }).waitFor(),
    wait: 0,
  },
  "wildfire": { wait: 6400 },
  "weather": { act: press("Storm"), wait: 10000 },
  "lightning": { act: (demo) => demo.locator('[data-value="mast"], [data-value="ground"], [data-value="tree"], [data-value="house"]').filter({ hasText: /[1-9]/ }).first().waitFor(), wait: 60 },
  "kelvinlets": {},
  "covector-fluids": {
    act: async (demo) => {
      await demo.getByRole("checkbox", { name: "Show dye difference on the right" }).check();
      await frames(420)(demo);
    },
  },
  "stable-fluids": { wait: 14000 },
  kernels: { page: "kernels/#dam", demo: "kernels-dam", wait: 700 },
  "firm-water": { canvas: 3, act: choose("Colors", "speed", frames(118)), wait: 0, zoom: 1.15 },
  flip: { wait: 1500 },
  drops: { act: async (demo) => demo.getByRole("button", { name: "Thin tubes" }).click(), wait: 14000 },
  tearing: { act: async (demo) => demo.getByRole("button", { name: "Throw a ball" }).click(), wait: 2000, zoom: 1.15 },
  "wet-cloth": { wait: 2500, zoom: 1.3 },
  ccd: { act: slide("Speed", 8), count: 2, wait: 2000, zoom: 1.25 },
  rolling: { wait: 3500, zoom: 1.4 },
  "rough-contact": { act: slide("Load", 1500), zoom: 1.2 },
  orbits: { wait: 9000, zoom: 1.35 },
  vbd: { demo: "vbd-moves", act: slide("Move", 38), zoom: 1.32 },
  ogc: { demo: "ogc-3d", act: frames(400), zoom: 1.2 },
  lubrication: { demo: "journal", wait: 3500 },
  restitution: { demo: "restitution-3d", wait: 850, zoom: 1.08 },
  wind: { demo: "wind-3d", wait: 2500, zoom: 1.15 },
  "wind-tunnel": { wait: 14000, zoom: 1.5 },
  "suction-cup": { demo: "suction-cup-3d", wait: 2500 },
  astar: { act: slide("Place", 999), zoom: 1.05 },
  "any-angle": { act: slide("Step", 999), zoom: 1.05 },
  "jump-points": { act: slide("Place", 999), zoom: 1.05 },
  "road-maps": { act: slide("Place", 999), zoom: 1.05 },
  "informed-trees": { wait: 3000, zoom: 1.05 },
  "spanning-tree": { act: slide("Cut into groups", 3), zoom: 1.05 },
  "max-flow": { act: slide("Push", 99) },
  components: { act: slide("Step", 99) },
  communities: { act: slide("Move", 999), wait: 2500 },
  "qr-code": {},
  "noise-kinds": {},
  erosion: { wait: 7000, zoom: 1.35 },
  "compute-shaders": { act: slide("Step", 9), zoom: 1.05 },
  fem: { wait: 1500, zoom: 1.3 },
  dem: { wait: 3500 },
  "dem-3d": { wait: 9500, zoom: 1.15 },
  mud: { wait: 6200, zoom: 1.3 },
  "sand-height-map": { act: async (demo) => demo.getByRole("button", { name: "Drive a wheel" }).click(), wait: 6500, zoom: 1.3 },
  muscles: { wait: 3000 },
  "muscle-tendon": { act: slide("Weight", 6), wait: 2500, zoom: 1.1 },
  "gradient-descent": { demo: "gradient-descent-race", wait: 5000, zoom: 1.2 },
  adam: { act: slide("Step", 4), zoom: 1.15 },
  newton: { demo: "newton-map", wait: 3000 },
  "trust-region": { act: slide("Try", 2), zoom: 1.15 },
  "quasi-newton": { act: slide("Step", 12), zoom: 1.15 },
  "nelder-mead": { act: slide("Step", 16), zoom: 1.15 },
  "interior-point": { demo: "interior-point-barrier" },
  "conjugate-gradient": { act: slide("Step", 7), zoom: 1.1 },
  proximal: { act: slide("Half step", 30), zoom: 1.1 },
  pgs: { act: slide("Move", 24), zoom: 1.1 },
  annealing: { canvas: 1, wait: 10000 },
  "tabu-search": { wait: 4000 },
  "ant-colony": { demo: "ant-bridge", wait: 9000 },
  genetic: { wait: 6000 },
  "differential-evolution": { act: slide("Step", 2), zoom: 1.15 },
  metaheuristics: { canvas: 2, act: slide("Looks per second", 60), wait: 2500, zoom: 1.2 },
  kelly: { demo: "kelly-players", wait: 2500 },
  arbitrage: { act: slide("Step", 99), zoom: 1.1 },
  minimax: { zoom: 1.1 },
  "alpha-beta": { act: slide("Step", 99) },
  sudoku: { act: slide("Step", 14), zoom: 1.05 },
  paths: { demo: "paths", wait: 1200 },
  "b-spline": { demo: "b-spline-sheet", wait: 1500, zoom: 1.15 },
  "curl-noise": { demo: "curl-noise-ball", wait: 2500, zoom: 1.2 },
  "noise-colors": { canvas: 1 },
  "blue-noise": { demo: "blue-darts", wait: 9000, zoom: 1.7 },
  subdivision: { wait: 4500, zoom: 1.05 },
  "uv-mapping": { count: 2, act: slide("Unfold", 0), zoom: 1.2 },
  "decal-wear": { wait: 9000, zoom: 1.2 },
  delaunay: { demo: "delaunay-voronoi" },
  "reaction-diffusion": { act: async (demo) => demo.getByRole("button", { name: "Coral" }).click(), wait: 32000, zoom: 1.12 },
  "wave-collapse": { demo: "wave-collapse-map", act: async (demo) => demo.getByRole("button", { name: "Village" }).click(), wait: 5000, zoom: 1.2 },
  kalman: { demo: "kalman-track", wait: 2500 },
  shaders: {},
  "shader-patterns": { act: async (demo) => { await demo.getByRole("button", { name: "Kaleidoscope" }).click(); await slide("Line", 5)(demo); } },
  mpm: {
    demo: "mpm-3d",
    // The wooden ball is in the water, and the jelly has reached the shore.
    act: async (root) => {
      await root.getByLabel("Drop", { exact: true }).selectOption("wood");
      await root.getByRole("button", { name: "Drop it now" }).click();
    },
    wait: 9000,
    zoom: 1.15,
  },
  viscosity: { demo: "viscosity-layers" },
  "thick-fluids": { demo: "thick-fluids-lava", wait: 5000, zoom: 1.25 },
  terrain: { wait: 3500, zoom: 1.2 },
  trajectory: { wait: 13000, zoom: 1.2 },
  "q-learning": { demo: "q-learning", act: slide("Speed", 10), wait: 3000 },
  "policy-gradient": { canvas: 1, wait: 12000, zoom: 1.9 },
  "config-space": { demo: "config-space-tree", count: 2, wait: 4000 },
  "robot-sim": { demo: "robot-sim-real", wait: 1700, zoom: 1.25 },
  slam: { demo: "slam-drive", count: 2, act: async (demo) => demo.getByRole("button", { name: "Drive one lap" }).click(), wait: 900, zoom: 1.1 },
  urdf: { wait: 800, zoom: 1.2 },
  "diff-simulation": { wait: 3000, zoom: 1.2 },
  "learning-to-walk": { demo: "learning-to-walk-inside", wait: 6000, zoom: 1.1 },
  "inverse-rendering": { demo: "inverse-rendering-relief", canvas: 9, wait: 900 },
  constraints: { act: async (demo) => demo.getByRole("button", { name: "Rope bridge" }).click(), wait: 3000, zoom: 1.35 },
  "sewn-clothes": { act: async (demo) => demo.getByRole("button", { name: "Sew" }).click(), wait: 5000, zoom: 1.4 },
  "grain-size": { wait: 9000 },
  absorbing: {},
  "hidden-markov": {},
  memory: { wait: 5000 },
  vector: { page: "../mathlib/linear/#sec-vector", demo: "vector", act: press("Dot product", slide("Step", 4)), wait: 1600, zoom: 1.25 },
  "matrix-vector": { page: "../mathlib/linear/#sec-matrix-vector", demo: "matrix-vector", act: slide("Step", 3), wait: 1600, zoom: 1.25 },
  solve: { page: "../mathlib/linear/#sec-solve", demo: "solve", act: press("3 unknowns", slide("Step", 0)), wait: 1600, zoom: 1.2 },
  lu: { page: "../mathlib/linear/#sec-lu", demo: "lu", act: slide("Step", 4), wait: 1600, zoom: 1.35 },
  cholesky: { page: "../mathlib/linear/#sec-cholesky", demo: "cholesky", act: slide("Step", 3), wait: 1600, zoom: 1.3 },
  qr: { page: "../mathlib/linear/#sec-qr", demo: "qr", act: slide("Step", 2), wait: 1600, zoom: 1.2 },
  svd: { page: "../mathlib/linear/#sec-svd", demo: "svd", act: slide("Step", 1), wait: 1600, zoom: 1.2 },
  damped: { page: "../mathlib/linear/#sec-damped", demo: "damped", act: slide("Step", 6), wait: 1600 },
  fft: { page: "../mathlib/transforms/#sec-fft", demo: "fft-arrows" },
  dct: { page: "../mathlib/transforms/#sec-dct", demo: "dct-patterns", act: slide("Pattern", 3), wait: 900 },
  wavelet: { page: "../mathlib/transforms/#sec-wavelet", demo: "wavelet-map", wait: 900 },
  simplex: { page: "../mathlib/optimization/#sec-simplex", demo: "simplex-body", act: slide("Step", 4), wait: 1600, zoom: 1.12 },
  linesearch: { page: "../mathlib/optimization/#sec-linesearch", demo: "linesearch", act: slide("Try", 3), wait: 1600, zoom: 1.25 },
  optimization: { page: "../mathlib/optimization/#sec-pso", demo: "pso", act: slide("Step", 6), wait: 1600, zoom: 1.2 },
  lm: { page: "../mathlib/optimization/#sec-lm", demo: "lm", count: 2, act: slide("Try", 3), wait: 1600, zoom: 1.45 },
  lbfgsb: { page: "../mathlib/optimization/#sec-lbfgsb", demo: "lbfgsb", act: slide("Step", 2), wait: 1600, zoom: 1.25 },
  "graph-path": { page: "../mathlib/graph/#sec-graph", demo: "dijkstra", act: press("3D", slide("Place", 9)), wait: 1600, zoom: 1.15 },
  graph: { page: "../mathlib/graph/#sec-grid-pathfinding", demo: "robot", act: slide("Step", 23), wait: 1600, zoom: 1.15 },
  "graph-coloring": { page: "../mathlib/graph/#sec-graph-coloring", demo: "coloring", act: choose("Map", "globe", slide("Country", 22)), wait: 1600, zoom: 1.1 },
  "graph-tree": { page: "../mathlib/graph/#sec-graph-tree", demo: "traversal", count: 2, act: choose("Map", "open", slide("Square", 182)), wait: 1600 },
  "ml-dbscan": { page: "../mathlib/ml/#sec-dbscan", demo: "dbscan", act: press("3D", slide("Step", 139)), wait: 1600 },
  "ml-pca": { page: "../mathlib/ml/#sec-pca", demo: "pca", act: press("3D", press("Best plane")), wait: 2600 },
  "ml-svm": { page: "../mathlib/ml/#sec-svm", demo: "svm-rbf", act: slide("Picture", 64), wait: 1600 },
  "basic-f32": { page: "../mathlib/speed/#sec-lanes", demo: "lanes", canvas: 1, act: slide("Instruction", 2), wait: 1500, zoom: 1.12 },
  "speed-vector": { page: "../mathlib/speed/#sec-trip", demo: "trip", wait: 2600 },
  gpu: { page: "../mathlib/gpu/", demo: "cube", act: slide("Step", 5), wait: 1800, zoom: 1.05 },
  noise: { page: "../mathlib/noise/", demo: "corners", act: slide("Step", 8), wait: 2600, zoom: 1.2 },
  viz: { page: "../mathlib/viz/", demo: "heights", act: slide("Step", 5), wait: 1600, zoom: 1.15 },
  monte_carlo: { page: "../mathlib/monte_carlo/", demo: "darts", act: slide("Step", 13), wait: 1600 },
  distance: { page: "../mathlib/distance/", demo: "ways", wait: 1600, zoom: 1.25 },
  camera: { page: "../mathlib/camera/#sec-perspective", demo: "outside" },
  orthographic: { page: "../mathlib/camera/#sec-orthographic", demo: "orthographic", act: slide("Distance of the eye", 1) },
};

// Demos of mathlib: the page, the section, and the canvas or the output to show. `cover` fills the
// picture, otherwise all of it is shown. `wide` is the width of the page: on a narrow one, the text
// of a chart is larger in the picture.
const pressAll = (...names) => async (page) => {
  for (const name of names) await page.getByRole("button", { name, exact: true }).first().click();
};
const toStep = (step, ...names) => async (page) => {
  await pressAll(...names)(page);
  await page.locator(".lab-player input:visible").first().fill(String(step));
};
const MATH = {
  matrix: { page: "linear/#sec-matrix", canvas: "canvas-matrix", act: toStep(6), wide: 640 },
  storage: { page: "linear/#sec-storage", canvas: "canvas-storage", act: toStep(29, "along the rows"), wide: 860 },
  linear: { page: "linear/#sec-sparse", canvas: "canvas-sparse", wide: 760 },
  precision: { page: "linear/#sec-precision", canvas: "canvas-precision", wide: 640 },
  roots: { page: "numerical/#sec-roots", canvas: "canvas-roots", act: async (page) => {
    await pressAll("Your own formula")(page);
    await page.getByLabel("Newton starts at").fill("0.95");
    await page.locator(".lab-player input:visible").first().fill("1");
  }, wide: 520 },
  quadrature: { page: "numerical/#sec-quadrature", canvas: "canvas-quad", wide: 520 },
  derivative: { page: "numerical/#sec-diff", canvas: "canvas-diff-line", wide: 520 },
  numerical: { page: "numerical/#sec-ode", canvas: "canvas-ode-scene", act: toStep(150, "Hares and lynxes"), wide: 520 },
  interpolation: { page: "numerical/#sec-interpolation", canvas: "canvas-interpolation", act: pressAll("a smooth hill"), wide: 600 },
  recommendation: { page: "recommendation/", canvas: "canvas-recommendation" },
};

const ICP = { icp: {} };

// 3D demos and the GPU demo. They need a browser with a graphics card; without one, their pictures stay as they are.
const click = (...names) => async (page) => {
  for (const name of names) await page.getByRole("button", { name, exact: true }).click();
};
const SCENES = {
  physics: { page: "physics/", act: click("Box", "Ball", "Water", "Water", "Capsule"), wait: 3500 },
  kinematics: { page: "kinematics/" },
  render: { page: "render/" },
  allshapes: { page: "render/#allshapes" },
  curves: { page: "render/#curves" },
  aabb2d: { page: "render/#aabb2d", wide: 400, wait: 2500 },
  geometry: { page: "geometry/" },
  "speed-matrix": {
    page: "mathlib/linear/#sec-matrix-large", output: "canvas-matmul",
    // A narrow page, so that the chart is drawn in the size of the picture.
    act: async (page) => {
      await page.setViewportSize({ width: 540, height: 900 });
      await click("Run")(page);
      await page.locator("#out-large-matrix", { hasText: "takes" }).waitFor({ timeout: 60_000 });
    },
  },
};

/** Runs in the page: draws the canvases into one picture. */
function compose(canvases, { width, height, cover, zoom = 1 }) {
  const out = document.createElement("canvas");
  [out.width, out.height] = [width, height];
  const c = out.getContext("2d");
  c.fillStyle = "#ffffff";
  c.fillRect(0, 0, width, height);
  const cell = width / canvases.length;
  canvases.forEach((canvas, i) => {
    const pick = cover ? Math.max : Math.min;
    const scale = zoom * pick(cell / canvas.width, height / canvas.height);
    const [w, h] = [canvas.width * scale, canvas.height * scale];
    c.save();
    c.beginPath();
    c.rect(i * cell, 0, cell, height);
    c.clip();
    c.drawImage(canvas, i * cell + (cell - w) / 2, (height - h) / 2, w, h);
    c.restore();
  });
  return out.toDataURL("image/webp", 0.86);
}

/** Runs in the page: puts a photo into the middle of a picture. `crop` leaves out its empty border. */
async function frame({ photo, width, height, crop }) {
  const image = new Image();
  image.src = `data:image/png;base64,${photo}`;
  await image.decode();
  const out = document.createElement("canvas");
  [out.width, out.height] = [width, height];
  const c = out.getContext("2d");
  c.fillStyle = "#ffffff";
  c.fillRect(0, 0, width, height);
  let [left, top, wide, high] = [0, 0, image.width, image.height];
  if (crop) {
    // Leave out the empty border.
    const probe = document.createElement("canvas");
    [probe.width, probe.height] = [wide, high];
    const context = probe.getContext("2d");
    context.drawImage(image, 0, 0);
    const { data } = context.getImageData(0, 0, wide, high);
    const xs = [];
    const ys = [];
    for (let i = 0; i < data.length; i += 4) {
      if (data[i] + data[i + 1] + data[i + 2] > 740) continue;
      xs.push((i / 4) % wide);
      ys.push(Math.floor(i / 4 / wide));
    }
    const range = (all) => all.reduce(([a, b], v) => [Math.min(a, v), Math.max(b, v)], [Infinity, -Infinity]);
    const [[x0, x1], [y0, y1]] = [range(xs), range(ys)];
    [left, top, wide, high] = [x0, y0, x1 - x0 + 1, y1 - y0 + 1];
  }
  const margin = crop ? 24 : 0;
  const scale = Math.min((width - 2 * margin) / wide, (height - 2 * margin) / high, 2.5);
  const [w, h] = [wide * scale, high * scale];
  c.drawImage(image, left, top, wide, high, (width - w) / 2, (height - h) / 2, w, h);
  return out.toDataURL("image/webp", 0.86);
}

/** A browser that can draw with WebGPU, or null. */
async function withGraphics() {
  for (const channel of ["msedge", "chrome"]) {
    try {
      const found = await chromium.launch({ channel, args: ["--enable-unsafe-webgpu", "--ignore-gpu-blocklist"] });
      const page = await found.newPage();
      await page.goto(`http://localhost:${PORT}/`);
      if (await page.evaluate(async () => Boolean(await navigator.gpu?.requestAdapter()))) {
        await page.close();
        return found;
      }
      await found.close();
    } catch {
      // Not installed: try the next one.
    }
  }
  return null;
}

/** Runs `work` for all items, a few at a time. One broken page does not stop the others. */
async function each(items, work, from = browser) {
  const queue = [...items];
  await Promise.all(Array.from({ length: 4 }, async () => {
    for (let item = queue.shift(); item; item = queue.shift()) {
      const page = await from.newPage({ viewport: { width: 1100, height: 900 } });
      page.on("pageerror", (e) => console.error(item[0], e.message));
      // This browser has no graphics card, and the pages would draw coarser because of that.
      await page.route("**/js/pace.js", async (route) => {
        const response = await route.fetch();
        await route.fulfill({ response, body: (await response.text()).replace("[0.04, 0.35]", "[Infinity, 1]") });
      });
      try {
        await work(page, ...item);
      } catch (error) {
        process.exitCode = 1;
        console.error(`${item[0]}: ${error.message.split("\n")[0]}`);
      } finally {
        await page.close();
      }
    }
  }));
}

setPriority(constants.priority.PRIORITY_LOW);
const wanted = process.argv.slice(2);
const chosen = (table) => Object.entries(table).filter(([name]) => !wanted.length || wanted.includes(name));
const server = spawn(process.execPath, [fileURLToPath(new URL("serve.mjs", import.meta.url)), "site", String(PORT)]);
await new Promise((ready, failed) => {
  server.stdout.once("data", ready);
  server.once("exit", () => failed(new Error(`port ${PORT} is in use`)));
});
const browser = await chromium.launch({ executablePath: process.env.CHROMIUM_PATH || undefined });
try {
  mkdirSync(OUT, { recursive: true });
  const save = async (name, locator, options) => {
    const url = await locator.evaluateAll(compose, { width: WIDTH, height: HEIGHT, ...options });
    store(name, url);
  };
  const store = (name, url) => {
    const bytes = Buffer.from(url.split(",")[1], "base64");
    writeFileSync(`${OUT}${name}.webp`, bytes);
    console.log(name, `${(bytes.length / 1024).toFixed(1)} KB`);
  };
  /** Tables and text: a photo of the element in the middle of the picture. */
  const saveOutput = async (page, name, element) => {
    await element.evaluate((el) => {
      el.style.cssText += "; width: max-content; max-width: 460px; padding: 10px; background: #fff; border: 0";
    });
    const photo = (await element.screenshot({ scale: "device" })).toString("base64");
    store(name, await page.evaluate(frame, { photo, width: WIDTH, height: HEIGHT, crop: true }));
  };
  /** 3D: a photo of the canvas, because its pixels cannot be read later. */
  const saveScene = async (gpu, name, { page: path, output, act, wait = 1200, wide = WIDTH }) => {
    const page = await gpu.newPage({ viewport: { width: 1100, height: 900 } });
    // Lines are one pixel wide, so scenes made of lines need a small canvas to stay visible.
    await page.addInitScript((wide) => addEventListener("DOMContentLoaded", () => {
      const size = `width: ${wide}px !important; height: ${(wide * 9) / 16}px !important`;
      document.head.insertAdjacentHTML("beforeend", `<style>#canvas.stage { ${size}; border: 0; border-radius: 0 }</style>`);
    }), wide);
    await page.goto(`http://localhost:${PORT}/${path}`);
    await page.waitForTimeout(1500);
    await act?.(page);
    await page.waitForTimeout(wait);
    if (output) {
      await saveOutput(page, name, page.locator(`#${output}`));
    } else {
      const photo = (await page.locator("#canvas").screenshot({ scale: "css" })).toString("base64");
      store(name, await page.evaluate(frame, { photo, width: WIDTH, height: HEIGHT }));
    }
    await page.close();
  };
  const saveDemo = async (page, name, { page: path = `${name}/`, demo = path.split("/")[0], canvas = 0, count = 1, act, wait = 400, zoom, studio }) => {
    await page.goto(`http://localhost:${PORT}/demos/${path}`);
    const root = page.locator(`[data-demo="${demo}"]`);
    // A demo starts when it scrolls into view.
    await root.scrollIntoViewIfNeeded();
    await root.and(page.locator('[data-state="ready"]')).waitFor({ timeout: 30_000 });
    if (studio) {
      const viewport = root.frameLocator("iframe").getByTestId("canvas");
      const photo = (await viewport.screenshot({ scale: "css" })).toString("base64");
      store(name, await page.evaluate(frame, { photo, width: WIDTH, height: HEIGHT, crop: true }));
      return;
    }
    await page.addStyleTag({ content: `.demo .stage { width: ${Math.floor(WIDTH / count)}px !important; height: ${HEIGHT}px !important; border: 0 }` });
    // The page is shorter now, and a demo out of view does not draw.
    await root.scrollIntoViewIfNeeded();
    await act?.(root);
    await page.waitForTimeout(wait);
    const stages = root.locator("canvas.stage");
    await save(name, count > 1 ? stages : stages.nth(canvas), { cover: true, zoom });
  };
  await each(chosen(DEMOS).filter(([, { card }]) => !card), saveDemo);
  await each(chosen(ICP), async (page, name) => {
    await page.goto(`http://localhost:${PORT}/pointsetregistration/`);
    await page.locator('#icp[data-state="ready"]').waitFor({ timeout: 30_000 });
    await page.getByRole("slider", { name: "Step" }).fill("3");
    await page.waitForTimeout(200);
    await save(name, page.locator("#icp canvas"), { cover: true, zoom: 1.2 });
  });
  await each(chosen(MATH), async (page, name, { page: path, canvas, output, click, act, wide = 1100, cover = false }) => {
    await page.setViewportSize({ width: wide, height: 900 });
    await page.goto(`http://localhost:${PORT}/mathlib/${path}`);
    await page.waitForTimeout(1200);
    if (click) {
      await page.locator("button:visible").filter({ hasText: click }).first().click();
      await page.waitForTimeout(300);
    }
    if (act) {
      await act(page);
      await page.waitForTimeout(300);
    }
    if (canvas) await save(name, page.locator(`#${canvas}`), { cover });
    else await saveOutput(page, name, page.locator(`#${output}`));
  });
  const scenes = chosen(SCENES);
  const onCard = chosen(DEMOS).filter(([, { card }]) => card);
  const gpu = scenes.length + onCard.length ? await withGraphics() : null;
  if (gpu) {
    await each(onCard, saveDemo, gpu);
    await Promise.all(scenes.map(([name, scene]) => saveScene(gpu, name, scene)));
    await gpu.close();
  } else if (scenes.length + onCard.length) {
    console.log("No browser with a graphics card (Edge or Chrome): the pictures of the 3D demos stay as they are.");
  }
} finally {
  await browser.close();
  server.kill();
}
