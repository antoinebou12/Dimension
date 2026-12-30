// One piece on its way between two peers, as a sequence diagram.

import { follow, sequence } from "../uml.js";

export function mount(root) {
  const [a, b, all] = ["a", "b", "all"];
  follow("torrent", sequence(root, {
    title: "One piece",
    who: [[a, "Peer A"], [b, "Peer B", { tone: "s3" }], [all, "Others", { tone: "plain" }]],
    steps: [
      { from: b, to: a, text: "my pieces" },
      { from: a, to: b, text: "interested" },
      { from: b, to: a, text: "unchoke", name: "piece" },
      { from: a, to: a, text: "pick the rarest", name: "piece" },
      { from: a, to: b, text: "request", name: "piece" },
      { from: b, to: a, text: "piece", name: "piece" },
      { group: "if", text: "right hash", steps: [{ from: a, to: all, text: "have", name: "good" }] },
      { group: "else", text: "wrong hash", steps: [{ from: a, to: a, text: "throw away", name: "bad" }] },
    ],
  }));
  return {};
}
