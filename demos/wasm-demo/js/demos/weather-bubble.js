// One bubble of air: how high does it rise, and does it become a cloud?

import { View, colors, fade } from "../view.js";
import { caption, controls, legend, readouts, stage } from "../ui.js";
import { iconButton } from "../icons.js";
import { Plot } from "../plot.js";

const [CELSIUS, LID, TOP] = [25, 10500, 12];
/** Kilometers that the bubble rises in one second. */
const PACE = 1.8;

export function mount(root, { airBubble, dewPoint }) {
  const view = new View(stage(root, "Temperature against height, for a bubble of air and for the air around it. The bubble rises while it is the warmer one.", ""), { flat: true });
  legend(root, [["s2", "The bubble"], ["s1", "Air around it"], ["muted", "Cloud"]]);
  const say = caption(root);
  const bar = controls(root);
  const wet = bar.slider("Humidity", { min: 20, max: 100, step: 2, value: 60, format: (v) => `${v} %` }, () => restart());
  const warm = bar.slider("The bubble is warmer by", { min: 0, max: 8, step: 0.5, value: 1.5, format: (v) => `${v} °C` }, () => restart());
  const drop = bar.slider("Air gets colder with each km by", { min: 3, max: 9.5, step: 0.5, value: 7, format: (v) => `${v} °C` }, () => restart());
  iconButton(bar, "again", "Let it rise again", () => (height = 0));
  const numbers = readouts(root, { dew: "Fog would form at", base: "Droplets form at", rule: "125 m for each degree", end: "It stops at" });
  let way, base, end, height;

  function restart() {
    const flat = airBubble(CELSIUS, wet.value / 100, drop.value, LID, warm.value);
    way = Array.from({ length: flat.length / 4 }, (_, i) => flat.subarray(4 * i, 4 * i + 4)).map(([up, bubble, air, cloud]) => ({ up: up / 1000, bubble, air, cloud }));
    base = way.find((p) => p.cloud > 0)?.up ?? Infinity;
    end = way.find((p) => p.up > 0 && p.bubble <= p.air)?.up ?? TOP;
    if (warm.value === 0) end = 0;
    height = 0;
  }

  /** The bubble at some height, between two known points. */
  function at(up) {
    const i = Math.min(way.length - 2, Math.floor(up * 10));
    const t = Math.min(1, up * 10 - i);
    return Object.fromEntries(Object.keys(way[0]).map((key) => [key, way[i][key] + t * (way[i + 1][key] - way[i][key])]));
  }

  function explain() {
    if (end < 0.1) return "This bubble is not warmer than the air around it, so it stays where it is.";
    if (base > end) return "The bubble cools by about 10 °C for each kilometer, and this is more than the air around it. Soon it is not warmer any more, and it stops before it can become a cloud. Make it warmer or wetter.";
    if (end < 4) return "The bubble gets high enough for droplets. This makes a small white cloud with a flat lower end.";
    return "Once droplets form, their heat keeps the bubble warm, and it cools only half as fast. Now nothing stops it before it reaches the end of the weather. This makes a storm.";
  }

  function draw() {
    view.clear();
    const plot = new Plot(view, { x: [-70, 36], y: [0, TOP], box: [48, 14, -14, -36] });
    plot.clip(() => {
      if (base < end) plot.bar(-70, 36, base, end, fade(colors.muted, 0.16));
    });
    plot.axes({ x: "Temperature in °C", formatY: (v) => `${v} km` });
    const risen = way.filter((p) => p.up <= end + 0.05);
    plot.clip(() => {
      plot.line(way.map((p) => [p.air, p.up]), colors.s1, 2.5);
      plot.line(way.map((p) => [p.bubble, p.up]), fade(colors.s2, 0.5), 1.5, [5, 5]);
      plot.line(risen.map((p) => [p.bubble, p.up]), colors.s2, 3);
    });
    const now = at(height);
    const size = 11 + 1.1 * height;
    plot.dot([now.bubble, now.up], size, now.cloud > 0 ? "#f4f6fa" : colors.s2);
    if (base < end && base > 0.4) plot.label(plot.px(-68), plot.py(base) - 8, "Droplets form", { light: true });
    numbers.set({
      dew: `${dewPoint(CELSIUS, wet.value / 100).toFixed(1)} °C`, base: base < TOP ? `${(1000 * base).toFixed(0)} m` : "nowhere",
      rule: `${(125 * (CELSIUS - dewPoint(CELSIUS, wet.value / 100))).toFixed(0)} m`, end: end < 0.1 ? "the ground" : `${end.toFixed(1)} km`,
    });
    say(explain());
  }

  restart();
  return {
    redraw: draw,
    frame(dt) {
      height = Math.min(end, height + dt * PACE);
      draw();
    },
  };
}
