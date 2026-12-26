// Four blobs behind each other, blended in the right order and in the order of the list.

import { Pixels } from "../pixels.js";
import { View, colors, rgb } from "../view.js";
import { controls, h, stage } from "../ui.js";
import { fixed, onDrag } from "../language.js";

const NAMES = ["Blue", "Green", "Yellow", "Red"];
const COLUMNS = ["Blob", "Distance", "Light that arrives", "Stops here", "Adds"];

export function mount(root, { SplatRow }) {
  const refresh = () => (dirty = true);
  const row = h("div", { class: "pair" });
  root.append(row);
  // Both pictures show the same blobs from the same side.
  const [nearest, unsorted] = [[true, "From near to far"], [false, "In the order of the list"]].map(([sorted, title]) => {
    const half = h("div");
    row.append(half);
    half.append(h("h3", {}, title));
    const view = new View(stage(half, `Four soft balls, blended ${title.toLowerCase()}`, "small paint"), { orbit: false });
    const body = h("tbody");
    half.append(h("div", { class: "scroll" }, h("table", { class: "shares", "data-value": sorted ? "sorted" : "unsorted" },
      h("thead", {}, h("tr", {}, ...COLUMNS.map((name) => h("th", { scope: "col" }, name)))), body)));
    return { sorted, view, body };
  });
  const bar = controls(root);
  const yaw = bar.slider("Walk around", { min: -180, max: 180, step: 5, value: 0, format: (v) => `${v}°` }, refresh);
  const opacity = bar.slider("Opacity of the blobs", { min: 0.05, max: 0.95, step: 0.05, value: 0.8, format: (v) => `${Math.round(100 * v)}%` }, refresh);
  // The pixel that the tables explain, in parts of the width and the height.
  let spot = [0.5, 0.5];
  let dirty = true;
  for (const { view } of [nearest, unsorted]) {
    onDrag(view.canvas, (x, y) => {
      spot = [x / view.width, y / view.height].map((v) => Math.max(0, Math.min(0.999, v)));
      refresh();
    });
  }

  function drawHalf({ sorted, view, body }) {
    const [width, height] = [view.width, view.height].map(Math.round);
    const blobs = new SplatRow(width, height, (yaw.value * Math.PI) / 180, 0.12, opacity.value);
    view.clear();
    const background = rgb(colors.stage).map((v) => v / 255);
    const pixels = new Pixels(width, height).rgba(blobs.draw(sorted, background));
    pixels.draw(view.context, 0, 0, view.width, view.height, { smooth: true });
    const [x, y] = [spot[0] * width, spot[1] * height];
    const { context: c } = view;
    for (const [color, line] of [[colors.stage, 5], [colors.ink, 2]]) {
      c.beginPath();
      c.arc(x, y, 7, 0, 7);
      c.strokeStyle = color;
      c.lineWidth = line;
      c.stroke();
    }
    const [steps, tones] = [blobs.pixel(x, y, sorted), blobs.colors()];
    blobs.free();
    const percent = (v) => `${fixed(100 * v, 0)}%`;
    const lines = [];
    for (let i = 0; i < steps.length; i += 4) {
      const [blob, distance, stops, light] = steps.subarray(i, i + 4);
      const tone = Array.from(tones.subarray(3 * blob, 3 * blob + 3), (v) => Math.round(255 * v));
      lines.push(h("tr", {},
        h("th", { scope: "row" }, h("i", { class: "key", style: `background: rgb(${tone})` }), NAMES[blob]),
        ...[fixed(distance, 1), percent(light), percent(stops), percent(light * stops)].map((text) => h("td", {}, text))));
    }
    body.replaceChildren(...lines);
  }

  return {
    redraw: refresh,
    frame() {
      if (!dirty && !nearest.view.dirty && !unsorted.view.dirty) return;
      [nearest, unsorted].forEach(drawHalf);
      dirty = nearest.view.dirty = unsorted.view.dirty = false;
    },
  };
}
