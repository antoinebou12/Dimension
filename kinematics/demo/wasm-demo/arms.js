// The controls of the arm page that depend on the arm that is chosen.

import { drawMatrix } from "../learn/js/matrix.js";
import { connectChoice, start3d } from "../learn/js/view3d.js";
import { readColors } from "../learn/js/view.js";

const at = (id) => document.getElementById(id);
const point = (text) => text.split(",").map(Number);

/** Matrix that a solver works with, and what it says. */
const MATRICES = {
  jacobian: {
    get: (demo) => demo.get_jacobian_snapshot(),
    read: (s) => [s.jacobian, s.cols],
    note: "The Jacobian: one column per joint movement, one row each for x, y and z. A strong color means that this joint moves the hand a lot in that direction.",
  },
  halley: {
    get: (demo) => demo.get_hessian_snapshot(),
    read: (s) => [s.hessian, s.size],
    note: "The matrix JᵀJ: one row and one column per joint movement. A strong color off the diagonal means that two joints do similar work.",
  },
};
MATRICES.hessian = {
  ...MATRICES.halley,
  note: "The Hessian JᵀJ − K·r: one row and one column per joint movement. It adds to JᵀJ how the arm itself bends.",
};

const demo = await start3d(new URL("./pkg/kinematics_wasm.js", import.meta.url).href);
if (demo) {
  const markSolver = connectChoice(at("solver"), (name) => demo.set_ik_solver(name));
  connectChoice(at("chain"), (name) => demo.set_active_chain(name));
  at("hand").addEventListener("change", () => demo.set_end_effector(Number(at("hand").value)));

  at("bvh-file").addEventListener("change", async ({ target }) => {
    const [file] = target.files;
    if (!file) return;
    const loaded = demo.load_bvh_from_bytes?.(new Uint8Array(await file.arrayBuffer()));
    at("bvh-note").textContent = loaded ? `${file.name} is loaded.` : `${file.name} could not be read as BVH.`;
    target.value = "";
  });

  setInterval(() => {
    const solver = demo.get_ik_solver();
    markSolver(solver);

    const [hand, goal] = [point(demo.get_ee_position()), point(demo.get_target_position())];
    const distance = Math.hypot(...hand.map((v, i) => v - goal[i]));
    at("distance").textContent = Number.isFinite(distance) ? distance.toFixed(3) : "–";

    const last = demo.get_armature_node_count() - 1;
    if (at("hand").length !== Math.max(last, 0)) {
      at("hand").replaceChildren(...Array.from({ length: last }, (_, i) => new Option(String(i + 1), String(i + 1))));
    }
    if (document.activeElement !== at("hand")) at("hand").value = String(demo.get_end_effector_index());

    if (at("matrix-panel").open) {
      const matrix = MATRICES[solver];
      at("matrix").hidden = !matrix;
      at("matrix-note").textContent = matrix?.note ?? "This solver moves points or single joints and has no matrix. Choose Jacobian, Halley or Hessian to see one.";
      const snapshot = matrix?.get(demo);
      const [values, columns] = snapshot ? matrix.read(snapshot) : [];
      if (values?.length) {
        readColors();
        drawMatrix(at("matrix"), Float32Array.from(values), Number(columns));
      }
    }
  }, 150);
}
