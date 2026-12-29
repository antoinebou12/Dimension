// One guess as an activity diagram.

import { activity } from "../uml.js";

export function mount(root) {
  activity(root, {
    title: "One guess",
    boxes: [
      ["start", "", { kind: "start" }],
      ["minus", "Subtract averages"],
      ["alike", "Compare"],
      ["any", "Anyone alike?", { kind: "choice" }],
      ["best", "Keep the closest"],
      ["mean", "Weighted mean"],
      ["add", "Add own average"],
      ["own", "Own average"],
      ["guess", "Guess", { kind: "object" }],
    ],
    arrows: [
      ["start", "minus"], ["minus", "alike"], ["alike", "any"], ["any", "best", "yes"], ["any", "own", "no"],
      ["best", "mean"], ["mean", "add"], ["add", "guess"], ["own", "guess"],
    ],
  });
  return {};
}
