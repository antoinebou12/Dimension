// A robot drives through an office. On the left is the truth, on the right what the robot thinks.

import { View, colors, draggable, fade, rgb } from "../view.js";
import { groups, strokePath, strokePieces } from "../fields.js";
import { caption, choice, controls, h, legend, readouts, stage } from "../ui.js";

const SIZE = [14, 9];
/** Scans per second, and those of one lap. */
const [RATE, LAP] = [10, 380];
const CRATE = 0.35;
const length = (m) => (m < 1 ? `${Math.round(100 * m)} cm` : `${m.toFixed(1)} m`);

/** The map as a picture with one pixel per cell: white is free, dark is a wall. */
export function mapPicture(odds, width, height) {
  const picture = new OffscreenCanvas(Math.max(1, width), Math.max(1, height));
  if (!odds.length) return picture;
  const context = picture.getContext("2d");
  const image = context.createImageData(width, height);
  const [free, wall] = [rgb(colors.stage), rgb(colors.ink)];
  const unknown = rgb(colors.muted);
  for (let y = 0; y < height; y++) {
    for (let x = 0; x < width; x++) {
      const value = odds[(height - 1 - y) * width + x];
      const at = 4 * (y * width + x);
      const sure = Math.min(1, Math.abs(value) / 1.6);
      const color = value > 0 ? wall : free;
      for (let c = 0; c < 3; c++) image.data[at + c] = color[c];
      image.data[at + 3] = 255 * sure;
      if (value === 0) {
        for (let c = 0; c < 3; c++) image.data[at + c] = unknown[c];
        image.data[at + 3] = 70;
      }
    }
  }
  context.putImageData(image, 0, 0);
  return picture;
}

export function robot(view, [x, y, angle], color, { size = 0.32, faint = false, lift = 20 } = {}) {
  const at = (forward, side) => [x + Math.cos(angle) * forward - Math.sin(angle) * side, y + Math.sin(angle) * forward + Math.cos(angle) * side, 0];
  view.polygon([at(1.3 * size, 0), at(-size, 0.8 * size), at(-0.6 * size, 0), at(-size, -0.8 * size)], {
    fill: faint ? fade(color, 0.35) : color, stroke: faint ? color : colors.stage, width: 1.5, lift,
  });
}

