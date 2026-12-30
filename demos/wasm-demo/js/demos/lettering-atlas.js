// The same small picture of a letter twice: once it holds ink, and once distances. Then both get large.

import { colors, mix, rgb } from "../view.js";
import { caption, controls, h, readouts } from "../ui.js";
import { Pixels } from "../pixels.js";
import { letters, pointer, setHeight, sheet } from "../flat.js";

// As in algorithms::rendering::lettering.
const [CAPITAL, PEN, MARGIN, TOP] = [7, 0.45, 1.5, 9.5];
const SIGNS = Array.from({ length: 94 }, (_, i) => String.fromCharCode(33 + i));

/** Mixes the four closest pixels, as a graphics card does. */
function enlarge(values, columns, rows, zoom) {
  const along = (i, count) => {
    const place = Math.max(0, Math.min(count - 1, (i + 0.5) / zoom - 0.5));
    const first = Math.floor(place);
    return [first, Math.min(first + 1, count - 1), place - first];
  };
  const across = Array.from({ length: columns * zoom }, (_, i) => along(i, columns));
  const large = new Float32Array(columns * rows * zoom * zoom);
  for (let y = 0, k = 0; y < rows * zoom; y++) {
    const [top, bottom, down] = along(y, rows);
    for (const [left, right, t] of across) {
      const row = (r) => values[r * columns + left] * (1 - t) + values[r * columns + right] * t;
      large[k++] = row(top) * (1 - down) + row(bottom) * down;
    }
  }
  return large;
}

export function mount(root, { LetterAtlas, PenLetter }) {
  const pair = h("div", { class: "pair" });
  root.append(pair);
  const sides = [["ink", "The picture holds the ink"], ["distance", "The picture holds distances"]].map(([key, title]) => {
    const card = h("div", {}, h("h3", {}, title));
    pair.append(card);
    return { key, view: sheet(card, `${title}: its pixels, and the letter that a graphics card makes of them`) };
  });
  const out = readouts(root, { size: "Pixels for this letter", ink: "Wrong ink on the left", distance: "Wrong ink on the right" });
  const bar = controls(root);
  const height = bar.slider("Pixels for a capital letter", { min: 5, max: 35, value: 10 }, () => store());
  const pen = bar.slider("Pen on the right", { min: 0.15, max: 1.2, step: 0.05, value: PEN, format: (v) => (2 * v).toFixed(1) }, () => compute());
  const say = caption(root);
  const all = sheet(root, "All letters next to each other in one picture. The chosen one has a frame.");
  all.canvas.style.cursor = "pointer";

  let sign = "R";
  let atlas = null;
  let whole = null;
  let pictures = null;
  let dirty = true;

  function store() {
    atlas?.free();
    atlas = new LetterAtlas(height.value);
    whole = null;
    compute();
  }

  function compute() {
    const [, , columns, rows] = atlas.place(sign);
    // Enough pixels for a sharp letter on this screen.
    const zoom = Math.max(1, Math.round((290 * (window.devicePixelRatio || 1)) / rows));
    const ink = atlas.ink(sign, PEN);
    const [x, y] = atlas.place(sign);
    const bytes = atlas.pixels();
    const near = Array.from({ length: columns * rows }, (_, i) => bytes[(y + Math.floor(i / columns)) * atlas.columns + x + (i % columns)] / 255);
    const large = { ink: enlarge(ink, columns, rows, zoom), distance: atlas.enlarged(sign, pen.value, zoom) };

    const letter = new PenLetter(sign);
    const scale = (height.value / CAPITAL) * zoom;
    const exact = letter.distances(-MARGIN, TOP, 1 / scale, columns * zoom, rows * zoom);
    letter.free();
    const wrong = (values, half) => {
      let [sum, error] = [0, 0];
      exact.forEach((distance, i) => {
        const wanted = Math.max(0, Math.min(1, (half - distance) * scale + 0.5));
        sum += wanted;
        error += Math.abs(values[i] - wanted);
      });
      return `${((100 * error) / sum).toFixed(1)} %`;
    };
    pictures = { columns, rows, zoom, small: { ink, distance: near }, large, drawn: {} };
    out.set({ size: `${columns} × ${rows}`, ink: wrong(large.ink, PEN), distance: wrong(large.distance, pen.value) });
    say(pen.value === PEN
      ? "On both sides, the small picture has the same number of pixels. Mixed ink gets blurry. Mixed distances are still nearly right, so the edge is sharp."
      : "The pen can still change on the right, and the same picture gives thin and bold letters. On the left, this needs a new picture.");
    dirty = true;
  }

  function drawSide({ key, view }) {
    const { columns, rows, zoom, small, large, drawn } = pictures;
    const paint = (values, width, tall, from, to) => {
      const [a, b] = [rgb(from), rgb(to)];
      return new Pixels(width, tall).paint((i) => a.map((v, k) => v + (b[k] - v) * values[i]));
    };
    const ink = mix(colors.stage, colors.ink, 0.92);
    drawn[key] ??= [
      paint(small[key], columns, rows, colors.stage, key === "ink" ? ink : colors.s1),
      paint(large[key], columns * zoom, rows * zoom, colors.stage, ink),
    ];
    const tall = Math.min(300, ((view.width / 2 - 12) * rows) / columns);
    const wide = (tall * columns) / rows;
    setHeight(view, tall + 34);
    view.clear();
    drawn[key].forEach((picture, i) => {
      const middle = (view.width * (1 + 2 * i)) / 4;
      letters(view.context, i ? "On the screen" : "Stored", middle, 16, { size: 12, color: colors.muted, weight: 400 });
      picture.draw(view.context, middle - wide / 2, 28, wide, tall, { smooth: i === 1 });
    });
  }

  function drawAll() {
    const bytes = atlas.pixels();
    const rows = bytes.length / atlas.columns;
    if (!whole) {
      const [a, b] = [rgb(colors.stage), rgb(colors.s1)];
      whole = new Pixels(atlas.columns, rows).paint((i) => a.map((v, k) => v + ((b[k] - v) * bytes[i]) / 255));
    }
    const scale = all.width / atlas.columns;
    setHeight(all, rows * scale);
    all.clear();
    whole.draw(all.context, 0, 0, all.width, rows * scale, { smooth: scale < 1 });
    const [x, y, wide, tall] = atlas.place(sign).map((v) => v * scale);
    all.context.strokeStyle = colors.s2;
    all.context.lineWidth = 2;
    all.context.strokeRect(x + 1, y + 1, wide - 2, tall - 2);
  }

  all.canvas.addEventListener("click", (event) => {
    const [x, y] = pointer(all, event).map((v) => (v * atlas.columns) / all.width);
    const found = SIGNS.find((candidate) => {
      const [left, top, wide, tall] = atlas.place(candidate);
      return x >= left && x < left + wide && y >= top && y < top + tall;
    });
    if (!found) return;
    sign = found;
    compute();
  });

  store();
  return {
    redraw() {
      pictures.drawn = {};
      whole = null;
      dirty = true;
    },
    frame() {
      if (!dirty && ![all, ...sides.map((side) => side.view)].some((view) => view.dirty)) return;
      for (const side of sides) drawSide(side);
      drawAll();
      dirty = all.dirty = false;
      for (const side of sides) side.view.dirty = false;
    },
  };
}
