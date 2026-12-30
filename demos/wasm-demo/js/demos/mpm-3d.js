// Sand, water, snow and jelly together in one glass tank in 3D, and things that drop into it.

import { INKS } from "../materials.js";
import { Grains } from "../spheres.js";
import { iconButton } from "../icons.js";
import { clickable } from "../surface.js";
import { View, colors, mix } from "../view.js";
import { Stopwatch, caption, choice, controls, digits, legend, readouts, stage } from "../ui.js";

const [NX, NY, NZ, CELL] = [22, 13, 10, 0.05];
const TANK = [NX * CELL, NY * CELL, NZ * CELL];
const [W, H, D] = TANK;
const GAP = CELL / 2;
export const NAMES = ["jelly", "snow", "sand", "paste", "water"];
const VISCOSITY = [0, 0, 0, 25, 0.001];
const [JELLY, SNOW, SAND, , WATER] = [0, 1, 2, 3, 4];
/** Density in kilograms per cubic meter, and the place in the palette. */
export const HARD = { steel: [7850, 5], stone: [2600, 7], wood: [600, 6] };
const DROPS = { steel: "Steel ball", wood: "Wooden ball", jelly: "Jelly", snow: "Snowball", sand: "Sand", water: "Water" };
const RADIUS = 0.075;
const MOST = 13_000;
/** Fresh snow, half as stiff as in 2D, so that the tank needs fewer steps. */
const SOFT = [1, 0.5, 1, 1, 1];
/** Milliseconds of work for a picture. If more is needed, the film runs slower instead of jerking. */
export const budget = (dt) => Math.min(24, Math.max(14, 600 * dt));

const block = (lab, kind, ...box) => lab.addBlock(kind, new Float32Array(box));
const lump = (lab, kind, place, radius, speed = [0, 0, 0]) => lab.addBall(kind, new Float32Array([...place, radius, ...speed]));

const SCENES = {
  tank: {
    name: "One tank",
    text: "All of them share one grid, and nothing in the program treats their contacts. The jelly slides down the beach, the snow swims, and wood comes up again. Click into the tank to drop something.",
    build(lab) {
      for (let i = 0; i < NX; i++) {
        const sand = GAP * Math.round(Math.max(0.025, 0.27 - 0.46 * i * CELL) / GAP);
        block(lab, SAND, i * CELL, 0, 0, (i + 1) * CELL, sand, D);
        if (sand < 0.175) block(lab, WATER, i * CELL, sand, 0, (i + 1) * CELL, 0.175, D);
      }
      block(lab, JELLY, 0.05, 0.3, 0.025, 0.225, 0.475, 0.2);
      lump(lab, SNOW, [0.14, 0.36, 0.37], 0.09);
      lump(lab, SNOW, [0.14, 0.5, 0.37], 0.06);
    },
    drops: [[0.6, "wood", [0.72, 0.3]], [1.4, "steel", [0.95, 0.2]]],
  },
  pour: {
    name: "Pour sand",
    text: "Sand runs onto a stone ball. The heap grows, but its sides stay flatter than the angle of friction, because then the grains cannot hold each other any more.",
    build: (lab) => lab.setSpheres(new Float32Array([W / 2, 0.12, D / 2, 0.12, 0, 0, 0, 0])),
    pour: [W / 2, 0.58, D / 2],
  },
  post: {
    name: "Snowball",
    text: "A snowball hits a stone ball that is fixed. Where the snow is pressed, it gets harder and sticks together. Where it is pulled, it falls apart.",
    build(lab) {
      block(lab, SNOW, 0.55, 0, 0, W, 0.05, D);
      lump(lab, SNOW, [0.2, 0.36, D / 2], 0.15, [4.5, 0.9, 0]);
      lab.setSpheres(new Float32Array([0.72, 0.3, D / 2, 0.11, 0, 0, 0, 0]));
    },
  },
  space: {
    name: "No gravity",
    text: "Without gravity, only the glass can change the momentum of everything together. While jelly, snow and the steel ball hit each other, the number stays the same. Then the first one touches a wall.",
    gravity: 0,
    build(lab) {
      lump(lab, JELLY, [0.33, 0.27, D / 2], 0.13, [0.6, 0, 0]);
      lump(lab, SNOW, [0.86, 0.36, D / 2], 0.12, [-0.7, 0, 0]);
      lab.setSpheres(new Float32Array([0.62, 0.29, D / 2, 0.06, 0, 0, 0, HARD.steel[0] * (4 / 3) * Math.PI * 0.06 ** 3]));
    },
  },
};

/** The color of sand, which stays the same on a dark page. */
export const SANDY = "#d9b36c";
/** Colors for `Grains`: the five materials, steel, wood and stone. */
export const palette = () => [
  ...NAMES.map((name) => (name === "snow" ? mix(colors.shape, "#ffffff", 0.72) : name === "sand" ? SANDY : colors[INKS[name]])),
  "#8d99a8", "#a8683a", "#80786c",
];

