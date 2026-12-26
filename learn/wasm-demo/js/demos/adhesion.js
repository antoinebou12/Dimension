// A sticky strip on a plate in 3D: peel it from one end, or pull all of it at once.

import { choice, controls, digits, legend, readouts, stage } from "../ui.js";
import { View, colors, fade, mix } from "../view.js";

export function mount(root, wasm) {
  const NODES = 14;
  let mode = "peel";
  let running = true;
  let dirty = true;

  const modes = choice(
    root,
    "How to pull",
    [
      ["peel", "Peel from one end"],
      ["uniform", "Pull everything at once"],
    ],
    mode,
    (next) => {
      mode = next;
      strip.setMode(mode);
      strip.reset();
      heightCtrl.value = 0.08;
      strip.setPullHeight(0.08);
      autoPull = true;
      autoTime = 0;
      dirty = true;
    },
  );

  const canvas = stage(root, "A sticky strip on a plate, with a line for every bond", "tall grab");
  const view = new View(canvas, { target: [0, 0.32, 0], fit: [2.4, 1.4], yaw: 0.48, pitch: 0.34 });

  legend(root, [
    ["s1", "Holds"],
    ["s2", "Weakens"],
    ["muted", "Broken"],
    ["s3", "Pull"],
  ]);

  const row = controls(root);
  const heightCtrl = row.slider(
    "Pull height",
    { min: 0.05, max: 1.4, step: 0.01, value: 0.08, format: (v) => `${v.toFixed(2)} m` },
    (v) => {
      autoPull = false;
      strip.setPullHeight(v);
      dirty = true;
    },
  );
  const tiltCtrl = row.slider(
    "Plate tilt",
    { min: 0, max: 180, step: 1, value: 0, format: (v) => `${v}°` },
    (v) => {
      strip.setTiltDegrees(v);
      dirty = true;
    },
  );
  const strengthCtrl = row.slider(
    "Strength of the glue",
    { min: 4, max: 32, step: 1, value: 12, format: (v) => `${v} N/m` },
    (v) => {
      strip.setAdhesion(0.10, 0.28, v, 0.5);
      dirty = true;
    },
  );
  row.button("Reset", () => {
    strip.reset();
    heightCtrl.value = 0.08;
    strip.setPullHeight(0.08);
    tiltCtrl.value = 0;
    strip.setTiltDegrees(0);
    autoPull = true;
    autoTime = 0;
    dirty = true;
  });
  const pauseBtn = row.button("Pause", () => {
    running = !running;
    pauseBtn.textContent = running ? "Pause" : "Resume";
  });

  const out = readouts(root, {
    mode: "How",
    active: "Bonds that hold",
    current: "Force now",
    peak: "Peak force",
    limit: "All bonds together",
  });

  const strip = new wasm.AdhesionStrip(NODES, 0.10, 0.28, strengthCtrl.value, 0.5, mode);
  // Start slightly peeled on load so the very first frame shows attached, softening, and broken bonds.
  let autoPull = true;
  let autoTime = 0.55;
  strip.setPullHeight(0.42);
  heightCtrl.value = 0.42;
  for (let i = 0; i < 45; i++) strip.step(1 / 60);

  function rotatePlate([x, y, z], radians) {
    const c = Math.cos(radians);
    const s = Math.sin(radians);
    return [x * c + y * s, -x * s + y * c, z];
  }

  function draw() {
    view.clear();
    const tiltRad = (tiltCtrl.value * Math.PI) / 180;
    const toWorld = (p) => rotatePlate(p, tiltRad);
    const halfX = 2.15;
    const halfZ = 0.65;

    // Plate slab tilted with the active gravity angle.
    const top = [
      toWorld([-halfX, 0, -halfZ]),
      toWorld([halfX, 0, -halfZ]),
      toWorld([halfX, 0, halfZ]),
      toWorld([-halfX, 0, halfZ]),
    ];
    const bot = [
      toWorld([-halfX, -0.09, -halfZ]),
      toWorld([halfX, -0.09, -halfZ]),
      toWorld([halfX, -0.09, halfZ]),
      toWorld([-halfX, -0.09, halfZ]),
    ];
    view.polygon(bot, { fill: mix(colors.shape, colors.stage, 0.35), stroke: colors.line, width: 1 });
    view.polygon(top, { fill: colors.shape, stroke: colors.ink, width: 1.2 });
    // Plate front edge thickness.
    view.polygon([top[3], top[2], bot[2], bot[3]], { fill: mix(colors.shape, colors.ink, 0.12), stroke: colors.line, width: 1 });
    view.polygon([top[0], top[3], bot[3], bot[0]], { fill: mix(colors.shape, colors.ink, 0.2), stroke: colors.line, width: 1 });

    // Subtle grid lines across the plate surface.
    for (let gx = -1.6; gx <= 1.61; gx += 0.8) {
      view.line(toWorld([gx, 0.002, -halfZ]), toWorld([gx, 0.002, halfZ]), fade(colors.ink, 0.16), 1);
    }

    const pos = strip.positions();
    const forces = strip.bondForces();
    const states = strip.bondStates();
    const n = strip.nodeCount;
    const maxF = Math.max(strip.maxNodeForce, 1e-6);
    const stripZ = 0.34;

    const node = (i) => [pos[3 * i], pos[3 * i + 1], 0];
    // The plate is one large face, so its depth says little about what covers what.
    const lift = view.toView(toWorld([0, 1, 0]))[2] > view.toView([0, 0, 0])[2] ? 30 : -30;

    // Draw adhesion bonds between plate and each node center.
    for (let i = 0; i < n; i++) {
      const p = node(i);
      const st = states[i];
      const base = toWorld([p[0], 0.003, 0]);
      const tip = toWorld(p);
      const ratio = Math.min(1, forces[i] / maxF);
      if (st === 2) {
        view.dot(base, 2.5, fade(colors.muted, 0.45), { ring: false, lift });
      } else {
        const col = st === 1 ? colors.s2 : colors.s1;
        view.line(base, tip, col, 1.5 + 3.0 * ratio, { lift });
        view.dot(base, 3, col, { ring: false, lift });
      }
    }

    // Draw the 3D ribbon strip quads.
    for (let i = 0; i < n - 1; i++) {
      const a = node(i);
      const b = node(i + 1);
      const quad = [
        toWorld([a[0], a[1], -stripZ]),
        toWorld([b[0], b[1], -stripZ]),
        toWorld([b[0], b[1], stripZ]),
        toWorld([a[0], a[1], stripZ]),
      ];
      const st = Math.max(states[i], states[i + 1]);
      const baseColor = st === 2 ? mix(colors.muted, colors.stage, 0.25) : st === 1 ? colors.s2 : colors.s1;
      const dx = b[0] - a[0];
      const dy = b[1] - a[1];
      const len = Math.hypot(dx, dy) || 1;
      const normal = toWorld([-dy / len, dx / len, 0]);
      const fill = view.shade(baseColor, normal);
      view.polygon(quad, { fill, stroke: mix(fill, colors.ink, 0.35), width: 0.9, lift });
    }

    // Draw pull handle and tether(s).
    const h = heightCtrl.value;
    const handleY = h + 0.25;
    if (mode === "peel") {
      const anchor = node(0);
      const topPt = toWorld([anchor[0], handleY, 0]);
      view.line(toWorld(anchor), topPt, colors.s3, 2.5);
      view.dot(topPt, 6, colors.s3);
      view.arrow(topPt, toWorld([0, Math.min(0.45, 0.04 * strip.handleForce + 0.1), 0]), colors.s3, 2.5);
    } else {
      const leftX = node(0)[0];
      const rightX = node(n - 1)[0];
      const barL = toWorld([leftX, handleY, 0]);
      const barR = toWorld([rightX, handleY, 0]);
      view.line(barL, barR, colors.s3, 4);
      for (let i = 0; i < n; i += 2) {
        const a = node(i);
        view.line(toWorld(a), toWorld([a[0], handleY, 0]), fade(colors.s3, 0.75), 1.5);
      }
      const mid = toWorld([0.5 * (leftX + rightX), handleY, 0]);
      view.dot(mid, 6, colors.s3);
      view.arrow(mid, toWorld([0, Math.min(0.45, 0.008 * strip.handleForce + 0.1), 0]), colors.s3, 2.5);
    }

    // Gravity arrow indicator at corner.
    view.arrow([1.65, 0.85, 0.2], [0, -0.35, 0], colors.ink, 1.8);
    view.text([1.65, 0.45, 0.2], "g", { dx: 6, dy: 4 });

    view.flush();

    out.set({
      mode: mode === "peel" ? "Peel" : "All at once",
      active: `${strip.activeBonds} of ${n}`,
      current: `${digits(strip.handleForce, 3)} N`,
      peak: `${digits(strip.peakForce, 3)} N`,
      limit: `${digits(strip.maxSimultaneousForce, 3)} N`,
    });
    dirty = false;
  }

  // Expose a helper so E2E tests can keep modes synced clearly.
  modes.value = mode;
  draw();

  return {
    redraw: () => {
      dirty = true;
      draw();
    },
    frame(dt) {
      if (running) {
        if (autoPull) {
          autoTime += dt;
          const phase = Math.min(1, autoTime / 4.5);
          const target = 0.08 + 0.95 * (0.5 - 0.5 * Math.cos(Math.PI * phase));
          heightCtrl.value = target;
          strip.setPullHeight(target);
          if (phase >= 1) autoPull = false;
        }
        strip.step(dt);
        dirty = true;
      }
      if (dirty || view.dirty) {
        view.dirty = false;
        draw();
      }
    },
  };
}
