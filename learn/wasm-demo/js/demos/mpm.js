// Jelly, snow, sand, paste and water in one box, all with the same method.

import { INKS, drawDisc, drawNodes, drawParticles, drawWalls, squares } from "../materials.js";
import { View, colors, fade } from "../view.js";
import { Stopwatch, caption, choice, controls, digits, legend, readouts, stage } from "../ui.js";

const [COLUMNS, ROWS, CELL] = [60, 34, 0.025];
const [WIDTH, HEIGHT] = [COLUMNS * CELL, ROWS * CELL];
const FRAME = 1 / 60;
const HAND = 0.07;
const NAMES = ["jelly", "snow", "sand", "paste", "water"];
const LIMITS = { jelly: 0, snow: 10, sand: 35, paste: 400, water: 0 };
const VISCOSITY = { jelly: 0, snow: 0, sand: 0, paste: 20, water: 0.001 };

const SCENES = {
  four: {
    name: "Side by side",
    text: "Four blocks of the same size fall at the same time. The jelly bounces, the snow stays pressed at the bottom, the sand becomes a heap, and the paste slumps a little and stops.",
    build(lab) {
      ["jelly", "snow", "sand", "paste"].forEach((name, i) => {
        const x = 0.075 + 0.375 * i;
        lab.addBlock(NAMES.indexOf(name), x, 0.15, x + 0.225, 0.525);
      });
    },
  },
  ball: {
    name: "Snowball",
    text: "A snowball hits a post. Where it is pressed, it gets harder and sticks together. Where it is pulled, it gets softer and falls apart. Nobody told it where to break.",
    build(lab) {
      lab.addBlock(1, 0.8, 0, 1.5, 0.05);
      lab.addBall(1, 0.3, 0.5, 0.17, 5, 0.8);
    },
    posts: [[0.95, 0.45, 0.08]],
  },
  pour: {
    name: "Pour sand",
    text: "Sand falls onto a post and then onto the floor. The heap grows, but its sides never get steeper than the angle of the slider for long.",
    build() {},
    posts: [[0.75, 0.38, 0.08]],
    pour(lab, time, count) {
      if (count < 1900) lab.addBlock(2, 0.7, 0.75, 0.8, 0.8);
    },
  },
  swim: {
    name: "Swim",
    text: "Two balls of jelly fall into water. The left one is lighter than water and swims. The right one is heavier and sinks. No rule says that they float: the water below presses harder than the water above.",
    build(lab) {
      lab.addBlock(4, 0, 0, WIDTH, 0.25);
      lab.addBall(0, 0.4, 0.5, 0.11, 0, 0);
      lab.addBall(5, 1.1, 0.5, 0.11, 0, 0);
    },
  },
};

