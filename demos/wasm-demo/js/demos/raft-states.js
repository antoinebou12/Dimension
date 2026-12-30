// The roles of a computer. Those that exist right now in the demo above are lit up.

import { follow, states } from "../uml.js";

export function mount(root) {
  follow("raft", states(root, {
    title: "Roles of a computer",
    boxes: [
      ["start", "", { kind: "start" }],
      ["follower", "Follower", { note: "waits for a leader" }],
      ["candidate", "Candidate", { note: "asks for votes" }],
      ["leader", "Leader", { note: "sends entries" }],
    ],
    arrows: [
      ["start", "follower"], ["follower", "candidate", "clock runs out"], ["candidate", "candidate", "no majority"],
      ["candidate", "leader", "3 of 5 votes"], ["candidate", "follower", "sees a leader"], ["leader", "follower", "newer term"],
    ],
  }));
  return {};
}
