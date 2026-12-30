// Cleaning with wavelets as an activity diagram.

import { activity } from "../uml.js";

export function mount(root) {
  activity(root, {
    title: "Cleaning a sound",
    boxes: [
      ["noisy", "Noisy sound", { kind: "object" }],
      ["split", "Split"],
      ["more", "More levels?", { kind: "choice" }],
      ["limit", "Find the limit"],
      ["shrink", "Shrink details"],
      ["join", "Join"],
      ["clean", "Clean sound", { kind: "object", tone: "s3" }],
    ],
    arrows: [["noisy", "split"], ["split", "more"], ["more", "split", "rough half"], ["more", "limit", "no"], ["limit", "shrink"], ["shrink", "join"], ["join", "clean"]],
  });
  return {};
}
