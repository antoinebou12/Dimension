// One time step of the circuit simulator as an activity diagram.

import { activity } from "../uml.js";

export function mount(root) {
  activity(root, {
    title: "One time step",
    boxes: [
      ["old", "Old voltages", { kind: "object" }],
      ["parts", "Replace parts", { note: "by resistors and sources" }],
      ["fill", "Fill the matrix"],
      ["solve", "Solve", { note: "Gaussian elimination" }],
      ["same", "Diodes fit?", { kind: "choice" }],
      ["fresh", "New voltages", { kind: "object", tone: "s3" }],
    ],
    arrows: [["old", "parts"], ["parts", "fill"], ["fill", "solve"], ["solve", "same"], ["same", "parts", "no: better guess"], ["same", "fresh", "yes"]],
  });
  return {};
}
