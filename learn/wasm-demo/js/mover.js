// Moving the corners or points of a picture: with the pointer in the picture, and with sliders in a
// panel below it, which also work with the keyboard.

import { h, controls } from "./ui.js";
import { draggable } from "./view.js";

/** Like `draggable`, but a finger on a handle moves the handle and not the page. */
export function draggableByTouch(view, handles) {
  draggable(view, handles);
  view.canvas.addEventListener("touchstart", (e) => view.busy && e.preventDefault(), { passive: false });
}

/**
 * A panel with one slider that picks a point, and one for each of its coordinates.
 *
 * `count()` is the number of points, `get(i)` returns the coordinates of one and `move(i, place)`
 * changes them. `onPick(i)` runs when another point is picked.
 */
export function mover(root, { title, name, axes, low, high, count, get, move, onPick }) {
  const box = h("details", { class: "panel" }, h("summary", {}, title));
  root.append(box);
  const row = controls(box);
  const format = (v) => v.toFixed(2).replace("-", "−");
  let most = 1;
  const which = row.slider(name, { min: 1, max: most, value: 1, format: (v) => `${v} of ${most}` }, () => {
    show();
    onPick?.(which.value - 1);
  });
  const sliders = axes.map((axis) =>
    row.slider(axis, { min: low, max: high, step: 0.01, value: 0, format }, () => move(which.value - 1, sliders.map((s) => s.value))));
  const show = () => get(which.value - 1).forEach((v, k) => (sliders[k].value = v));
  return {
    /** Call when points have moved, or when there are more or fewer. */
    update(point = which.value - 1) {
      which.input.max = most = count();
      which.value = Math.min(most, point + 1);
      show();
    },
    get point() {
      return which.value - 1;
    },
  };
}
