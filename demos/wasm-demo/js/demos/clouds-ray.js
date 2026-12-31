// One ray through a slice of the clouds: what each step takes away, and what it gives.

import { lineChart } from "../chart.js";
import { noiseOf } from "../cloud-picture.js";
import { Pixels } from "../pixels.js";
import { caption, controls, legend, readouts, stage } from "../ui.js";
import { View, colors, draggable, fade, mix, rgb } from "../view.js";

const WIDE = 3.2;
const SIZE = [384, 120];
const SUN_STEPS = 6;
const AMBER = "#f59f00";
const share = (v) => `${Math.round(100 * v)}%`;

export function mount(root, { CloudNoise }) {
  const canvas = stage(root, "A slice through the clouds with one ray of the eye. Drag its two ends.", "");
  const view = new View(canvas, { flat: true, target: [WIDE / 2, 0.5, 0], fit: [WIDE / 2 + 0.06, 0.62] });
  legend(root, [["s1", "Light that still gets to the eye"], ["s2", "Sunlight that gets to this place"], ["s3", "Light that the step gives"]]);
  const say = caption(root);
  const bar = controls(root);
  const steps = bar.slider("Steps", { min: 2, max: 64, value: 20 }, () => (dirty = true));
  const thick = bar.slider("Water in the cloud", { min: 1, max: 40, value: 8 }, () => (dirty = true));
  const sun = bar.slider("Height of the sun", { min: 10, max: 170, value: 55, format: (v) => `${v}°` }, () => (dirty = true));
  const cover = bar.slider("Clouds in the sky", { min: 0, max: 1, step: 0.01, value: 0.62, format: share }, () => repaint());
  const numbers = readouts(root, { left: "Light from behind that gets through", gives: "Light from the cloud", most: "Largest gift of one step" });
  const chart = lineChart(root, { title: "Along the ray", x: "way", y: "part of the light", height: 220 });
  const { noise } = noiseOf(CloudNoise);
  const picture = new Pixels(...SIZE);
  const DETAIL = 0.35;
  const ends = [[0.12, 0.3], [3.05, 0.62]];
  let density = [];
  let dirty = true;

  function repaint() {
    density = noise.slice(...SIZE, WIDE, cover.value, DETAIL);
    color();
    dirty = true;
  }

  function color() {
    const [sky, cloud] = [mix(colors.stage, "#5b9bd5", 0.4), mix("#ffffff", "#8a93a0", 0.25)].map(rgb);
    picture.paint((i) => {
      const t = 1 - (1 - density[i]) ** 2.2;
      return sky.map((v, k) => v + (cloud[k] - v) * t);
    });
  }

  function draw() {
    const [[x, y], [u, v]] = ends;
    const length = Math.hypot(u - x, v - y) || 1e-3;
    const way = [(u - x) / length, (v - y) / length];
    const angle = (sun.value * Math.PI) / 180;
    const flat = noise.walk([x, y, ...way, length], steps.value, angle, SUN_STEPS, thick.value, cover.value, DETAIL);
    const walk = Array.from({ length: flat.length / 6 }, (_, i) => flat.slice(6 * i, 6 * i + 6));
    const toSun = [Math.cos(angle), Math.sin(angle)];

    view.clear();
    const c = view.context;
    const [[left, top], [right, bottom]] = [view.project([0, 1, 0]), view.project([WIDE, 0, 0])];
    c.imageSmoothingEnabled = true;
    c.drawImage(picture.canvas, left, top, right - left, bottom - top);
    const most = Math.max(...walk.map((step) => step[5]), 1e-9);
    const best = walk.findIndex((step) => step[5] === most);
    walk.forEach(([px, py, , light, , gives], i) => {
      const far = 0.14 * SUN_STEPS;
      view.line([px, py, 0], [px + far * toSun[0], py + far * toSun[1], 0], fade(AMBER, 0.12 + 0.75 * light * (gives / most)), i === best ? 2.5 : 1, { lift: 1 });
    });
    view.line([x, y, 0], [u, v, 0], colors.ink, 2, { lift: 2 });
    for (const [px, py, , , , gives] of walk) view.dot([px, py, 0], 2.5 + 8 * Math.sqrt(gives / most), colors.s3, { lift: 3 });
    for (const [end, name] of [[ends[0], "Eye"], [ends[1], "Sky behind"]]) {
      view.dot([...end, 0], 8, colors.ink, { lift: 4 });
      view.dot([...end, 0], 5, colors.stage, { lift: 5 });
      view.text([...end, 0], name, { dy: -14, align: name === "Eye" ? "left" : "right" });
    }
    view.flush();

    const at = (k) => walk.map((step, i) => [((i + 0.5) / walk.length) * length, step[k]]);
    chart.update({ series: [
      { name: "Left", color: "s1", points: at(4) },
      { name: "Sun", color: "s2", points: at(3) },
      { name: "Gives", color: "s3", points: at(5) },
    ] });
    const last = walk.at(-1);
    const size = length / walk.length;
    const through = last[4] * Math.exp(-last[2] * thick.value * size);
    const gives = walk.reduce((sum, step) => sum + step[5], 0);
    numbers.set({ left: share(through), gives: share(gives), most: share(most) });
    say(through > 0.9
      ? "The ray hardly meets a cloud. You see the sky."
      : through < 0.05
        ? "The cloud is so thick that nothing from behind gets through. The first steps in the cloud give almost all of the light, so the walk could stop early."
        : "The cloud lets some light through. The dots are large where a step gives much light: there has to be water, sun, and a free way to the eye.");
  }

  const inside = ([x, y]) => [Math.max(0, Math.min(WIDE, x)), Math.max(0.01, Math.min(0.99, y))];
  draggable(view, () => ends.map((end, i) => ({
    at: [...end, 0],
    reach: 26,
    move: (to) => {
      ends[i] = inside(to);
      dirty = true;
    },
  })));
  repaint();
  return {
    redraw() {
      color();
      dirty = true;
    },
    frame() {
      if (!dirty && !view.dirty) return;
      dirty = view.dirty = false;
      draw();
    },
  };
}
