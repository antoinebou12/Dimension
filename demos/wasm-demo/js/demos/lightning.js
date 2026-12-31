// A storm above a house, a tree and a mast. Each bolt grows by itself.

import { View, draggable, mix } from "../view.js";
import { Stopwatch, caption, controls, readouts, stage } from "../ui.js";
import { drawBolt, drawNight } from "../lightning.js";

/** Cells to each side and up, and meters for one of them. */
const [SIDE, UP, CELL] = [90, 90, 2];
/** Voltage of the storm for each cell of height, in units of one piece of the bolt. */
const STORM = 0.3;
const MOST = 4000;
const [HOUSE, TREE] = [[-44, 26], [40, -22]];
const [ROOF, TOP] = [14, 20];
const HALF = (SIDE * CELL) / 2;
const NAMES = { mast: "Mast", tree: "Tree", house: "House", ground: "Ground" };
const calm = matchMedia("(prefers-reduced-motion: reduce)").matches;

const cell = (meters) => Math.round((meters + HALF) / CELL - 0.5);
const place = (x, y, z) => [(x + 0.5) * CELL - HALF, (y + 0.5) * CELL, (z + 0.5) * CELL - HALF];

export function mount(root, { BoltLab }) {
  const canvas = stage(root, "A bolt of lightning grows from a cloud to the ground, where a house, a tree and a mast stand. Drag to turn the view, or drag the mast.", "tall grab");
  const say = caption(root);
  const bar = controls(root);
  const tall = bar.slider("Height of the mast", { min: 0, max: 80, step: 4, value: 48, format: (v) => (v ? `${v} m` : "none") }, () => next());
  const picky = bar.slider("How picky the bolt is", { min: 4, max: 14, step: 1, value: 8 }, () => next());
  bar.button("Next bolt", () => next());
  const numbers = readouts(root, { ...Object.fromEntries(Object.entries(NAMES).map(([id, name]) => [id, `${name} hit`])), pieces: "Pieces of this bolt", spots: "Places to grow", time: "Computing time for a picture" });
  const view = new View(canvas, { target: [0, 84, 0], fit: [118, 98], yaw: 0.5, pitch: 0.1 });
  const watch = new Stopwatch();
  const hits = { mast: 0, tree: 0, house: 0, ground: 0 };
  let mast = [-6, -4];
  let [lab, seed, flat, way, hit, since, spots] = [null, 5, new Float32Array(), [], null, 0, 0];

  function next() {
    lab?.free();
    lab = new BoltLab(SIDE, UP, SIDE, picky.value, seed++);
    lab.setGround(STORM);
    if (tall.value) lab.addMetal(...mast.map(cell), tall.value / CELL);
    lab.addMetal(...HOUSE.map(cell), ROOF / CELL);
    lab.addMetal(...TREE.map(cell), TOP / CELL);
    const spread = () => Math.round(SIDE / 2 + (Math.random() - 0.5) * 34);
    lab.start(spread(), UP - 1, spread());
    [flat, way, hit, since, spots] = [lab.pieces(), [], null, 0, 26];
  }

  draggable(view, () => (tall.value ? [{ at: [mast[0], 0, mast[1]], reach: 30, move: (_, event) => {
    const { origin, direction } = view.ray(event);
    const t = -origin[1] / direction[1];
    if (t < 0) return;
    const inside = (x) => Math.max(-HALF + 6, Math.min(HALF - 6, x));
    mast = [inside(origin[0] + t * direction[0]), inside(origin[2] + t * direction[2])];
    next();
  } }] : []));

  /** Which thing stands where the bolt ended. */
  function name(kind) {
    if (kind === 1) return "ground";
    const [x, , z] = lab.end();
    const near = ([a, b]) => Math.hypot(cell(a) - x, cell(b) - z);
    const all = { house: near(HOUSE), tree: near(TREE), mast: tall.value ? near(mast) : 1e9 };
    return Object.keys(all).reduce((a, b) => (all[a] < all[b] ? a : b));
  }

  function grow() {
    const count = lab.count();
    const kind = lab.grow(4 + Math.round(count / 50));
    flat = lab.pieces();
    spots = lab.spots().length / 4;
    if (!kind && count < MOST) return;
    hit = kind ? name(kind) : "air";
    if (kind) hits[hit]++;
    way = kind ? [...lab.way()] : [];
    since = 0;
  }

  const WORDS = {
    mast: "The mast caught it. A thick wire takes the current into the ground, and the house stays whole. That is what a lightning rod is for.",
    house: "The house was hit. Drag the mast closer, or make it higher.",
    tree: "The tree was hit. It stands higher than the ground, and its wet wood conducts. So never wait under a tree during a storm.",
    ground: "The bolt found the open ground. If the mast is far away, its pull is too weak to bring the bolt over.",
    air: "This bolt spread out into the air and never came down. Most real ones stay in the clouds, too.",
  };
  function explain() {
    if (hit) return WORDS[hit];
    return "A thin channel looks for a way down. It grows most likely where the field pulls most, and that is at its tips. In the sky, this takes about a fiftieth of a second.";
  }

  function drawPlace(flash) {
    const lit = (color, share = 0.8) => mix(color, "#c9d2ff", share * flash);
    const [low, high] = [-HALF, HALF];
    view.polygon([[low, 0, low], [high, 0, low], [high, 0, high], [low, 0, high]], { fill: lit("#1b2430", 0.45), lift: -1e5 });
    for (let k = low; k <= high; k += 30) {
      view.line([k, 0, low], [k, 0, high], lit("#2a3646", 0.5), 1, { lift: -1e4 });
      view.line([low, 0, k], [high, 0, k], lit("#2a3646", 0.5), 1, { lift: -1e4 });
    }
    const [x, z] = HOUSE;
    view.box([x, 4, z], [8, 4, 6], [1, 0, 0, 0], lit("#6b5a50"));
    const [eave, ridge] = [8, ROOF];
    const roof = lit("#7c3d34");
    view.polygon([[x - 9, eave, z - 7], [x + 9, eave, z - 7], [x + 9, ridge, z], [x - 9, ridge, z]], { fill: view.shade(roof, [0, 0.7, -0.7]), lift: 3 });
    view.polygon([[x - 9, eave, z + 7], [x + 9, eave, z + 7], [x + 9, ridge, z], [x - 9, ridge, z]], { fill: view.shade(roof, [0, 0.7, 0.7]), lift: 3 });
    for (const end of [-8, 8]) view.polygon([[x + end, eave, z - 6], [x + end, eave, z + 6], [x + end, ridge - 0.6, z]], { fill: lit("#6b5a50"), lift: 2 });
    for (const side of [-3.5, 3.5]) view.polygon([[x + side - 1.2, 3, z + 6.1], [x + side + 1.2, 3, z + 6.1], [x + side + 1.2, 6, z + 6.1], [x + side - 1.2, 6, z + 6.1]], { fill: "#ffcf7a", lift: 4 });

    const [a, b] = TREE;
    view.line([a, 0, b], [a, 9, b], lit("#4d3b2c"), 5);
    for (const [dx, y, dz, r] of [[0, 14, 0, 6.5], [-4, 10, 2, 4.5], [4, 10.5, -2, 4.8], [1, 10, 4, 4.2]]) view.ball([a + dx, y, b + dz], r, lit("#2f5238"));

    if (tall.value) {
      view.line([mast[0], 0, mast[1]], [mast[0], tall.value, mast[1]], lit("#aab4c4"), 3);
      view.dot([mast[0], tall.value, mast[1]], 3, "#ff6b57", { ring: false, lift: 5 });
      view.dot([mast[0], 0, mast[1]], 6, "#aab4c4", { lift: 2 });
    }
  }

  function draw() {
    // One soft flash for each bolt. Real ones flicker, which is not good for all eyes.
    const flash = hit && way.length ? Math.exp(-since / 0.45) : 0;
    view.clear();
    drawNight(view, calm ? 0 : flash);
    drawPlace(calm ? 0 : flash);
    const faint = hit ? 0.25 + 0.75 * Math.exp(-since / 0.7) : 1;
    drawBolt(view, flat, place, { flash: way.length ? Math.max(flash, 0.35 * faint) : 0, way, faint });
    view.flush();
    numbers.set({ ...Object.fromEntries(Object.entries(hits).map(([id, n]) => [id, `${n}×`])), pieces: String(lab.count()), spots: String(spots), time: `${watch.value.toFixed(1)} ms` });
    say(explain());
  }

  next();
  return {
    redraw: draw,
    frame(dt) {
      watch.run(() => {
        since += dt;
        if (!hit) grow();
        else if (since > 3.2) next();
        draw();
      });
    },
  };
}
