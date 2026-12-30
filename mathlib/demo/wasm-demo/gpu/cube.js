// The matrix product as the shader of the library computes it: groups of workers, one layer after the other.

import { colors, fade, mix } from "../../demos/js/view.js";
import { caption, controls, h, legend, player, readouts } from "../../demos/js/ui.js";
import { Folded, middle } from "./folded.js";

const [FETCH, MULTIPLY, WRITE] = [0, 1, 2];
const LARGEST = 8;
const FIRST = [3, 1, 4, 1, 2, 4, 2, 3, 1, 2, 3, 4, 2, 1, 3, 2, 4, 1, 2, 3];
const start = (shift) => Array.from({ length: LARGEST * LARGEST }, (_, i) => FIRST[(i * 7 + shift + (i >> 3)) % FIRST.length]);
const part = (t, from, to) => {
  const u = Math.max(0, Math.min(1, (t - from) / (to - from)));
  return u * u * (3 - 2 * u);
};

export function mount(root, lib) {
  // Both lists are rows of the largest matrix, so a smaller one is its upper left corner.
  const state = { n: 4, group: 2, a: start(0), b: start(5), worker: [1, 2] };
  const view = new Folded(root, "Matrix A as the left wall, B as the back wall and C as the floor. Each layer of blocks between them is multiplied at the same time.");
  legend(root, [["s1", "A"], ["s2", "B"], ["s3", "Multiplications at the same time"]]);
  const steps = player(root, { label: "Step", interval: 1.5, onChange: () => explain() });
  const say = caption(root);
  const worker = h("p", { class: "worker" });
  root.append(worker);
  const row = controls(root);
  row.select("Size of the matrices", [4, 6, 8].map((n) => [n, `${n} × ${n}`]), state.n, (n) => load({ n: Number(n) }));
  row.select("Workers in a group", [[1, "1, no groups"], [2, "2 × 2"], [4, "4 × 4"]], state.group, (g) => load({ group: Number(g) }));
  const numbers = readouts(root, { workers: "Workers", groups: "Groups", steps: "Multiplications, one after the other", reads: "Numbers read from A and B" });
  const card = h("p", { class: "units" });
  root.append(card);

  const at = { a: (i, k) => state.a[i * LARGEST + k], b: (k, j) => state.b[k * LARGEST + j] };
  let product = null;
  let list = [];
  let time = 1;
  let shown = 0;

  function load(next = {}) {
    Object.assign(state, next);
    const { n, group } = state;
    state.worker = state.worker.map((v) => Math.min(v, n - 1));
    compute();
    view.arrange(n, group);
    const groups = Math.ceil(n / group) ** 2;
    const idle = groups * group * group - n * n;
    numbers.set({
      workers: idle ? `${n * n}, and ${idle} without work` : n * n,
      groups, steps: `${n} instead of ${n ** 3}`,
      reads: group === 1 ? product.reads : `${product.reads} instead of ${2 * n ** 3}`,
    });
    steps.restart();
    steps.setMax(product.count, product.count);
  }

  /** The steps of the library for the numbers of now. */
  function compute() {
    const { n, group } = state;
    const byColumn = (of) => Float32Array.from({ length: n * n }, (_, i) => of(i % n, Math.floor(i / n)));
    const [a, b] = [byColumn(at.a), byColumn(at.b)];
    product?.free();
    product = new lib.TiledSteps(n, n, n, a, b, group);
    list = Array.from({ length: product.count }, (_, i) => {
      const [kind, k] = product.phase(i);
      return { kind, k, products: product.products(i), sums: product.sums(i) };
    });
    checkCard(a, b);
    view.dirty = true;
  }

  let asked = 0;
  /** Lets the real card compute the same product, if there is one. */
  async function checkCard(a, b) {
    const turn = ++asked;
    const ready = navigator.gpu && typeof lib.initGpuAsync === "function" && (await lib.initGpuAsync().catch(() => false));
    if (turn !== asked) return;
    root.dataset.card = ready ? "yes" : "no";
    if (!ready) {
      card.textContent = "This browser has no access to a graphics card. The library took the same steps on the processor.";
      return;
    }
    const { n } = state;
    const [x, y] = [a, b].map((data) => lib.WasmMatrix32.fromArray(n, n, data));
    const result = await lib.matmulF32GpuAsync(x, y).catch(() => null);
    x.free();
    y.free();
    if (turn !== asked) return result?.free();
    const same = result?.toArray().every((v, i) => v === list.at(-1).sums[i]);
    result?.free();
    root.dataset.card = same ? "same" : "different";
    card.textContent = same ? "Your graphics card just computed the same product with the real shader, and got the same numbers."
      : "Your graphics card did not give the same numbers as the steps in the picture.";
  }

  function explain() {
    view.dirty = true;
    const { step } = steps;
    if (step !== shown) time = matchMedia("(prefers-reduced-motion: reduce)").matches ? 1 : 0;
    shown = step;
    const { n, group } = state;
    const now = list[step - 1];
    follow(step);
    if (!now) return say("Each number of C has a worker of its own. Tap one to follow its worker, or tap a number of A or B to change it.");
    const last = Math.min(n, now.k + group);
    const range = last > now.k + 1 ? `s ${now.k + 1} to ${last}` : ` ${last}`;
    if (now.kind === FETCH) {
      return say(group === 1 ? "Without groups, every worker fetches each number on its own, from far away."
        : `Copy: each group brings the column${range} of A and the row${range} of B into its own small memory. Each worker carries one number of A and one of B.`);
    }
    if (now.kind === MULTIPLY) {
      return say(`One layer: all ${n * n} workers multiply at the same time, column ${now.k + 1} of A with row ${now.k + 1} of B. Then the products fall onto the sums.`);
    }
    return say(`Each worker writes its sum into C, once. ${n ** 3} multiplications are done, in ${n} layers.`);
  }

  /** The sum of the chosen worker, with the part that is done. */
  function follow(step) {
    const [i, j] = state.worker;
    const layers = list.slice(0, step).filter(({ kind }) => kind === MULTIPLY).length;
    const terms = Array.from({ length: state.n }, (_, k) => h(k < layers ? "b" : "span", {}, `${at.a(i, k)} · ${at.b(k, j)}`));
    const sum = step ? list[step - 1].sums[j * state.n + i] : 0;
    worker.replaceChildren(`Worker for row ${i + 1}, column ${j + 1}: `, ...terms.flatMap((term, k) => (k ? [" + ", term] : [term])), " → ", h("output", {}, String(sum)));
  }

  // A short press picks a number, and a longer way turns the picture.
  let press = null;
  view.canvas.addEventListener("pointerdown", (e) => (press = [e.clientX, e.clientY]));
  view.canvas.addEventListener("pointerup", (e) => {
    if (press && Math.hypot(e.clientX - press[0], e.clientY - press[1]) < 6) pick(e);
    press = null;
  });

  function pick(event) {
    const box = view.canvas.getBoundingClientRect();
    const point = [event.clientX - box.left, event.clientY - box.top];
    const { n } = state;
    for (let r = 0; r < n; r++) {
      for (let s = 0; s < n; s++) {
        if (inside(point, view.fieldC(r, s))) return choose([r, s]);
        if (inside(point, view.fieldA(r, s))) return raise(state.a, r, s);
        if (inside(point, view.fieldB(r, s))) return raise(state.b, r, s);
      }
    }
  }

  const inside = ([x, y], corners) => {
    const p = corners.map((q) => view.project(q));
    const signs = p.map(([ax, ay], i) => {
      const [bx, by] = p[(i + 1) % 4];
      return Math.sign((bx - ax) * (y - ay) - (by - ay) * (x - ax));
    });
    return signs.every((s) => s >= 0) || signs.every((s) => s <= 0);
  };

  function choose(place) {
    state.worker = place;
    follow(steps.step);
    view.dirty = true;
  }

  function raise(matrix, r, s) {
    matrix[r * LARGEST + s] = (matrix[r * LARGEST + s] % 5) + 1;
    compute();
    follow(steps.step);
  }

  function draw() {
    view.clear();
    view.pose();
    const { n, group } = state;
    const step = steps.step;
    const [now, before] = [list[step - 1], list[step - 2]];
    const { up } = view;
    const busy = now?.kind === MULTIPLY ? now.k : -1;
    const slab = now && now.kind !== WRITE ? Math.floor(now.k / group) : -1;
    const [i0, j0] = state.worker;

    // A and B: pale where the groups have a copy, and full where they multiply.
    const wall = (field, value, color, chosen) => {
      for (let r = 0; r < n; r++) {
        for (let k = 0; k < n; k++) {
          const corners = field(r, k);
          const strength = k === busy ? 0.55 : Math.floor(k / group) === slab ? 0.24 : 0.07;
          view.polygon(corners, { fill: mix(colors.stage, color, strength), stroke: colors.line, lift: -20 });
          if (chosen === r) view.polygon(corners, { stroke: colors.ink, width: 1.6, lift: -19 });
          view.number(middle(corners), value(r, k), { lift: -18 });
        }
      }
    };
    wall((i, k) => view.fieldA(i, k), at.a, colors.s1, i0);
    wall((j, k) => view.fieldB(k, j), (j, k) => at.b(k, j), colors.s2, j0);

    // C: the sums without the layer that still floats above them.
    const landed = part(time, 0.05, 0.5);
    const sums = (landed >= 1 ? before : list[step - 3])?.sums;
    const done = now?.kind === WRITE ? part(time, 0.5, 1) : 0;
    for (let i = 0; i < n; i++) {
      for (let j = 0; j < n; j++) {
        const corners = view.fieldC(i, j);
        const lit = busy >= 0 ? 0.35 * (1 - up) * part(time, 0.4, 0.9) : 0;
        view.polygon(corners, { fill: mix(colors.stage, colors.s3, Math.max(lit, 0.1 + 0.3 * done)), stroke: colors.line, lift: -30 });
        if (i === i0 && j === j0) view.polygon(corners, { stroke: colors.ink, width: 1.6, lift: -29 });
        view.number(middle(corners), sums?.[j * n + i] ?? 0, { lift: -28, color: done > 0.5 ? colors.ink : colors["ink-2"] });
        if (busy >= 0 && up < 1) {
          view.number(middle(corners), `+${now.products[j * n + i]}`, { lift: -27, color: colors.s3, part: 0.28, least: 28, alpha: (1 - up) * part(time, 0.5, 0.9), dx: 0.24, dy: -0.33 });
        }
      }
    }

    names();
    frames(now, before);
    if (now?.kind === FETCH) travel(now.k, part(time, 0.35, 1));
    if (up > 0) {
      if (now?.kind === MULTIPLY) copies(slab, 1);
      if (before?.kind === MULTIPLY && landed < 1) layer(before, 1, landed);
      if (now?.kind === MULTIPLY) layer(now, part(time, 0.35, 0.9), 0);
    }
    view.flush();
  }

  const each = (task) => {
    for (let r = 0; r < state.n; r += state.group) for (let s = 0; s < state.n; s += state.group) task(r, s);
  };

  /** Letters next to the matrices. */
  function names() {
    const { side } = view;
    const top = view.level(0) + 1.45;
    for (const [p, text, color] of [[view.onA(top, side / 2), "A", colors.s1], [view.onB(top, side / 2), "B", colors.s2], [[side / 2, 0, view.outer + 0.55], "C", colors.s3]]) {
      view.number(p, text, { color, part: 0.6, lift: 50 });
    }
  }

  /** The rest of the work of each group, as a pale column that gets shorter from above. */
  function frames(now, before) {
    const { group, n } = state;
    const { up } = view;
    const layers = now ? (now.kind === WRITE ? n : now.kind === MULTIPLY ? now.k + 1 : now.k) : 0;
    const color = mix(colors.s3, colors.muted, 0.35);
    each((r, s) => {
      const [x0, z0] = [view.start(s), view.start(r)];
      const [x1, z1] = [x0 + group, z0 + group];
      const pad = 0.07;
      const floor = [[x0 - pad, 0, z0 - pad], [x1 + pad, 0, z0 - pad], [x1 + pad, 0, z1 + pad], [x0 - pad, 0, z1 + pad]];
      view.polygon(floor, { stroke: color, width: 1.4, lift: -26 });
      if (up === 0 || layers >= n) return;
      const [low, high] = [view.level(n - 1), view.level(layers) + 1];
      const corner = (i) => [i & 1 ? x1 : x0, i & 2 ? high : low, i & 4 ? z1 : z0];
      // Only the three sides that one can see from here.
      for (const face of [[1, 5, 7, 3], [4, 5, 7, 6], [2, 3, 7, 6]]) {
        view.polygon(face.map(corner), { fill: fade(color, 0.08 * up), stroke: fade(color, 0.55 * up), lift: 0.3 });
      }
    });
  }

  /** The parts of A and B on their way to the groups. */
  function travel(from, way) {
    const { group, n } = state;
    const { up } = view;
    const upTo = Math.min(n, from + group);
    each((r, s) => {
      for (let k = from; k < upTo; k++) {
        for (let q = 0; q < group; q++) {
          if (r + q < n) patch(view.fieldA(r + q, k), copyA(r + q, k, s), at.a(r + q, k), colors.s1);
          if (s + q < n) patch(view.fieldB(k, s + q), copyB(k, s + q, r), at.b(k, s + q), colors.s2);
        }
      }
    });
    function patch(home, goal, value, color) {
      const corners = home.map((p, i) => p.map((v, k) => v + (goal[i][k] - v) * way));
      const alpha = up > 0.5 ? 1 : 1 - part(way, 0.7, 1);
      view.polygon(corners, { fill: fade(mix(colors.stage, color, 0.42), 0.92 * alpha), stroke: fade(color, alpha), lift: 0.1 });
      view.number(middle(corners), value, { lift: 0.14, alpha });
    }
  }

  /** Places of the copies: at the left and at the back side of the column of a group. Flat, over C. */
  const copyA = (i, k, s) => {
    const { up } = view;
    const x = view.start(s) - 0.06;
    const [y, z] = [view.level(k), view.start(i)];
    return [[x, y, z], [x, y, z + 1], [x, y + 1, z + 1], [x, y + 1, z]].map(([a, b, c], q) => [a + (1 - up) * (q > 1 ? 0 : 1), b * up, c]);
  };
  const copyB = (k, j, r) => {
    const { up } = view;
    const z = view.start(r) - 0.06;
    const [x, y] = [view.start(j), view.level(k)];
    return [[x, y, z], [x + 1, y, z], [x + 1, y + 1, z], [x, y + 1, z]].map(([a, b, c], q) => [a, b * up, c + (1 - up) * (q > 1 ? 0 : 1)]);
  };

  function copies(slab, alpha) {
    const { group, n } = state;
    const { up } = view;
    const k0 = slab * group;
    const { k: busy } = list[steps.step - 1];
    each((r, s) => {
      for (let k = Math.max(k0, busy); k < Math.min(n, k0 + group); k++) {
        const strength = k === busy ? 0.6 : 0.3;
        for (let q = 0; q < group; q++) {
          if (r + q < n) view.polygon(copyA(r + q, k, s), { fill: fade(mix(colors.stage, colors.s1, strength), alpha * up), stroke: fade(colors.s1, 0.7 * up) });
          if (s + q < n) view.polygon(copyB(k, s + q, r), { fill: fade(mix(colors.stage, colors.s2, strength), alpha * up), stroke: fade(colors.s2, 0.7 * up) });
        }
      }
    });
  }

  /** The multiplications of one layer. `grown` says how large the blocks are, and `fallen` how deep. */
  function layer({ k, products }, grown, fallen) {
    const { n } = state;
    const { up } = view;
    const [i0, j0] = state.worker;
    const alpha = up * (1 - part(fallen, 0.6, 1));
    if (grown <= 0 || alpha <= 0) return;
    const home = view.level(k) + 0.5;
    const y = home + (0.2 - home) * fallen;
    const half = 0.42 * grown * (1 - 0.4 * fallen);
    for (let i = 0; i < n; i++) {
      for (let j = 0; j < n; j++) {
        const center = [view.start(j) + 0.5, y, view.start(i) + 0.5];
        const chosen = i === i0 && j === j0;
        view.box(center, [half, half, half], [1, 0, 0, 0], colors.s3, { alpha: alpha < 1 ? alpha : 1, outline: chosen ? colors.ink : undefined });
        if (grown === 1) view.number([center[0], y + half, center[2]], products[j * n + i], { color: "#ffffff", lift: 0.7, alpha, part: 0.4 });
      }
    }
  }

  load();
  return {
    frame(dt) {
      steps.tick(dt);
      view.tick(dt);
      if (time < 1) {
        time = Math.min(1, time + dt / 1.1);
        view.dirty = true;
      }
      if (!view.dirty) return;
      view.dirty = false;
      draw();
    },
    redraw: () => (view.dirty = true),
  };
}
