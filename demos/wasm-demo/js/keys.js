// Arrow keys and letters that are held down, and buttons with icons that do the same.

import { add } from "./math.js";
import { h } from "./ui.js";
import { icon } from "./icons.js";

/**
 * Keys that are held down while the canvas has the focus. `held("left")` tells about the arrow and the
 * letter, and `side("left", "right")` is −1, 0 or 1.
 */
export function keys(canvas) {
  const names = {
    ArrowLeft: "left", KeyA: "left", ArrowRight: "right", KeyD: "right", ArrowUp: "up", KeyW: "up",
    ArrowDown: "down", KeyS: "down", Space: "space",
  };
  const down = new Set();
  let used = false;
  canvas.tabIndex = 0;
  canvas.addEventListener("keydown", (e) => {
    const name = names[e.code];
    if (!name || e.ctrlKey || e.metaKey || e.altKey) return;
    e.preventDefault();
    e.stopImmediatePropagation();
    down.add(name);
    used = true;
  }, { capture: true });
  canvas.addEventListener("keyup", (e) => down.delete(names[e.code]));
  canvas.addEventListener("blur", () => down.clear());
  return {
    press: (name, on) => (on ? (down.add(name), (used = true)) : down.delete(name)),
    held: (name) => down.has(name),
    side: (minus, plus) => Number(down.has(plus)) - Number(down.has(minus)),
    /** Whether the user has taken over. */
    get used() {
      return used;
    },
    release() {
      used = false;
      down.clear();
    },
  };
}

/** Round buttons in the corner of a picture for `keys`. `buttons` has the name of a key and its words. */
export function pad(canvas, held, buttons) {
  const box = h("div", { class: "pad" });
  for (const [name, [picture, words]] of Object.entries(buttons)) {
    const press = (on) => (e) => {
      e.preventDefault();
      held.press(name, on);
    };
    const button = h("button", { type: "button", class: name, title: words, "aria-label": words, onpointerdown: press(true) }, icon(picture));
    for (const end of ["pointerup", "pointerleave", "pointercancel"]) button.addEventListener(end, press(false));
    box.append(button);
  }
  const frame = h("div", { class: "with-pad" });
  canvas.replaceWith(frame);
  frame.append(canvas, box);
}

/** The direction of a wish on the ground as the camera sees it: x to the right and y away from it. */
export function onGround(view, x, y) {
  const [right, ahead] = [[Math.cos(view.yaw), 0, -Math.sin(view.yaw)], [-Math.sin(view.yaw), 0, -Math.cos(view.yaw)]];
  const way = add(right.map((v) => v * x), ahead.map((v) => v * y));
  const size = Math.hypot(...way);
  return size > 1 ? way.map((v) => v / size) : way;
}
