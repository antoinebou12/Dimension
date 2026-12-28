// A proton in a magnetic field, moved by the method of Boris and by Euler. Drag to turn the view.

import { View, colors, fade } from "../view.js";
import { caption, choice, controls, digits, legend, readouts, stage } from "../ui.js";
import { groups } from "../fields.js";

const NOTES = {
  even: "The magnetic field points along the long axis and is the same everywhere. It turns the proton, but it never pushes it forward, so the path is a spiral.",
  across: "An electric field points up. You might think that the proton goes up, but it drifts to the side: it is faster at the top of each turn and slower at the bottom. So its energy changes in each turn, and with Boris it always comes back.",
  bottle: "Two strong coils. Where the lines get closer, the field also pushes the proton back to the middle. It is caught between the coils, as in a bottle.",
  leak: "The proton flies almost along the field. The coils cannot turn it back, and it leaves the bottle.",
};
/** Turns per second on the screen, and how many turns the trail keeps. */
const PACE = 1.4;
const TRAIL = 14;

export function mount(root, { ProtonFlight }) {
  const kind = choice(root, "Field", [["even", "Even field"], ["across", "With an electric field"], ["bottle", "Magnetic bottle"]], "bottle", () => start());
  const canvas = stage(root, "The path of a proton in a magnetic field, in 3D", "tall");
  legend(root, [["s1", "Boris"], ["s2", "Euler"], ["muted", "Direction of the magnetic field"]]);
  const numbers = readouts(root, { boris: "Energy with Boris", euler: "Energy with Euler", radius: "Radius of the turns", period: "Time of one turn", limit: "Leaves the bottle below" });
  const say = caption(root);
  const bar = controls(root);
  const angle = bar.slider("Angle to the field", { min: 10, max: 90, value: 65, format: (a) => `${a}°` }, () => start());
  const steps = bar.slider("Steps per turn", { min: 6, max: 120, value: 30 }, () => start());
  const euler = bar.toggle("Show Euler", true, () => (dirty = true));
  bar.button("Start again", () => start());

  const view = new View(canvas, { fit: [37, 21], yaw: 0.5, pitch: 0.25 });
  let flight = null;
  let coils = [];
  let trails = [[], []];
  let count = 0;
  let wait = 0;
  let dirty = true;

  function start() {
    flight?.free();
    flight = new ProtonFlight(kind.value, angle.value, steps.value);
    const corners = groups(flight.coils(), 3);
    coils = corners.length ? [corners.slice(0, corners.length / 2), corners.slice(corners.length / 2)] : [];
    trails = [[], []];
    count = 0;
    wait = 0;
    const limit = flight.lossAngle;
    numbers.set({ radius: `${digits(flight.radius)} cm`, period: `${digits(flight.period)} µs`, limit: limit ? `${limit.toFixed(0)}°` : "–" });
    say(kind.value === "bottle" && angle.value < limit ? NOTES.leak : NOTES[kind.value]);
    keep();
  }

  function keep() {
    groups(flight.places(), 3).forEach((place, i) => {
      trails[i].push(place);
      if (trails[i].length > TRAIL * steps.value) trails[i].shift();
    });
    const [boris, wrong] = flight.energies();
    const percent = (part) => (part > 100 ? `${digits(part)} times` : `${(100 * part).toFixed(3)}%`);
    numbers.set({ boris: percent(boris), euler: percent(wrong) });
    dirty = true;
  }

  function draw() {
    view.clear();
    for (const [y, z] of [[-9, -9], [-9, 9], [9, -9], [9, 9]]) {
      if (kind.value === "bottle") break;
      view.arrow([-38, y, z], [76, 0, 0], fade(colors.muted, 0.6), 1.5, -50);
    }
    if (kind.value === "across") for (const x of [-20, 0, 20]) {
      view.arrow([x, -9, 0], [0, 18, 0], fade(colors.s3, 0.55), 2, -50);
      view.text([x, 9, 0], "E", { color: colors.s3 });
    }
    if (kind.value === "bottle") view.line([-40, 0, 0], [40, 0, 0], fade(colors.muted, 0.6), 1.5, { dash: [5, 5] });
    for (const coil of coils) view.path(coil, colors.ink, 5);
    [["s1", trails[0]], ["s2", euler.checked ? trails[1] : []]].forEach(([color, trail]) => {
      const n = trail.length;
      for (let i = 1; i < n; i++) view.line(trail[i - 1], trail[i], fade(colors[color], 0.12 + (0.88 * i) / n), 2);
      if (n) view.ball(trail[n - 1], 1, colors[color]);
    });
    view.flush();
  }

  /** Whether a proton has left the picture for good. */
  const gone = (trail) => Math.hypot(...trail.at(-1)) > 90;

  start();
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      wait += dt * PACE * steps.value;
      while (wait >= 1) {
        wait -= 1;
        flight.advance();
        count += 1;
        keep();
      }
      // An even field ends at the edge of the picture, so the flight starts again there.
      if (gone(trails[0]) || count > 60 * steps.value) start();
      if (dirty || view.dirty) draw();
      dirty = view.dirty = false;
    },
  };
}
