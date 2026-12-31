// Lava runs down a volcano. It cools at its surface, gets thicker, and stops.

import { Hills } from "../hills.js";
import { View, mix } from "../view.js";
import { Stopwatch, caption, controls, digits, readouts, stage } from "../ui.js";

const SPACING = 0.1;
const COUNT = [11, 8, 11];

const smooth = (a, b, v) => {
  const t = Math.min(1, Math.max(0, (v - a) / (b - a)));
  return t * t * (3 - 2 * t);
};
/** A cone with a crater, whose rim is lower on the side to the front. */
function volcano(x, z) {
  const r = Math.hypot(x, z);
  const angle = Math.atan2(x, z);
  const gully = 0.05 * Math.sin(7 * angle + 2 * r) * smooth(0.5, 1.4, r);
  const cone = 2.45 * Math.exp(-Math.hypot(r, 0.35) / 1.5);
  const crater = 0.7 * (1 - smooth(0.1, 0.62, r));
  const channel = 0.34 * Math.exp(-((angle / 0.36) ** 2)) * smooth(0.2, 0.5, r) * (1 - smooth(1.8, 2.7, r));
  return cone - crater - channel + gully;
}

const GLOW = [[450, "#2a2422"], [700, "#7a1a0c"], [900, "#d8360a"], [1050, "#ff7a12"], [1200, "#ffd24a"]];
/** From black over red and orange to yellow, as hot rock glows. */
function glow(degrees) {
  const k = Math.max(1, GLOW.findIndex(([d]) => degrees <= d));
  const [[a, from], [b, to]] = [GLOW[k - 1], GLOW[k]];
  return mix(from, to, Math.min(1, Math.max(0, (degrees - a) / (b - a))));
}

export function mount(root, { PhysicsWorld }) {
  const canvas = stage(root, "Lava that leaves the crater of a small volcano.", "tall");
  const view = new View(canvas, { fit: [4.4, 2.5], target: [0, 0.75, 0.3], yaw: 0.45, pitch: 0.5 });
  const say = caption(root);
  const numbers = readouts(root, { front: "Way from the crater", warm: "Average temperature", cold: "Coldest drop", thick: "Its thickness", time: "Time per step" });
  const bar = controls(root);
  const cooling = bar.slider("Cooling", { min: 0, max: 1, step: 0.05, value: 0.3, format: (v) => `${Math.round(100 * v)} % per second` }, (v) => world.setCooling(0, v));
  const paused = bar.toggle("Pause", false);
  bar.button("Erupt again", rebuild);
  const watch = new Stopwatch();
  const hills = new Hills(45, 45, 0.12, volcano);
  let world = null;

  function rebuild() {
    world?.free();
    world = new PhysicsWorld();
    hills.addTo(world);
    const fluid = world.addFluidBox([0, 1.95, 0], COUNT, SPACING, 2600);
    world.fillFluid(fluid, "lava");
    world.setCooling(fluid, cooling.value);
  }

  function draw() {
    const [flat, heat, thick] = [world.particles(), world.fluidTemperatures(0), world.fluidThickness(0)];
    view.clear();
    hills.draw(view, (_, height, steep) => mix(mix("#4d4540", "#8a7768", Math.min(1, Math.max(0, height / 1.6))), "#5f5048", Math.min(1, 2 * steep)));
    let [front, warm, cold] = [0, 0, 0];
    heat.forEach((degrees, i) => {
      const at = [flat[3 * i], flat[3 * i + 1], flat[3 * i + 2]];
      front = Math.max(front, Math.hypot(at[0], at[2]));
      warm += degrees / heat.length;
      if (degrees < heat[cold]) cold = i;
      const [x, y, z, k] = view.project(at);
      view.push(z + 0.1, (c) => {
        c.fillStyle = glow(degrees);
        c.beginPath();
        c.arc(x, y, 0.062 * k, 0, 7);
        c.fill();
      });
    });
    view.flush();
    numbers.set({
      front: `${digits(front, 3)} m`, warm: `${Math.round(warm)} °C`, cold: `${Math.round(heat[cold])} °C`,
      thick: `${Number(thick[cold].toPrecision(2)).toLocaleString("en")} Pa·s`, time: `${digits(watch.value, 2)} ms`,
    });
    say(cooling.value === 0
      ? "Without cooling, the lava keeps running until it lies flat at the foot of the volcano."
      : "Each 100 degrees less make this lava ten times thicker. So its skin gets stiff first, it builds its own walls, and in the end it stops.");
  }

  rebuild();
  return {
    frame() {
      if (!paused.checked) watch.run(() => world.step(1 / 60));
      draw();
    },
    redraw: draw,
  };
}
