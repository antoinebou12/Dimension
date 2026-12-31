// A slice of the sky, 20 km wide. The sun warms the ground, and clouds form, grow and rain.

import { Stopwatch, caption, choice, controls, h, readouts, stage } from "../ui.js";
import { Pixels } from "../pixels.js";
import { iconButton } from "../icons.js";

const [WIDTH, HEIGHT] = [480, 240];
/** So many seconds pass in one step, and the steps in one second. */
const [STEP, PACE] = [10, 50];
const DAYS = {
  fair: { name: "Fine day", land: "flat", cell: 90, celsius: 22, humidity: 60, drop: 8.8, lid: 2400, wind: 0, sun: 450 },
  storm: { name: "Storm", land: "flat", cell: 90, celsius: 29, humidity: 75, drop: 7.6, lid: 9500, wind: 0, sun: 500 },
  mountain: { name: "Mountain", land: "mountain", cell: 90, celsius: 18, humidity: 75, drop: 6.5, lid: 9500, wind: 14, sun: 0 },
  fog: { name: "Fog", land: "valley", cell: 20, celsius: 9, humidity: 96, drop: 4, lid: 9500, wind: 0, sun: -100 },
};

export function mount(root, { WeatherLab }) {
  const bar = h("div", { class: "ground" });
  root.append(bar);
  const canvas = stage(bar, "The sky above some land, from the side. White clouds form, with dark undersides, and some of them rain.", "paint");
  canvas.style.aspectRatio = `${WIDTH} / ${HEIGHT}`;
  canvas.style.height = "auto";
  const day = choice(bar, "Weather", Object.entries(DAYS).map(([id, { name }]) => [id, name]), "fair", () => {
    const { humidity, sun, wind } = DAYS[day.value];
    [wet.value, shine.value, blow.value] = [humidity, sun, wind];
    restart();
  });
  const say = caption(root);
  const sliders = controls(root);
  const shine = sliders.slider("Sun", { min: -100, max: 800, step: 50, value: DAYS.fair.sun, format: (v) => (v < 0 ? "night" : `${v} W/m²`) }, () => lab.setSun(shine.value));
  const wet = sliders.slider("Humidity at the ground", { min: 20, max: 100, step: 1, value: DAYS.fair.humidity, format: (v) => `${v} %` }, () => restart());
  const blow = sliders.slider("Wind", { min: 0, max: 20, step: 1, value: 0, format: (v) => `${v} m/s` }, () => restart());
  iconButton(sliders, "again", "Start again", () => restart());
  const numbers = readouts(root, { hours: "Time", low: "Clouds from", high: "Clouds up to", up: "Fastest wind upwards", rain: "Rain", behind: "Ground, left and right", time: "Computing time for a step" });
  const context = canvas.getContext("2d");
  const pixels = new Pixels(WIDTH, HEIGHT);
  const watch = new Stopwatch();
  let lab, clock, wait, touch;

  function restart() {
    lab?.free();
    const { land, cell, celsius, drop, lid } = DAYS[day.value];
    lab = new WeatherLab(land, cell, celsius, wet.value / 100, drop, lid, blow.value);
    lab.setSun(shine.value);
    [clock, wait] = [0, 0];
  }

  const place = (e) => {
    const box = canvas.getBoundingClientRect();
    return [(e.clientX - box.left) / box.width, (e.clientY - box.top) / box.height];
  };
  canvas.addEventListener("pointerdown", (e) => {
    canvas.setPointerCapture(e.pointerId);
    touch = place(e);
  });
  canvas.addEventListener("pointermove", (e) => touch && (touch = place(e)));
  for (const name of ["pointerup", "pointercancel"]) canvas.addEventListener(name, () => (touch = null));

  function explain([low, high, , rain, left, right]) {
    const cloudy = high > 0;
    switch (day.value) {
      case "fair":
        if (!cloudy) return "The sun warms the ground, and warm air rises from it. Where it gets cold enough, clouds will form. Hold the pointer near the ground to help.";
        return high > 4500 ? "So much heat breaks through the lid, and a small cloud becomes a tall one." : "All clouds start at the same height, because there the rising air reaches the point where its vapor becomes water. A warm layer at 2.4 km stops them, like a lid.";
      case "storm":
        if (!cloudy) return "The ground heats the moist air. Watch for the first clouds above the warmest patches.";
        if (high < 7000) return "Each droplet that forms sets heat free. So the cloud stays warmer than the air around it, and it rises faster and faster.";
        return rain < 0.3 ? "A warm layer at 9.5 km slows the rising air. The cloud spreads sideways into an anvil." : "It rains. The rain and the cold air that falls with it end the cloud from below, and next to it, a new one can rise.";
      case "mountain":
        return right - left > 0.7 ? "The wind rises over the mountain and leaves a part of its water there. Behind it, the air comes down drier and warmer than before. People in the Alps call this wind foehn." : "Wind from the left has to rise over the mountain, and gets cold. The cloud seems to stand still, but the air runs through it.";
      default:
        if (shine.value > 0) return cloudy && low < 300 ? "The sun warms the ground, and the fog dries from below." : "The fog is gone. It has lifted, and what is left of it are small clouds.";
        return cloudy ? "Cold air is heavy and flows down into the valley. There it gets so cold that fog forms. Now let the sun rise with the slider." : "It is a clear night. The ground loses its heat, and cools the air above it.";
    }
  }

  function draw() {
    const [width, height] = [canvas.clientWidth, canvas.clientHeight];
    const ratio = Math.min(devicePixelRatio || 1, 2);
    if (canvas.width !== Math.round(width * ratio)) {
      canvas.width = Math.round(width * ratio);
      canvas.height = Math.round(height * ratio);
    }
    pixels.rgba(lab.picture(WIDTH, HEIGHT, clock / 600)).draw(context, 0, 0, canvas.width, canvas.height, { smooth: true });
    const values = lab.numbers();
    const [low, high, up, rain, left, right] = values;
    const height_ = (v) => (v > 0 ? `${(v / 1000).toFixed(1)} km` : "none");
    numbers.set({
      hours: `${Math.floor(clock / 3600)} h ${String(Math.floor(clock / 60) % 60).padStart(2, "0")}`, low: height_(low), high: height_(high),
      up: `${up.toFixed(0)} m/s`, rain: `${rain.toFixed(1)} mm`, behind: `${left.toFixed(1)} and ${right.toFixed(1)} °C`, time: `${watch.value.toFixed(1)} ms`,
    });
    say(explain(values));
  }

  restart();
  return {
    redraw: draw,
    frame(dt) {
      wait += Math.min(dt, 0.05) * PACE;
      for (; wait >= 1; wait--) {
        if (touch) lab.heat(...touch, 0.25);
        watch.run(() => lab.step(STEP));
        clock += STEP;
      }
      draw();
    },
  };
}
