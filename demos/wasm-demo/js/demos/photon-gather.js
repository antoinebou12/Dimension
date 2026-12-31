// The circle that collects photons: a small one is noisy, and a large one washes out the picture.

import { frameOf, gallery, percent } from "../painters.js";
import { caption, controls, digits, h, readouts } from "../ui.js";
import { colors, fade } from "../view.js";

const SIZE = [420, 280];
/** On the bright heart in the ring. */
const START = [-0.69, -0.03];
/** Rounds only smooth the edges of things, because the map stays the same. */
const ROUNDS = 12;

export function mount(root) {
  const split = h("div", { class: "main-side" });
  root.append(split);
  const [left, right] = [h("div"), h("div")];
  split.append(left, right);
  const [picture] = gallery(left, [["The picture", "a glass ball and a golden ring. Move the pointer over the table."]], SIZE);
  picture.canvas.parentElement.parentElement.className = "";
  picture.canvas.style.touchAction = "none";
  picture.canvas.style.cursor = "crosshair";
  const lens = frameOf(right, "The circle", "the photons around the place below the pointer", [1, 1]);
  lens.canvas.style.maxWidth = "19rem";
  const numbers = readouts(right, { inside: "Photons in the circle", noise: "Noise, about 1 / √n", light: "Light here" });
  const say = caption(root);
  const bar = controls(root);
  const count = bar.slider("Photons", { min: 10, max: 19, value: 15, format: (v) => (2 ** v).toLocaleString("en") }, () => start());
  const radius = bar.slider("Radius of the circle", { min: -7, max: -1.5, step: 0.25, value: -3.75, format: (v) => `${(100 * 2 ** v).toFixed(1)} cm` }, () => start());

  let place = START;
  let seen = null;

  function start() {
    picture.painter.start(["caustics", [0.87], "photons", [2 ** count.value, 2 ** radius.value], ...SIZE], { rounds: ROUNDS });
    look();
  }

  const look = () => picture.painter.ask("circle", ...place);
  picture.painter.onanswer = (answer) => {
    if (answer.length) seen = answer;
    picture.view.dirty = lens.view.dirty = true;
  };

  const point = (event) => {
    const box = picture.canvas.getBoundingClientRect();
    place = [(2 * (event.clientX - box.left) - box.width) / box.height, 1 - (2 * (event.clientY - box.top)) / box.height];
    look();
  };
  for (const kind of ["pointermove", "pointerdown"]) picture.canvas.addEventListener(kind, point);

  picture.over = ({ x, y, scale }) => {
    if (!seen) return;
    const c = picture.view.context;
    const half = (SIZE[1] * scale) / 2;
    const at = (i) => [x + (SIZE[0] * scale) / 2 + seen[i] * half, y + half - seen[i + 1] * half];
    c.fillStyle = "rgba(51, 140, 237, 0.75)";
    for (let i = 97; i < seen.length; i += 5) {
      const [px, py] = at(i);
      c.fillRect(px - 1, py - 1, 2, 2);
    }
    for (const [color, width] of [["rgba(0, 0, 0, 0.6)", 4], ["#ffffff", 2]]) {
      c.beginPath();
      for (let i = 0; i < 48; i++) c.lineTo(...at(1 + 2 * i));
      c.closePath();
      c.strokeStyle = color;
      c.lineWidth = width;
      c.stroke();
    }
  };

  function drawLens() {
    const { view } = lens;
    const c = view.context;
    view.clear();
    if (!seen) return;
    const r = 0.46 * Math.min(view.width, view.height);
    const [mx, my] = [view.width / 2, view.height / 2];
    c.beginPath();
    c.arc(mx, my, r, 0, 7);
    c.fillStyle = fade(colors.s1, 0.08);
    c.fill();
    c.strokeStyle = colors.ink;
    c.lineWidth = 2;
    c.stroke();
    const n = (seen.length - 97) / 5;
    const size = Math.max(0.8, Math.min(6, 90 / Math.sqrt(n + 1)));
    c.fillStyle = fade(colors.s1, 0.8);
    c.beginPath();
    for (let i = 97; i < seen.length; i += 5) {
      const [px, py] = [mx + seen[i + 2] * r, my - seen[i + 3] * r];
      const own = size * Math.sqrt(seen[i + 4]);
      c.moveTo(px + own, py);
      c.arc(px, py, own, 0, 7);
    }
    c.fill();
    numbers.set({ inside: n, noise: n ? percent(1 / Math.sqrt(n)) : "–", light: digits(seen[0], 2) });
    say(!n
      ? "No photon is in the circle, so the map adds nothing here. Light that comes straight from the lamp needs no map, because a ray to the lamp finds it."
      : n < 12
        ? "Only a few photons are in the circle, so chance decides how bright this place is. The picture gets spots."
        : n > 900
          ? "So many photons give a steady result, but they come from far around. Sharp edges of light are washed out."
          : "Many photons in a small circle mean bright light. The dots near the edge are smaller because they count less, so no hard steps show up.");
  }

  start();
  return {
    redraw: () => (picture.view.dirty = lens.view.dirty = true),
    frame() {
      if (picture.tick()) {
        const [, , stored] = picture.painter.numbers;
        // The circle needs the new map, which did not exist when the page asked for the first time.
        look();
        picture.say(`${stored.toLocaleString("en")} marks from ${(2 ** count.value).toLocaleString("en")} photons, ${(picture.painter.spent / 1000).toFixed(2)} s`);
      }
      if (!lens.view.dirty) return;
      lens.view.dirty = false;
      drawLens();
    },
  };
}
