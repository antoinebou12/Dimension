// What both demos of the suction cup share: the cup, its controls and what it says.

import { caption, controls, digits, readouts } from "./ui.js";
import { iconButton } from "./icons.js";
import { groups } from "./fields.js";

/** The surfaces by the gap in micrometers that their roughness leaves below the rim. */
const PLATES = [["0.3", "Glass, gap of 0.3 µm"], ["1", "Smooth paint, 1 µm"], ["4", "Sanded wood, 4 µm"], ["12", "Rough plaster, 12 µm"]];
const LEFT = 0.1;
const SLIDE = 0.03;

/** A time in the unit that fits. */
export function duration(seconds) {
  if (!Number.isFinite(seconds)) return "without end";
  const units = [[86400, "days"], [3600, "h"], [60, "min"], [1, "s"], [1e-3, "ms"], [0, "µs"]];
  const [size, unit] = units.find(([limit]) => seconds >= limit * (limit > 1 ? 1.5 : 1));
  return `${digits(seconds / (size || 1e-6), 2)} ${unit}`;
}

const flow = (leak) => (leak > 1e-5 ? `${digits(1000 * leak, 2)} l/s` : `${digits(leak * 6e7, 2)} cm³/min`);

export class HeldCup {
  constructor(root, { SuctionLab }, { force, angle, plate, radius = 4 }) {
    this.Lab = SuctionLab;
    this.say = caption(root);
    const bar = controls(root);
    this.force = bar.slider("Pull", { min: 0, max: 700, step: 5, value: force, format: (v) => `${v} N` }, () => this.change());
    this.angle = bar.slider("Angle of the pull", { min: 0, max: 90, step: 1, value: angle, format: (v) => `${v}°` }, () => this.change());
    this.handle = bar.slider("Height of the handle", { min: 0.5, max: 6, step: 0.1, value: 2.4, format: (v) => `${v} cm` }, () => this.change());
    this.radius = bar.slider("Radius of the cup", { min: 2, max: 6, step: 0.5, value: radius, format: (v) => `${v} cm` }, () => this.build());
    this.plate = bar.select("Surface", PLATES, plate, () => this.change());
    iconButton(bar, "hit", "Press it on again", () => this.press());
    this.numbers = readouts(root, { inside: "Pressure below the cup", suction: "The air presses with", limit: "Holds a pull of up to", leak: "Leak", time: "Time since the press", rest: "Opens in" });
    this.build();
  }

  build() {
    this.lab?.free();
    this.lab = new this.Lab(this.radius.value / 100, LEFT);
    this.press();
  }

  press() {
    this.lab.press(LEFT);
    Object.assign(this, { slid: 0, gone: 0, waited: 0 });
    this.change();
  }

  change() {
    this.lab.setCup(this.handle.value / 100, Number(this.plate.value) * 1e-6);
    this.lab.setPull(this.force.value, this.angle.value);
    this.changed = true;
    this.age = 1;
    this.read();
    this.tell();
  }

  read() {
    const { lab } = this;
    const [dome, free, inside, suction, leak, time, share] = lab.state();
    Object.assign(this, { dome, free, inside, suction, leak, time, share, hold: lab.hold, best: lab.best, limit: lab.limit });
  }

  /** Lets some time of the picture pass. Returns whether anything new has to be drawn. */
  frame(dt) {
    if (this.hold === "off") {
      this.gone += dt;
      return this.gone < 3;
    }
    this.rate = this.lab.step(dt);
    this.age += dt;
    this.read();
    if (this.hold === "slides") this.slid += SLIDE * dt;
    this.tell();
    return true;
  }

  /** The strongest pull under this angle, with the air that is below the cup now. */
  limits(count) {
    return groups(this.lab.limits(count), 2);
  }

  tell() {
    // This walks through the whole leak, so a few times per second are enough.
    if (this.age > 0.2) [this.left, this.age] = [this.lab.holdsFor(), 0];
    const { hold, inside, suction, leak, time, best } = this;
    const off = hold === "off";
    this.numbers.set({
      inside: `${digits(inside / 1000, 2)} kPa of 101 kPa`,
      suction: `${digits(suction, 2)} N of ${digits(best, 2)} N`,
      limit: off ? "–" : `${digits(this.limit, 2)} N`,
      leak: off ? "–" : flow(leak),
      time: duration(time),
      rest: off || hold === "opens" ? "–" : duration(this.left),
    });
    const pace = `One second of the picture is ${duration(this.rate ?? 1)}.`;
    const texts = {
      holds: `The whole rim is tight. ${pace}`,
      slides: `The rim is tight, but the pull along the plate is stronger than friction, so the cup slides. ${pace}`,
      opens: `The side away from the pull has lifted. Air comes in there, the cup gets weaker, and the opening grows. ${pace}`,
      off: "Off. The air below the cup has the same pressure as outside, and nothing presses the cup on any more.",
    };
    this.say(texts[hold]);
  }
}