export function mount(root, { MpmLab }) {
  const scene = choice(root, "Scene", Object.entries(SCENES).map(([id, { name }]) => [id, name]), "four", () => restart());
  const canvas = stage(root, "A box with jelly, snow, sand, paste or water. Push it with the pointer.");
  canvas.style.aspectRatio = `${WIDTH + 0.06} / ${HEIGHT + 0.04}`;
  canvas.style.height = "auto";
  const view = new View(canvas, { flat: true, target: [WIDTH / 2, HEIGHT / 2, 0], fit: [WIDTH / 2 + 0.03, HEIGHT / 2 + 0.02] });
  legend(root, NAMES.map((name) => [INKS[name], name[0].toUpperCase() + name.slice(1)]));
  const say = caption(root);
  const numbers = readouts(root, { count: "Particles", steps: "Steps for a picture", time: "Computing time for a picture" });
  const bar = controls(root);
  const stiff = bar.slider("Stiffness", { min: -2, max: 1, step: 0.5, value: 0, format: (v) => `× ${digits(2 ** v, 2)}` }, () => settings());
  const angle = bar.slider("Angle of the sand", { min: 5, max: 50, value: 35, format: (v) => `${v}°` }, () => settings());
  const grid = bar.toggle("Show the grid", false);
  bar.button("Start again", () => restart());
  const watch = new Stopwatch();
  // The number of a material is its place in this list. The last one is a second, heavier jelly.
  const names = [...NAMES, "jelly"];
  let [lab, shade, steps, time, pointer] = [null, [], 0, 0, null];

  function settings() {
    names.forEach((name, i) => {
      lab.setMaterial(i, name, 2 ** stiff.value, name === "sand" ? angle.value : LIMITS[name], VISCOSITY[name]);
    });
    if (scene.value === "swim") {
      lab.setDensity(0, 500);
      lab.setDensity(5, 1800);
    }
  }

  function restart() {
    lab?.free();
    lab = new MpmLab(COLUMNS, ROWS, CELL);
    for (const name of names) lab.addMaterial(name, 1, LIMITS[name], VISCOSITY[name]);
    lab.setWorld(0, -9.81, 0.6, false);
    settings();
    SCENES[scene.value].build(lab);
    shade = [...squares(lab.places(), 0.075)];
    [time, steps, pointer] = [0, 0, null];
    watch.value = 0;
    say(SCENES[scene.value].text);
  }

  const at = (event) => {
    const [x, y] = view.unproject(event);
    return [Math.max(-HAND, Math.min(WIDTH + HAND, x)), Math.max(0, Math.min(HEIGHT, y))];
  };
  canvas.addEventListener("pointerdown", (event) => {
    const place = at(event);
    pointer = { goal: place, place };
    canvas.setPointerCapture(event.pointerId);
  });
  canvas.addEventListener("pointermove", (event) => pointer && (pointer.goal = at(event)));
  for (const end of ["pointerup", "pointercancel"]) canvas.addEventListener(end, () => (pointer = null));

  function hands() {
    const posts = (SCENES[scene.value].posts ?? []).flatMap(([x, y, r]) => [x, y, r, 0, 0]);
    if (!pointer) return posts;
    // The hand follows the pointer with at most 3 meters per second.
    const way = [0, 1].map((k) => pointer.goal[k] - pointer.place[k]);
    const share = Math.min(1, (3 * FRAME) / Math.max(1e-9, Math.hypot(...way)));
    pointer.place = pointer.place.map((x, k) => x + share * way[k]);
    return [...posts, ...pointer.place, HAND, ...way.map((w) => (share * w) / FRAME)];
  }

  function draw() {
    view.clear();
    drawWalls(view, WIDTH, HEIGHT);
    drawParticles(view, lab, names, shade, 0.55 * CELL);
    if (grid.checked) {
      const { context: c } = view;
      const [left, floor, , k] = view.project([0, 0, 0]);
      c.strokeStyle = fade(colors.muted, 0.25);
      c.lineWidth = 0.5;
      c.beginPath();
      for (let i = 0; i <= COLUMNS; i++) c.rect(left + i * CELL * k, floor - HEIGHT * k, 0, HEIGHT * k);
      for (let j = 0; j <= ROWS; j++) c.rect(left, floor - j * CELL * k, WIDTH * k, 0);
      c.stroke();
      drawNodes(view, lab, CELL, 0.02);
    }
    for (const [x, y, r] of SCENES[scene.value].posts ?? []) drawDisc(view, x, y, r);
    if (pointer) drawDisc(view, ...pointer.place, HAND);
    view.flush();
    numbers.set({ count: lab.count.toLocaleString("en-US"), steps, time: `${digits(watch.value, 2)} ms` });
  }

  restart();
  return {
    redraw: draw,
    frame() {
      const { pour } = SCENES[scene.value];
      const before = time;
      time += FRAME;
      if (pour && Math.floor(time / 0.06) > Math.floor(before / 0.06)) {
        pour(lab, time, lab.count);
        const band = Math.floor(time / 0.6) & 1;
        while (shade.length < lab.count) shade.push(band);
      }
      lab.setDiscs(new Float32Array(hands()));
      steps = watch.run(() => lab.advance(FRAME));
      draw();
      view.dirty = false;
    },
  };
}
