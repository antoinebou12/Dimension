// GJK and EPA as one activity diagram that follows the player above.

import { activity, follow } from "../uml.js";

export function mount(root) {
  follow("gjk", activity(root, {
    title: "GJK, then EPA",
    boxes: [
      ["first", "First corner"],
      ["near", "Closest point"],
      ["inside", "Origin inside?", { kind: "choice" }],
      ["corner", "Farthest corner"],
      ["closer", "Closer?", { kind: "choice" }],
      ["gap", "Distance", { kind: "object", tone: "s3" }],
      ["side", "Closest side", { note: "EPA" }],
      ["out", "Can it move out?", { kind: "choice" }],
      ["depth", "Depth", { kind: "object", tone: "s3" }],
      ["push", "Push it out", { note: "EPA" }],
    ],
    arrows: [
      ["first", "near"], ["near", "inside"], ["inside", "corner", "no"], ["corner", "closer"], ["closer", "near", "yes"], ["closer", "gap", "no"],
      ["inside", "side", "yes"], ["side", "out"], ["out", "depth", "no"], ["out", "push", "yes"], ["push", "side"],
    ],
  }));
  return {};
}
