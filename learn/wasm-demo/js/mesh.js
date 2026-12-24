// Triangle meshes from WebAssembly, ready to draw.

import { h } from "./ui.js";
import { vectors } from "./math.js";

/** Copies a mesh into arrays that `View.mesh` takes, and frees the original. */
export function unpack(mesh) {
  const copy = { points: vectors(mesh.positions), triangles: mesh.indices, volume: mesh.volume, open: mesh.openEdges };
  mesh.free();
  return copy;
}

/** A picture on the left and a panel with numbers on the right. On phones, one below the other. */
export function split(root) {
  const left = h("div");
  const right = h("div", { class: "panel" });
  root.append(h("div", { class: "main-side" }, left, right));
  return { left, right };
}

/** How to look at the duck so that it fills the stage. */
export const DUCK_VIEW = { target: [0, 0.32, 0], fit: [1.75, 1.2], yaw: 0.45, pitch: 0.25 };

/** Whole number with a thin space between the thousands. */
export const count = (n) => String(Math.round(n)).replace(/\B(?=(\d{3})+$)/g, "\u202f");

export const percent = (x) => `${Math.round(100 * x)} %`;
