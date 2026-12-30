// One lost segment as a sequence diagram.

import { sequence } from "../uml.js";

export function mount(root) {
  const [a, b] = ["sender", "receiver"];
  sequence(root, {
    title: "One lost segment",
    who: [[a, "Sender"], [b, "Receiver", { tone: "s3" }]],
    steps: [
      { from: a, to: b, text: "segment 4" },
      { from: b, to: a, text: "5 is missing", reply: true },
      { from: a, to: b, text: "segment 5", lost: true },
      { group: "loop", text: "segments 6, 7, 8", steps: [
        { from: a, to: b, text: "next segment" },
        { from: b, to: a, text: "5 is missing", reply: true },
      ] },
      { note: a, text: "3 equal answers: half the window" },
      { from: a, to: b, text: "segment 5 again" },
      { from: b, to: a, text: "9 is missing", reply: true },
    ],
  });
  return {};
}
