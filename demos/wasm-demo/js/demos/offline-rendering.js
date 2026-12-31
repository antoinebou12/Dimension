// Four ways to compute light, the same scene and the same time, and the error of each one.

import { lineChart } from "../chart.js";
import { iconButton } from "../icons.js";
import { gallery, percent } from "../painters.js";
import { caption, choice, controls, h } from "../ui.js";

/** The same as in `examples/light_references.rs`, which computes the pictures to compare with. */
const SIZE = [240, 160];
const PHOTONS = 40_000;
const WAYS = [
  ["surface", "Path tracing", "paths that have to hit a lamp by chance", "s2", "Paths"],
  ["lamp", "Next event estimation", "paths that ask a lamp at each stop", "s1", "Lamps"],
  ["power", "Multiple importance sampling", "both, with weights", "ink", "Weights"],
  ["progressive", "Progressive photon mapping", "photons from the lamps", "s3", "Photons"],
];
/** The options of each scene, and the first radius for its photons. */
const SCENES = {
  room: [[], 0.12, "A room with one large lamp. Asking the lamp helps a lot, and the weights hardly change anything. Photon mapping is ahead here: the soft light from the walls is smooth at once, and only the corners are blurred."],
  plates: [[1, 1], 0.5, "Shiny metal and lamps of all sizes. Plain paths miss the small lamps, and asking the lamps fails in the smooth plates. With weights, all of it works. Photon mapping is close behind, because it uses the same weights for light that comes straight from a lamp."],
  caustics: [[0.87], 0.07, "Light through glass and from a ring. A ray to the lamp cannot find this light, and paths meet the tiny lamp only by luck. Each lucky path leaves a dot that is far too bright, so the error of two methods even grows. Photons find the light at once."],
  hidden: [[], 0.12, "The lamp shines only at the ceiling. From most places, nobody can see it, so a path has to get to the ceiling before asking helps. Photons come from the lamp, so they know the way."],
};
const NAMES = [["room", "A room"], ["plates", "Lamps and metal"], ["caustics", "Glass and gold"], ["hidden", "Hidden lamp"]];

export function mount(root) {
  const scene = choice(root, "Scene", NAMES, "room", () => start());
  const say = caption(root);
  const cells = gallery(root, WAYS.map(([, name, about, color]) => [name, about, color]), SIZE);
  const bar = controls(root);
  const time = bar.slider("Time for each picture", { min: -1, max: 6, value: 3, format: (v) => `${2 ** v} s` }, () => start());
  const target = bar.toggle("Show the finished picture", false, () => cells.forEach(({ view }) => (view.dirty = true)));
  iconButton(bar, "again", "Start again", () => start());
  const chart = lineChart(root, { title: "Error against the finished picture", x: "seconds", y: "error", log: true, format: percent, height: 260 });
  const perfect = Object.fromEntries(NAMES.map(([name]) => [name, load(new URL(`../../offline-rendering/${name}.png`, import.meta.url))]));
  let history = [];
  let truth = null;

  for (const cell of cells) {
    cell.over = ({ x, y, scale }) => {
      if (!target.checked || !truth) return;
      cell.view.context.drawImage(truth.image, x, y, SIZE[0] * scale, SIZE[1] * scale);
    };
  }

  async function start() {
    const name = scene.value;
    const [options, radius, text] = SCENES[name];
    say(text);
    history = WAYS.map(() => []);
    chart.update({ series: [] });
    cells.forEach(({ painter }, i) => {
      const numbers = WAYS[i][0] === "progressive" ? [PHOTONS, radius] : [];
      painter.start([name, options, WAYS[i][0], numbers, ...SIZE], { seconds: 2 ** time.value });
    });
    truth = null;
    const loaded = await perfect[name];
    if (name === scene.value) truth = loaded;
  }

  /** The typical difference of a color channel, as a part of white. */
  function error({ data }) {
    let sum = 0;
    for (let i = 0; i < data.length; i += 4) {
      for (let k = i; k < i + 3; k++) sum += (data[k] - truth.data[k]) ** 2;
    }
    return Math.sqrt(sum / (0.75 * data.length)) / 255;
  }

  start();
  return {
    redraw() {
      for (const { view } of cells) view.dirty = true;
      tell();
    },
    frame() {
      let fresh = false;
      cells.forEach((cell, i) => {
        if (!cell.tick()) return;
        const { rounds, spent, done, pixels } = cell.painter;
        const what = WAYS[i][0] === "progressive" ? `${rounds} maps` : `${rounds} paths per pixel`;
        const seconds = spent / 1000;
        if (truth && rounds > 0) {
          const now = error(pixels.image);
          const last = history[i].at(-1)?.[0] ?? 0;
          if (seconds > 1.12 * last || (done && seconds > last)) history[i].push([seconds, now]);
          cell.say(`${what}, ${seconds.toFixed(1)} s, error ${percent(now)}`);
          fresh = true;
        } else cell.say(`${what}, ${seconds.toFixed(1)} s`);
      });
      if (fresh) tell();
    },
  };

  function tell() {
    const series = WAYS.map(([, , , color, name], i) => ({ name, color, points: history[i] ?? [] })).filter(({ points }) => points.length);
    if (series.length) chart.update({ series });
  }
}

/** A picture and its colors. */
async function load(url) {
  const image = new Image();
  image.src = url;
  await image.decode();
  const canvas = h("canvas", { width: image.width, height: image.height });
  const context = canvas.getContext("2d", { willReadFrequently: true });
  context.drawImage(image, 0, 0);
  return { image, data: context.getImageData(0, 0, image.width, image.height).data };
}
