// The turn of a joint in two parts, first the twist and then the bend, next to two older ways.

import { View, colors, mix } from "../view.js";
import { caption, controls, h, legend, player, readouts, stage } from "../ui.js";
import { percent } from "../mesh.js";
import { ClothSkin } from "../cloth-skin.js";
import { Solids } from "../solids.js";
import { clamp } from "../math.js";

/** Names, and places in `Way::ALL` in Rust. */
const WAYS = [["Linear blending", 0], ["Twist and bend", 3], ["Dual quaternions", 2]];
/** Distance between the arms, points in each ring, and what counts for the volume. */
const [APART, AROUND, REACH] = [0.6, 20, 0.09];
/** Radians in a second. */
const FASTEST = 2.5;
const STEPS = [
  "The arm at rest. The green lines are straight, so that you can see a twist.",
  "First the twist. Each ring turns around the bone by its share of the angle. The arm in the middle does it like dual quaternions, and stays round.",
  "Then the bend. The arm in the middle does this part like linear blending, so its elbow does not swell.",
];
const radians = (degrees) => (degrees * Math.PI) / 180;
const degrees = (v) => `${Math.round(v)}°`;

export function mount(root, { SkinLab, turnParts }) {
  const view = new View(stage(root, "Three arms with the same bones. They twist first, and then bend. Drag to look from another side."), { yaw: 0, pitch: 0.25 });
  legend(root, [["s3", "Lines that are straight at rest"]]);
  const steps = player(root, { label: "Part", interval: 2.4, onChange: () => explain() });
  const say = caption(root);
  const bar = controls(root);
  const twist = bar.slider("Twist", { min: 0, max: 175, step: 5, value: 140, format: degrees }, () => explain());
  const elbow = bar.slider("Bend", { min: 0, max: 130, step: 5, value: 110, format: degrees }, () => explain());
  const numbers = readouts(root, { turn: "The turn as four numbers", twist: "Its twist", bend: "Its bend", linear: "Volume: linear blending", both: "Twist and bend", dual: "Dual quaternions" });

  const lab = new SkinLab();
  const solids = new Solids(view);
  const rest = lab.show(0);
  const stripes = Float32Array.from({ length: rest.length / 3 }, (_, i) => Number(i % (AROUND / 4) === 0));
  const skins = WAYS.map(() => new ClothSkin(lab.triangles(), rest, { half: 0.0004 }));
  const now = [0, 0];
  let fresh = true;

  const goal = () => [steps.step > 0 ? radians(twist.value) : 0, steps.step > 1 ? radians(elbow.value) : 0];
  function explain() {
    say(STEPS[steps.step]);
    fresh = true;
  }

  function update() {
    lab.setPose(now[1], now[0]);
    const left = WAYS.map(([, way], i) => {
      skins[i].move(lab.show(way), stripes);
      return percent(lab.volume(REACH));
    });
    const [w, x, y, z, twisted, bent] = turnParts(now[1], now[0]);
    const angle = (v) => degrees((v * 180) / Math.PI);
    numbers.set({ turn: [w, x, y, z].map((v) => v.toFixed(2)).join(", "), twist: angle(twisted), bend: angle(bent), linear: left[0], both: left[1], dual: left[2] });
  }

  function draw() {
    // Next to each other, or on a phone one below the other.
    const narrow = view.width < 560;
    const fit = narrow ? [0.33, 0.62] : [0.95, 0.26];
    if (view.fit[0] !== fit[0]) {
      view.fit = fit;
      view.resize();
    }
    const places = WAYS.map((_, i) => (narrow ? [0, (1 - i) * 0.4 - 0.03] : [(i - 1) * APART, -0.05]));
    view.clear();
    solids.draw(skins.map((mesh, i) => ({ mesh, place: view.fromView([...places[i], 0]), color: mix(i === 1 ? colors.s1 : colors.shape, colors.stage, 0.2), core: colors.s3 })));
    WAYS.forEach(([name], i) => view.text(view.fromView([places[i][0], places[i][1] - 0.11, 0]), name, { dx: 0, dy: 0, align: "center" }));
    view.flush();
  }

  steps.setMax(2);
  update();
  return {
    redraw: draw,
    frame(dt) {
      steps.tick(dt);
      const to = goal();
      if (fresh || to.some((g, i) => Math.abs(g - now[i]) > 1e-4)) {
        fresh = false;
        to.forEach((g, i) => (now[i] += clamp(g - now[i], -FASTEST * dt, FASTEST * dt)));
        update();
        view.dirty = true;
      }
      if (!view.dirty) return;
      view.dirty = false;
      draw();
    },
  };
}
