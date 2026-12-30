// The way of one entry until it is committed, as a sequence diagram.

import { sequence } from "../uml.js";

export function mount(root) {
  const [user, leader, others] = ["user", "leader", "others"];
  sequence(root, {
    title: "One new entry",
    who: [[user, "User", { tone: "plain" }], [leader, "Leader"], [others, "4 followers", { tone: "s3" }]],
    steps: [
      { from: user, to: leader, text: "value 7" },
      { from: leader, to: leader, text: "add to log" },
      { from: leader, to: others, text: "new entry" },
      { from: others, to: leader, text: "added", reply: true },
      { note: leader, text: "3 of 5 have it: commit" },
      { from: leader, to: others, text: "7 is committed" },
    ],
  });
  return {};
}
