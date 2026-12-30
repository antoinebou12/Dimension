// The way of the text through the model as an activity diagram.

import { activity } from "../uml.js";

export function mount(root) {
  activity(root, {
    title: "One new letter",
    boxes: [
      ["text", "Text so far", { kind: "object" }],
      ["table", "Look up vectors"],
      ["attention", "Attention", { note: "letters look around" }],
      ["alone", "Each letter alone", { note: "48 to 192 to 48" }],
      ["more", "2 blocks done?", { kind: "choice" }],
      ["scores", "39 scores"],
      ["softmax", "Softmax"],
      ["draw", "Draw a letter", { tone: "s3" }],
    ],
    arrows: [["text", "table"], ["table", "attention"], ["attention", "alone"], ["alone", "more"], ["more", "attention", "no"], ["more", "scores", "yes"], ["scores", "softmax"], ["softmax", "draw"], ["draw", "text", "add it"]],
  });
  return {};
}
