// The phases of the sender, with the present one of the demo above lit up.

import { follow, states } from "../uml.js";

export function mount(root) {
  follow("tcp", states(root, {
    title: "Phases of the sender",
    boxes: [
      ["start", "", { kind: "start" }],
      ["slow", "Slow start", { note: "+1 for each answer" }],
      ["avoid", "Congestion avoidance", { note: "+1 for each round trip" }],
      ["recover", "Fast recovery", { note: "send the lost one again" }],
    ],
    arrows: [
      ["start", "slow"], ["slow", "avoid", "half reached"], ["avoid", "recover", "3 equal answers"],
      ["slow", "recover", "3 equal answers"], ["recover", "avoid", "filled"], ["avoid", "slow", "timeout"], ["recover", "slow", "timeout"],
    ],
  }));
  return {};
}
