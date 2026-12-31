// Whether bodies collide. In 3D a body says what it touches, in 2D it has a switch.
import { act, nodeOf, parse, state, studio } from "./bridge.js";
import { toast } from "./toast.js";

export const COLLIDES = "physics.collides";
const isOff = (value) => value === "none" || value === false;

/** The control of an object, or null for things without a body. */
function control(id) {
  try {
    return parse(studio.inspect("physics", id)).sections.flatMap((s) => s.fields).find((f) => f.path === COLLIDES) ?? null;
  } catch {
    return null;
  }
}
/** What is selected, and the bodies below it. */
function chosen() {
  const ids = new Set(state().selection);
  const inside = (n) => { for (let up = n; up; up = nodeOf(up.parent)) if (ids.has(up.id)) return true; return false; };
  return state().tree.filter((n) => n.kind !== "group" && (ids.has(n.id) || ["rigid", "mesh"].includes(n.group)) && inside(n));
}
function firstControl() {
  for (const n of chosen()) {
    const found = control(n.id);
    if (found) return found;
  }
  return null;
}
export const canCollide = () => firstControl() !== null;
export const passes = () => isOff(firstControl()?.value);

/** The same for everything that is selected, as one step of undo. */
export function setCollision(value) {
  const ids = chosen().map((n) => n.id).filter(control);
  if (!ids.length) return toast("Nothing here has a body that could collide", "info");
  return act({ type: "batch", label: isOff(value) ? "Collision off" : "Collision on", commands: ids.map((id) => ({ type: "set", id, path: COLLIDES, value })) });
}
export function toggleCollision() {
  const on = passes();
  setCollision(state().space === "2d" ? on : on ? "all" : "none");
}
