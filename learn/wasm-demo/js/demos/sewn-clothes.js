// Flat pieces of cloth around a dress form. Threads pull their edges together, and then the garment
// hangs and swings.

import { View, colors, draggable, mix } from "../view.js";
import { Stopwatch, caption, choice, controls, digits, readouts, stage } from "../ui.js";
import { Solids } from "../solids.js";
import { GarmentSkin, dressForm, pole } from "../garment-skin.js";

const FRAME = 1 / 60;
const PARTICLES = 900;
const SHEAR = 15;
/** Height of the waist of the form in meters. */
const WAIST = 1.08;
/** The form turns to and fro: how far in radians, how many seconds for one swing, and how often. */
const [FAR, SWING, SWINGS] = [1.1, 1.5, 3];
/** What the picture shows: the form alone, or down to the floor if the garment has fallen. */
const NEAR = { target: [0, 0.98, 0], fit: [0.72, 0.62] };
const FAR_BACK = { target: [0, 0.76, 0], fit: [0.72, 0.84] };
const KINDS = {
  skirt: { name: "Skirt", length: 45, flare: 50, waist: 76 },
  dress: { name: "Dress", length: 45, flare: 60, waist: 82 },
};

export function mount(root, { GarmentLab }) {
  const kind = choice(root, "Pattern", Object.entries(KINDS).map(([k, s]) => [k, s.name]), "skirt", () => {
    const { length: l, flare: f, waist: w } = KINDS[kind.value];
    [length.value, flare.value, waist.value] = [l, f, w];
    cut();
  });
  const canvas = stage(root, "Pieces of cloth around a dress form in 3D. Pull the cloth with the pointer, or drag beside it to turn the view.", "tall");
  const say = caption(root);
  const buttons = controls(root);
  const sew = buttons.button("Sew", () => {
    lab.sew();
    sewing = true;
    tell();
  });
  const twist = buttons.button("Turn the form", () => (dance = SWING * SWINGS));
  buttons.button("Cut again", () => cut());
  const lines = buttons.toggle("Show the threads", true, (on) => skin.show(on));
  const bar = controls(root);
  const length = bar.slider("Length", { min: 25, max: 70, step: 5, value: 45, format: (v) => `${v} cm` }, () => cut());
  const flare = bar.slider("Flare", { min: 30, max: 100, step: 10, value: 50, format: (v) => `${v} %` }, () => cut());
  const waist = bar.slider("Waist", { min: 70, max: 104, step: 2, value: 76, format: (v) => `${v} cm` }, () => cut());
  const grain = bar.slider("Angle of the threads", { min: 0, max: 90, step: 15, value: 0, format: (v) => `${v}°` }, () => cut());
  const numbers = readouts(root, { state: "State", warp: "Threads along the warp", shear: "Turn between the threads", hem: "Hem below the waist", wide: "Width of the hem", time: "Computing time for a picture" });
  const view = new View(canvas, { ...NEAR, yaw: 0.45, pitch: 0.12 });
  const solids = new Solids(view);
  const form = dressForm(GarmentLab.formEnds(), (y) => GarmentLab.formOutline(y));
  const stand = pole([0, 0.8], 0.012);
  const watch = new Stopwatch();
  let lab = null;
  let skin = null;
  let positions = null;
  let seams = [];
  let hem = [];
  let sewing = false;
  let dance = 0;
  let angle = 0;
  let held = null;
  let shown = 0;
  let spare = 0;
  let fallen = false;

  /** Cuts new pieces. A garment that was sewn before is sewn again at once. */
  function cut() {
    const again = sewing;
    lab?.free();
    if (skin) solids.free(skin);
    const turn = (grain.value * Math.PI) / 180;
    lab = new GarmentLab(kind.value, new Float64Array([waist.value / 100, length.value / 100, flare.value / 100, turn, SHEAR]), PARTICLES);
    positions = lab.positions();
    skin = new GarmentSkin(lab.triangles(), lab.flat(), turn, positions);
    skin.show(lines.checked);
    [seams, hem] = [lab.seams(), lab.hem()];
    [sewing, dance, angle, held, watch.value] = [false, 0, 0, null, 0];
    look(false);
    if (again) {
      lab.sew();
      sewing = true;
    }
    tell();
    view.dirty = true;
  }

  function look(down) {
    if (down === fallen) return;
    fallen = down;
    Object.assign(view, down ? FAR_BACK : NEAR);
    view.resize();
  }

  function tell() {
    sew.disabled = sewing;
    twist.disabled = !lab.sewn;
    if (!sewing) say("Two flat pieces of cloth, one in front of the form and one behind it. The lines on them are threads, and the loose lines are the seams. Press “Sew”.");
    else if (!lab.sewn) say("The threads of the seams get shorter and pull the edges together. Nothing falls yet, as if somebody held the pieces.");
    else if (fallen) say("Nothing holds the garment on the hips any more, so it lies on the floor. Make the waist narrower.");
    else if (grain.value > 15 && grain.value < 75) say("The threads run at an angle now. The weight pulls the small squares of the cloth into diamonds, which takes little force. So the hem of a narrow skirt hangs lower. In a wide skirt, many threads run at an angle anyway.");
    else say("The garment hangs on the form. Turn the form, or pull the cloth with the pointer. Then change the pattern. It is cut and sewn again at once.");
  }

  draggable(view, () =>
    !lab.sewn ? [] : Array.from({ length: positions.length / 3 }, (_, i) => ({
      at: [positions[3 * i], positions[3 * i + 1], positions[3 * i + 2]],
      reach: 14,
      move: (place) => {
        held = i;
        lab.grab(i, ...place);
      },
    })));
  const letGo = () => {
    if (held != null) lab.release();
    held = null;
  };
  canvas.addEventListener("pointerup", letGo);
  canvas.addEventListener("pointercancel", letGo);

  function draw() {
    view.clear();
    view.floor(0.75, 0.25);
    const turn = [Math.cos(angle / 2), 0, Math.sin(angle / 2), 0];
    solids.draw([
      { mesh: stand, color: mix(colors.shape, colors.ink, 0.35) },
      { mesh: form, turn, color: colors.shape },
      { mesh: skin, color: colors.s1, core: mix(colors.s1, colors.stage, 0.45) },
    ], { shadows: true });
    if (sewing ? !lab.sewn : true) {
      const at = (i) => [positions[3 * i], positions[3 * i + 1], positions[3 * i + 2]];
      for (let k = 0; k < seams.length; k += 2) view.line(at(seams[k]), at(seams[k + 1]), colors.s2, 1.2, { lift: 5 });
    }
    if (held != null) view.dot([positions[3 * held], positions[3 * held + 1], positions[3 * held + 2]], 6, colors.s2, { lift: 50 });
    view.flush();
  }

  cut();
  return {
    redraw: () => (view.dirty = true),
    frame(dt) {
      // One step for each picture on a usual screen, and none in between on a faster one.
      spare = Math.min(spare + dt, 1.5 * FRAME);
      const next = sewing && spare > 0.98 * FRAME;
      if (next) {
        spare = Math.max(0, spare - FRAME);
        if (dance > 0) {
          dance = Math.max(0, dance - FRAME);
          const t = SWING * SWINGS - dance;
          // Starts and ends smoothly.
          angle = FAR * Math.sin((2 * Math.PI * t) / SWING) * Math.min(1, 3 * t, 3 * dance);
          lab.turnForm(angle);
        }
        const before = lab.sewn;
        watch.run(() => lab.step());
        positions = lab.positions();
        skin.move(positions);
        if (lab.sewn !== before) tell();
        if (++shown % 12 === 0 || shown === 1) {
          const [warp, , shear] = lab.strain();
          // Has it slid down from the hips?
          let top = 0;
          for (let i = 1; i < positions.length; i += 3) top = Math.max(top, positions[i]);
          if (top < 0.8 && !fallen) {
            look(true);
            tell();
          }
          // Averages along the hem: its height, and the distance from the middle of the form.
          let [high, far] = [0, 0];
          for (const i of hem) {
            high += positions[3 * i + 1] / hem.length;
            far += Math.hypot(positions[3 * i], positions[3 * i + 2]) / hem.length;
          }
          numbers.set({
            state: lab.sewn ? "Sewn" : `${Math.round(100 * lab.openSeam)} cm open`,
            warp: `${(100 * warp).toFixed(2).replace("-", "−")} % longer`,
            shear: `${digits((180 * shear) / Math.PI, 2)}°`,
            hem: `${digits(100 * (WAIST - high), 3)} cm`,
            wide: `${digits(200 * far, 3)} cm`,
            time: `${digits(watch.value, 2)} ms`,
          });
        }
      } else if (!sewing && view.dirty) {
        numbers.set({ state: "Two flat pieces", warp: "–", shear: "–", hem: "–", wide: "–", time: "–" });
      }
      if (next || view.dirty) draw();
      view.dirty = false;
    },
  };
}
