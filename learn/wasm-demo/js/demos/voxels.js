// A duck as voxels: first its surface, then a flood from outside finds what is hollow.

import { View, colors, fade } from "../view.js";
import { caption, controls, legend, player, readouts, stage } from "../ui.js";
import { DUCK_VIEW, count, percent, split, unpack } from "../mesh.js";

const SIDES = [
  [0, 1, [1, 2]], [0, -1, [2, 1]],
  [1, 1, [2, 0]], [1, -1, [0, 2]],
  [2, 1, [0, 1]], [2, -1, [1, 0]],
];

export function mount(root, { duck, floodSteps }) {
  const { left, right } = split(root);
  const view = new View(stage(left, "A duck made of small cubes, cut open"), { ...DUCK_VIEW, fit: [1.9, 1.5], yaw: 0.6, pitch: 0.35 });
  legend(left, [["shape", "Touches the surface"], ["s1", "Reached by the flood"], ["s3", "Inside"]]);
  const steps = player(left, { label: "Step", interval: 0.35, onChange: () => show() });
  const say = caption(left);
  const bar = controls(right);
  const cells = bar.slider("Voxels along the duck", { min: 8, max: 40, value: 24 }, () => build());
  const open = bar.slider("Cut open", { min: 0, max: 100, value: 50, format: (v) => `${v} %` }, () => (dirty = true));
  const numbers = readouts(right, { grid: "Grid", solid: "Solid voxels", volume: "Volume of the voxels" });

  const model = duck(48);
  const smooth = unpack(model.moved([0, 0, 0]));
  let grid = null;
  let dirty = true;

  function build() {
    const shell = model.voxels(cells.value);
    const filled = shell.filled();
    const flood = floodSteps(shell);
    const last = flood.reduce((m, s) => (s < 65535 ? Math.max(m, s) : m), 0);
    grid = { size: shell.size, min: shell.min, cell: shell.cellSize, shell: shell.cells(), filled: filled.cells(), flood, last };
    shell.free();
    filled.free();
    steps.setMax(last + 2);
  }

  function show() {
    const i = steps.step;
    const cells = i > grid.last + 1 ? grid.filled : grid.shell;
    const solid = i ? cells.reduce((s, c) => s + c, 0) : 0;
    numbers.set({
      grid: [...grid.size].join(" × "),
      solid: i ? count(solid) : "–",
      volume: i ? `${percent((solid * grid.cell ** 3) / smooth.volume)} of the duck` : "–",
    });
    if (i === 0) say("The start: only triangles. Nothing says yet what is inside.");
    else if (i === 1) say("Every voxel that a triangle passes through becomes solid. The duck is still hollow.");
    else if (i <= grid.last + 1) say(`The flood starts at the border of the grid and spreads to empty neighbors, step ${i - 1} of ${grid.last}. The surface stops it.`);
    else say("Whatever the flood did not reach must be inside. The solid is larger than the duck, because a voxel counts in full even if only a corner of it is touched.");
    dirty = true;
  }

  function draw() {
    const i = steps.step;
    const { size: [nx, ny, nz], min, cell, shell, filled, flood, last } = grid;
    // Everything in front of this layer is left out, so that you can look inside.
    const layer = Math.max(0, Math.round((nz - 1) * (1 - open.value / 100)));
    view.clear();
    if (i === 0) {
      const middle = min[2] + (layer + 1) * cell;
      view.mesh(smooth.points, smooth.triangles, colors.shape, {
        edges: false,
        colorOf: (t) => (smooth.points[smooth.triangles[3 * t]][2] < middle ? colors.shape : null),
      });
      view.flush();
      return;
    }
    const done = i > last + 1;
    const solid = done ? filled : shell;
    const at = (p) => p[0] + nx * (p[1] + ny * p[2]);
    const size = [nx, ny, nz];
    const shown = (p) => p.every((v, k) => v >= 0 && v < size[k]) && p[2] <= layer && solid[at(p)];
    const square = (p, axis, sign, [u, v]) => {
      const center = p.map((c, k) => min[k] + (c + 0.5) * cell);
      center[axis] += (sign * cell) / 2;
      return [[-1, -1], [1, -1], [1, 1], [-1, 1]].map(([a, b]) => {
        const q = [...center];
        q[u] += (a * cell) / 2;
        q[v] += (b * cell) / 2;
        return q;
      });
    };
    for (let z = 0; z <= layer; z++) {
      for (let y = 0; y < ny; y++) {
        for (let x = 0; x < nx; x++) {
          const p = [x, y, z];
          const index = at(p);
          if (solid[index]) {
            const color = shell[index] ? colors.shape : colors.s3;
            for (const [axis, sign, plane] of SIDES) {
              const next = [...p];
              next[axis] += sign;
              if (shown(next)) continue;
              const normal = [0, 0, 0];
              normal[axis] = sign;
              const fill = view.shade(color, normal);
              view.polygon(square(p, axis, sign, plane), { fill, stroke: view.shade(colors["ink-2"], normal), width: 0.5, cull: true });
            }
          } else if (!done && z === layer && flood[index] < i) {
            view.polygon(square(p, 2, 1, [0, 1]), { fill: fade(colors.s1, flood[index] === i - 1 ? 0.75 : 0.35), lift: -0.5 * cell });
          }
        }
      }
    }
    view.flush();
  }

  build();
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      steps.tick(dt);
      if (dirty || view.dirty) draw();
      dirty = view.dirty = false;
    },
  };
}