export function mount(root, { SlamDrive }) {
  const method = choice(root, "Method", [["wheels", "Wheels only"], ["matching", "+ Scan matching"], ["loops", "+ Closing loops"]], "loops", () => restart());
  const pair = h("div", { class: "pair" });
  root.append(pair);
  const [left, right] = ["The truth", "What the robot thinks"].map((title) => {
    const side = h("div", {}, h("h3", {}, title));
    pair.append(side);
    return side;
  });
  const real = stage(left, "An office from above, with a robot, its laser beams and three crates. Drag a crate to move it", "pattern-map");
  const thought = stage(right, "The map that the robot has drawn so far, with its path, and the place where its wheels alone would put it", "pattern-map");
  legend(root, [["ink", "The truth"], ["s1", "Guess with SLAM"], ["s2", "Guess from the wheels alone"], ["good", "Links that close a loop"]]);
  const say = caption(root);
  const bar = controls(root);
  const play = bar.button("Pause", () => (playing = !playing));
  bar.button("Drive one lap", () => {
    drive.drive(LAP);
    follow();
  });
  bar.button("Start again", () => restart());
  const error = bar.slider("Error of the wheels", { min: 0, max: 15, value: 6, format: (v) => `${v}%` }, (v) => drive.setError(v / 100));
  const speed = bar.slider("Speed", { min: 1, max: 8, value: 3, format: (v) => `${v} ×` });
  const numbers = readouts(root, {
    off: "The robot is wrong by", wheels: "The wheels alone", frames: "Key frames", loops: "Places recognized", fit: "Scan on known walls",
  });

  const options = { flat: true, target: [SIZE[0] / 2, SIZE[1] / 2, 0], fit: [SIZE[0] / 2 + 0.4, SIZE[1] / 2 + 0.4] };
  const [world, mind] = [new View(real, options), new View(thought, options)];
  let drive = null;
  let playing = !matchMedia("(prefers-reduced-motion: reduce)").matches;
  let wait = 0;
  let trail = [];
  let map = null;

  function restart() {
    drive?.free();
    drive = new SlamDrive(method.value, error.value / 100, 3);
    trail = [];
    follow();
  }

  /** Reads what has changed after some scans. */
  function follow() {
    const poses = groups(drive.poses(), 3);
    trail.push(poses);
    if (trail.length > 2500) trail.shift();
    const [x, y, cell, width, height] = drive.mapFrame();
    map = { picture: mapPicture(drive.map(), width, height), x, y, wide: cell * width, high: cell * height };
    world.dirty = mind.dirty = true;
  }

  draggable(world, () =>
    groups(drive.crates(), 2).map(([x, y], i) => ({
      at: [x, y, 0],
      reach: 26,
      move: ([a, b]) => drive.moveCrate(i, a, b),
    })));

  function drawTruth() {
    world.clear();
    const [truth] = trail.at(-1);
    const beams = groups(drive.beams(), 3);
    world.push(-5, (c) => {
      c.beginPath();
      beams.forEach(([x, y], i) => {
        const [a, b] = world.project([x, y, 0]);
        i ? c.lineTo(a, b) : c.moveTo(a, b);
      });
      c.closePath();
      c.fillStyle = fade(colors.s1, 0.13);
      c.fill();
    });
    strokePieces(world, groups(drive.walls(), 4), colors.ink, 2.5);
    for (const [x, y] of groups(drive.crates(), 2)) {
      world.polygon([[-1, -1], [1, -1], [1, 1], [-1, 1]].map(([a, b]) => [x + CRATE * a, y + CRATE * b, 0]), { fill: colors.s2, stroke: colors.stage, width: 2, lift: 5 });
    }
    for (const [x, y, hit] of beams) if (hit) world.dot([x, y, 0], 1.8, colors.s1, { ring: false, lift: 10 });
    robot(world, truth, colors.ink);
    world.flush();
  }

  function drawThought() {
    mind.clear();
    const [, wheels, guess] = trail.at(-1);
    mind.push(-10, (c) => {
      const [a, b] = [mind.project([map.x, map.y + map.high, 0]), mind.project([map.x + map.wide, map.y, 0])];
      c.imageSmoothingEnabled = false;
      c.drawImage(map.picture, a[0], a[1], b[0] - a[0], b[1] - a[1]);
    });
    strokePath(mind, trail.map((t) => t[1]), fade(colors.s2, 0.8), 1.5, { dash: [5, 4] });
    const links = groups(drive.links(), 5);
    strokePieces(mind, links.filter((l) => !l[4]), colors.s1, 2, { lift: 1 });
    strokePieces(mind, links.filter((l) => l[4]), colors.good, 3, { lift: 2 });
    robot(mind, wheels, colors.s2, { faint: true });
    robot(mind, guess, colors.s1);
    mind.flush();
  }

  function redraw() {
    drawTruth();
    drawThought();
    const [off, wheels, frames, loops, , fit, waits] = drive.stats();
    numbers.set({ off: length(off), wheels: length(wheels), frames, loops, fit: method.value === "wheels" ? "–" : `${Math.round(100 * fit)}%` });
    say(waits ? "Something is in the way, so the robot waits. Move the crate away."
      : method.value === "wheels" ? "The robot believes its wheels. Each small error in the angle bends the map a bit more."
      : loops ? "The robot recognized a place. The loop is closed, and all places before share the error."
      : method.value === "loops" ? "Each scan is matched with the walls around. The robot has not been anywhere twice yet."
      : "Each scan is matched with the walls around. The errors are small, but nothing takes them back.");
  }

  restart();
  return {
    frame(dt) {
      play.textContent = playing ? "Pause" : "Drive";
      if (playing) {
        wait += dt * speed.value * RATE;
        const scans = Math.floor(wait);
        wait -= scans;
        if (scans) {
          drive.drive(scans);
          follow();
        }
      }
      if (world.dirty || mind.dirty) {
        redraw();
        world.dirty = mind.dirty = false;
      }
    },
    redraw() {
      follow();
      redraw();
    },
  };
}