export function mount(root, { Mpm3Lab }) {
  const scene = choice(root, "3D scene", Object.entries(SCENES).map(([id, { name }]) => [id, name]), "tank", restart);
  const canvas = stage(root, "A glass tank with sand, water, snow and jelly in 3D. Drag to turn, click to drop something", "tall");
  const view = new View(canvas, { target: [W / 2, 0.4 * H, D / 2], fit: [0.68, 0.44], yaw: 0.42, pitch: 0.3 });
  const grains = new Grains(view, { tank: TANK, radius: 0.62 * GAP });
  root.style.setProperty("--grains", SANDY);
  legend(root, ["jelly", "snow", "sand", "water"].map((name) => [name === "sand" ? "grains" : INKS[name], name[0].toUpperCase() + name.slice(1)]));
  const say = caption(root);
  const bar = controls(root);
  const drop = bar.select("Drop", Object.entries(DROPS), "steel");
  const paint = bar.select("Color", [["kind", "Material"], ["speed", "Speed, 0 to 2 m/s"], ["pressure", "Pressure, 0 to 5 kPa"]], "kind");
  const cut = bar.slider("Cut away", { min: 0, max: 90, step: 5, value: 0, format: (v) => `${v} %` });
  const angle = bar.slider("Angle of friction", { min: 15, max: 45, value: 35, format: (v) => `${v}°` }, (v) => lab.setMaterial(SAND, "sand", 1, v, 0));
  iconButton(bar, "pour", "Drop it now", () => release([0.35 + 0.6 * Math.random(), 0.15 + 0.2 * Math.random()]));
  iconButton(bar, "again", "Start again", () => restart());
  const out = readouts(root, { count: "Particles", mass: "Mass", momentum: "Momentum", volume: "Volume kept", film: "Speed of the film", time: "Computing time" });
  clickable(view, (event) => {
    const { origin, direction } = view.ray(event);
    const t = (0.25 - origin[1]) / direction[1];
    if (t > 0) release([origin[0] + t * direction[0], origin[2] + t * direction[2]]);
  });

  const watch = new Stopwatch();
  let lab, balls, clock, waiting, film;

  function restart() {
    lab?.free();
    lab = new Mpm3Lab(NX, NY, NZ, CELL);
    NAMES.forEach((name, i) => lab.addMaterial(name, SOFT[i], { snow: 10, sand: angle.value, paste: 400 }[name] ?? 0, VISCOSITY[i]));
    const { build, text, gravity = -9.81, drops = [] } = SCENES[scene.value];
    lab.setWorld(0, gravity, 0, 0.55, false);
    build(lab);
    balls = scene.value === "tank" ? [] : [scene.value === "space" ? "steel" : "stone"];
    [clock, waiting, film, watch.value] = [0, [...drops], 1, 0];
    say(text);
  }

  /** Lets the chosen thing fall from the top above a place on the floor. */
  function release([x, z], what = drop.value) {
    if (lab.count > MOST) return say("The tank is full. Start again to drop more.");
    const inside = (v, size) => Math.min(size - RADIUS - 0.01, Math.max(RADIUS + 0.01, v));
    const place = [inside(x, W), H - RADIUS - 0.01, inside(z, D)];
    if (!HARD[what]) return lump(lab, NAMES.indexOf(what), place, 1.2 * RADIUS);
    const mass = HARD[what][0] * (4 / 3) * Math.PI * RADIUS ** 3;
    const all = [...lab.spheres(), ...place, RADIUS, 0, 0, 0, mass];
    balls.push(what);
    if (balls.length > 6) {
      balls.shift();
      all.splice(0, 8);
    }
    lab.setSpheres(new Float32Array(all));
  }

  function move(dt) {
    const start = performance.now();
    let rest = Math.min(dt, 1 / 30);
    const wanted = rest;
    while (rest > 1e-6 && performance.now() - start < budget(dt)) rest -= lab.step(rest);
    const done = wanted - Math.max(0, rest);
    film += 0.05 * (done / wanted - film);
    const { pour } = SCENES[scene.value];
    if (pour && lab.count < 5500 && Math.floor((clock + done) / 0.05) > Math.floor(clock / 0.05)) lump(lab, SAND, pour, 0.045, [0, -1.2, 0]);
    clock += done;
    if (waiting.length && clock > waiting[0][0]) {
      const [, what, place] = waiting.shift();
      release(place, what);
    }
  }

  function draw() {
    view.clear();
    const flat = lab.spheres();
    const values = paint.value === "speed" ? lab.speeds() : paint.value === "pressure" ? lab.pressures() : null;
    grains.render({
      places: lab.places(),
      kinds: lab.kinds(),
      palette: palette(),
      balls: balls.map((name, i) => ({ place: [...flat.slice(8 * i, 8 * i + 3)], radius: flat[8 * i + 3], kind: HARD[name][1] })),
      values,
      range: [0, paint.value === "speed" ? 2 : 5000],
      scale: [colors["seq-0"], colors["seq-1"]],
      cut: cut.value ? D * (1 - cut.value / 100) : undefined,
    });
    view.flush();
  }

  /** The mean over all particles. */
  function volume() {
    const count = NAMES.map(() => 0);
    for (const kind of lab.kinds()) count[kind]++;
    const sum = count.reduce((all, n, kind) => all + (n ? n * lab.volumeShare(kind) : 0), 0);
    return sum / Math.max(1, lab.count);
  }

  let told = 0;
  restart();
  return {
    redraw: draw,
    frame(dt) {
      watch.run(() => move(dt));
      draw();
      told -= dt;
      if (told > 0) return;
      told = 0.2;
      out.set({
        count: lab.count.toLocaleString("en-US"),
        mass: `${digits(lab.mass(), 3)} kg`,
        momentum: `${digits(Math.hypot(...lab.momentum()), 3)} kg m/s`,
        volume: `${Math.round(100 * volume())} %`,
        film: `${Math.round(100 * film)} %`,
        time: `${digits(watch.value, 2)} ms`,
      });
    },
  };
}
