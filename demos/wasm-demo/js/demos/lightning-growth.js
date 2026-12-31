// One bolt in slow motion: the voltage around it, the places to grow and their chances.

import { View, colors, fade } from "../view.js";
import { algorithm, caption, choice, controls, readouts, stage } from "../ui.js";
import { Pixels } from "../pixels.js";
import { table } from "../fields.js";
import { icon, iconButton } from "../icons.js";
import { drawBolt } from "../lightning.js";

const [COLUMNS, ROWS] = [97, 65];
const MOST = 1500;
const FROM = { cloud: "From a cloud", middle: "From the middle" };

export function mount(root, { BoltLab }) {
  const from = choice(root, "Where it starts", Object.entries(FROM), "cloud", () => restart());
  const canvas = stage(root, "A branched bolt. The colors show the voltage around it, and dots show where it could grow next.", "");
  canvas.style.aspectRatio = `${COLUMNS} / ${ROWS}`;
  canvas.style.height = "auto";
  const say = caption(root);
  const bar = controls(root);
  const play = iconButton(bar, "pause", "Pause", () => setPlaying(!playing));
  iconButton(bar, "next", "One more piece", () => {
    setPlaying(false);
    grow(1);
  });
  iconButton(bar, "again", "Start again", () => restart());
  const picky = bar.slider("How picky it is", { min: 0, max: 12, step: 1, value: 6 }, () => restart());
  const dots = bar.toggle("Show the chances", true);
  const numbers = readouts(root, { pieces: "Pieces", spots: "Places to grow", best: "Chance of the best place", dimension: "Between a line (1) and a disc (2)" });
  algorithm(root, [
    [0, "*start* with one piece of the bolt"],
    [0, "*repeat* until it hits something"],
    [1, "take the voltage at each free cell next to the bolt"],
    [1, "chance = (how much lower it is than at the worst cell)^picky"],
    [1, "pick one cell at random with these chances, and add it"],
    [1, "add its voltage 1/r to all the other cells", "one number for each, no equations"],
  ]);
  const view = new View(canvas, { flat: true, target: [(COLUMNS - 1) / 2, (ROWS - 1) / 2, 0], fit: [COLUMNS / 2, ROWS / 2] });
  const pixels = new Pixels(COLUMNS, ROWS);
  const volts = table("#0b1026", "#1c2a5e", "#4a3f94", "#a8559b", "#f08a6c", "#ffe0a0");
  let [lab, seed, playing, hit, wait] = [null, 11, true, 0, 0];

  function setPlaying(on) {
    playing = on;
    const [name, words] = on ? ["pause", "Pause"] : ["play", "Play"];
    if (play.title === words) return;
    play.title = words;
    play.setAttribute("aria-label", words);
    play.replaceChildren(icon(name));
  }

  function restart() {
    lab?.free();
    lab = new BoltLab(COLUMNS, ROWS, 1, picky.value, seed++);
    if (from.value === "cloud") lab.setGround(0.3);
    lab.start((COLUMNS - 1) / 2, from.value === "cloud" ? ROWS - 1 : (ROWS - 1) / 2, 0);
    [hit, wait] = [0, 0];
    setPlaying(true);
  }

  /** Whether it has come to the edge of the picture. */
  function full() {
    const [x, y] = lab.end();
    return x <= 0 || x >= COLUMNS - 1 || y <= 0 || (y >= ROWS - 1 && from.value === "middle") || lab.count() >= MOST;
  }
  function grow(count) {
    for (let k = 0; k < count && !hit && !full(); k++) hit = lab.grow(1);
  }

  function explain() {
    if (hit) return "The bolt has reached the ground. Now the current flows through this channel, and only then you see the bright flash.";
    if (full()) return "It has come to the edge. Try another number for how picky it is.";
    if (picky.value === 0) return "With 0, each free cell has the same chance. This gives a round blob, like mold on bread.";
    if (picky.value < 4) return "A strong pull helps only a bit, so the gaps get filled as well. Moss and coral look like this.";
    if (picky.value < 9) return "The voltage falls fastest at the tips, so they get the next piece most of the time. But sometimes another place wins, and a branch begins.";
    return "Now it almost always takes the best cell. There are hardly any branches, and it looks like a crack.";
  }

  function draw() {
    view.clear();
    const picture = lab.picture(volts);
    view.push(-1, (c) => pixels.rgba(picture).draw(c, 0, 0, view.width, view.height, { smooth: true }));
    const spots = lab.spots();
    let best = 0;
    for (let i = 3; i < spots.length; i += 4) best = Math.max(best, spots[i]);
    if (dots.checked && !hit) {
      view.push(0.5, (c) => {
        c.fillStyle = fade("#7ef0c8", 0.9);
        for (let i = 0; i < spots.length; i += 4) {
          const [x, y, , k] = view.project([spots[i], spots[i + 1], 0]);
          const radius = 0.62 * k * Math.sqrt(spots[i + 3] / Math.max(best, 1e-9));
          if (radius < 0.35) continue;
          c.beginPath();
          c.arc(x, y, radius, 0, 7);
          c.fill();
        }
      });
    }
    drawBolt(view, lab.pieces(), (x, y) => [x, y, 0], { flash: hit ? 0.55 : 0, way: hit ? [...lab.way()] : [] });
    if (from.value === "cloud") view.line([-1, -0.4, 0], [COLUMNS, -0.4, 0], colors.muted, 4, { lift: 2 });
    view.flush();
    const dimension = lab.dimension();
    numbers.set({
      pieces: String(lab.count()), spots: String(spots.length / 4), best: `${(100 * best).toFixed(1)} %`,
      dimension: Number.isNaN(dimension) ? "–" : dimension.toFixed(2),
    });
    say(explain());
  }

  restart();
  return {
    redraw: draw,
    frame(dt) {
      if (playing) {
        wait += dt;
        const count = picky.value < 4 ? 5 : 1;
        for (; wait > 0.03; wait -= 0.03) grow(count);
      }
      draw();
    },
  };
}
