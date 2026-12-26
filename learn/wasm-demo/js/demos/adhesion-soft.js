// A soft block that sticks to a plate: pull it off, and see from above where the glue breaks first.

import { sheet } from "../flat.js";
import { cross, normalize, sub } from "../math.js";
import { percent } from "../mesh.js";
import { choice, controls, digits, h, legend, readouts, stage } from "../ui.js";
import { View, colors, draggable, fade, mix } from "../view.js";

const TILT = 0.35;
const TOP = 0.048; // height of the block in meters
const LOWEST = -0.004;
const HIGHEST = 0.05;
const LIFT_SPEED = 0.012;

export function mount(root, wasm) {
  let running = true;
  let lifting = true;
  let dirty = true;
  let way = "straight";
  let lifted = 0;

  choice(root, "How to pull", [["straight", "Straight up"], ["tilted", "One side first"]], way, (next) => {
    way = next;
    start();
  });

  const [left, right] = [h("div"), h("div")];
  root.append(h("div", { class: "picture-and-map" }, left, right));
  const canvas = stage(left, "A soft block between a plate and a gripper", "grab");
  const view = new View(canvas, { target: [0, 0.044, 0], fit: [0.085, 0.068], yaw: 0.55, pitch: 0.16 });
  const map = sheet(right, "The glue under the block, seen from above");

  legend(root, [["s1", "Holds, stronger color for a stronger pull"], ["s2", "Weakens"], ["muted", "Broken"], ["s3", "Gripper"]]);

  const row = controls(root);
  const height = row.slider(
    "Height of the gripper",
    { min: 1000 * LOWEST, max: 1000 * HIGHEST, step: 0.5, value: 0, format: (v) => `${v} mm` },
    (v) => {
      lifting = false;
      grip(v / 1000);
    },
  );
  const stiffness = row.slider(
    "Stiffness of the springs",
    { min: 1.5, max: 3, step: 0.1, value: 1.6, format: (v) => `${digits(10 ** v, 2)} N/m` },
    (v) => {
      block.setStiffness(10 ** v);
      start();
    },
  );
  const glue = row.slider(
    "Strength of the glue",
    { min: 0.5, max: 2, step: 0.1, value: 1, format: (v) => `${v} N per cell` },
    (v) => {
      block.setGlue(v);
      start();
    },
  );
  row.button("Pull off", start);
  row.button("Press on", () => {
    lifting = false;
    height.value = 1000 * LOWEST;
    grip(LOWEST);
    block.clearPeak();
  });
  const pause = row.button("Pause", () => {
    running = !running;
    pause.textContent = running ? "Pause" : "Resume";
  });

  const out = readouts(root, {
    holding: "Cells that hold",
    force: "Force now",
    peak: "Peak force",
    all: "All cells at once",
    used: "Used of the glue",
  });

  const block = new wasm.SoftBlock(10 ** stiffness.value, glue.value);
  const [nx, ny, nz] = block.counts();
  const under = nx * nz;

  /** New glue, and the gripper starts to move up. */
  function start() {
    block.reset();
    lifted = 0;
    lifting = true;
    dirty = true;
  }

  function grip(up) {
    lifted = up;
    // The tilt grows during the first centimeter.
    const part = Math.min(1, Math.max(0, up / 0.01));
    block.setGrip(0, up, way === "tilted" ? TILT * part : 0);
    dirty = true;
  }

  draggable(view, () => [{
    at: [0, TOP + lifted, 0],
    reach: 60,
    move: ([, y]) => {
      lifting = false;
      height.value = 1000 * Math.min(HIGHEST, Math.max(LOWEST, y - TOP));
      grip(height.value / 1000);
    },
  }]);

  // The sides and the underside as faces with four points each.
  const at = (x, y, z) => y * nx * nz + z * nx + x;
  const faces = [];
  for (let y = 0; y + 1 < ny; y++) {
    for (let x = 0; x + 1 < nx; x++) {
      faces.push([at(x, y, nz - 1), at(x + 1, y, nz - 1), at(x + 1, y + 1, nz - 1), at(x, y + 1, nz - 1)]);
      faces.push([at(x + 1, y, 0), at(x, y, 0), at(x, y + 1, 0), at(x + 1, y + 1, 0)]);
    }
    for (let z = 0; z + 1 < nz; z++) {
      faces.push([at(nx - 1, y, z + 1), at(nx - 1, y, z), at(nx - 1, y + 1, z), at(nx - 1, y + 1, z + 1)]);
      faces.push([at(0, y, z), at(0, y, z + 1), at(0, y + 1, z + 1), at(0, y + 1, z)]);
    }
  }
  for (let z = 0; z + 1 < nz; z++) {
    for (let x = 0; x + 1 < nx; x++) faces.push([at(x, 0, z), at(x + 1, 0, z), at(x + 1, 0, z + 1), at(x, 0, z + 1)]);
  }

  const normalOf = (p) => normalize(cross(sub(p[1], p[0]), sub(p[3], p[0])));

  function drawBlock(points, bonds) {
    view.clear();
    const point = (i) => [points[3 * i], points[3 * i + 1], points[3 * i + 2]];
    // The plate is one large face, so its depth says little about what covers what.
    const lift = view.pitch >= 0 ? 1 : -1;
    view.box([0, -0.003, 0], [0.08, 0.003, 0.065], [0, 0, 0, 1], colors.shape);
    for (let i = 0; i < under; i++) {
      const [x, z, pull, state] = bonds.subarray(4 * i, 4 * i + 4);
      if (state < 2) view.line([x, 0, z], point(i), state === 1 ? colors.s2 : colors.s1, 1.2 + 1.5 * pull, { lift });
    }
    const rubber = mix(colors.s1, colors.shape, 0.35);
    for (const face of faces) {
      const p = face.map(point);
      const fill = view.shade(rubber, normalOf(p));
      view.polygon(p, { fill, stroke: mix(fill, colors.stage, 0.3), width: 0.7, cull: true, lift });
    }
    drawGripper(point, lift);
    view.flush();
  }

  /** A thin plate on the top of the block, and an arrow for its force. */
  function drawGripper(point, lift) {
    const [a, b, c] = [at(0, ny - 1, 0), at(nx - 1, ny - 1, 0), at(0, ny - 1, nz - 1)].map(point);
    const [across, along] = [sub(b, a), sub(c, a)];
    const up = normalize(cross(along, across));
    const place = (x, z, y) => a.map((v, k) => v + x * across[k] + z * along[k] + y * up[k]);
    const [o, w] = [-0.05, 1.05];
    const [low, high] = [0, 0.006].map((y) => [[o, o], [w, o], [w, w], [o, w]].map(([x, z]) => place(x, z, y)));
    const face = (p) =>
      view.polygon(p, {
        fill: view.shade(colors.s3, normalOf(p)), stroke: mix(colors.s3, colors.ink, 0.3), width: 1, cull: true, lift: 2 * lift,
      });
    face([high[3], high[2], high[1], high[0]]);
    face([low[0], low[1], low[2], low[3]]);
    for (let i = 0; i < 4; i++) face([low[(i + 1) % 4], low[i], high[i], high[(i + 1) % 4]]);
    const part = Math.max(0, block.force) / block.strongest;
    if (part > 0.01) view.arrow(place(0.5, 0.5, 0.006), [0, 0.006 + 0.02 * part, 0], colors.s3, 3, 3);
  }

  function drawMap(bonds) {
    const c = map.context;
    map.clear();
    const size = Math.min(map.width / nx, map.height / nz);
    // A cell at the edge is only half as wide, like its share of the glue.
    const range = (k, n) => [Math.max(k - 0.5, 0), Math.min(k + 0.5, n - 1)].map((v) => (v - (n - 1) / 2) * size);
    const pale = mix(colors.s1, colors.stage, 0.75);
    for (let i = 0; i < under; i++) {
      const [x0, x1] = range(i % nx, nx);
      const [y0, y1] = range(Math.floor(i / nx), nz);
      const [pull, state] = bonds.subarray(4 * i + 2, 4 * i + 4);
      c.fillStyle = state === 2 ? fade(colors.muted, 0.3) : state === 1 ? colors.s2 : mix(pale, colors.s1, pull);
      c.fillRect(map.width / 2 + x0 + 1, map.height / 2 + y0 + 1, x1 - x0 - 2, y1 - y0 - 2);
    }
  }

  function draw() {
    const bonds = block.bonds();
    drawBlock(block.points(), bonds);
    drawMap(bonds);
    out.set({
      holding: `${block.holding} of ${under}`,
      force: `${digits(block.force, 3)} N`,
      peak: `${digits(block.peak, 3)} N`,
      all: `${digits(block.strongest, 3)} N`,
      used: percent(block.peak / block.strongest),
    });
    dirty = false;
  }

  // The first picture shows the moment after the corners have let go.
  while (block.holding === under && lifted < HIGHEST) {
    grip(lifted + LIFT_SPEED / 60);
    block.step(1 / 60);
  }
  height.value = 1000 * lifted;
  draw();

  return {
    redraw: draw,
    frame(dt) {
      if (running) {
        if (lifting) {
          grip(Math.min(lifted + LIFT_SPEED * dt, HIGHEST));
          height.value = 1000 * lifted;
          // A little further than necessary, so that the gap is easy to see.
          lifting = lifted < HIGHEST && (block.holding > 0 || lifted < 0.03);
        }
        block.step(dt);
        dirty = true;
      }
      if (dirty || view.dirty || map.dirty) {
        view.dirty = map.dirty = false;
        draw();
      }
    },
  };
}
