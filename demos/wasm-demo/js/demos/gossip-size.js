// How many rounds gossip needs in networks of different sizes, measured and by theory.

import { caption, controls, digits, readouts } from "../ui.js";
import { lineChart } from "../chart.js";

/** The network doubles from point to point: 2, 4, 8 and so on, up to 8192 peers. */
const DOUBLINGS = Array.from({ length: 13 }, (_, i) => i + 1);

export function mount(root, { gossipRounds, gossipTheory }) {
  const chart = lineChart(root, { title: "Rounds until everybody knows it", x: "How often the network doubles, from one peer", y: "Rounds", format: (v) => digits(v), height: 280 });
  const numbers = readouts(root, { peers: "Peers", rounds: "Rounds, measured", more: "One doubling adds" });
  const say = caption(root);
  const bar = controls(root);
  const doublings = bar.slider("Network", { min: 1, max: DOUBLINGS.at(-1), value: 10, format: (v) => `${2 ** v} peers` }, () => show());
  const fanout = bar.slider("Each one tells", { min: 1, max: 5, value: 2, format: (v) => `${v} per round` }, () => measure());

  /** Measured rounds by fanout. Large networks need fewer runs for a steady average. */
  const known = new Map();
  let points = [];

  function measure() {
    const f = fanout.value;
    if (!known.has(f)) known.set(f, DOUBLINGS.map((d) => [d, gossipRounds(2 ** d, f, d > 9 ? 8 : 40, 1)]));
    points = known.get(f);
    show();
  }

  function show() {
    const theory = DOUBLINGS.map((d) => [d, gossipTheory(2 ** d, fanout.value)]);
    chart.update({ series: [{ name: "Theory", points: theory, quiet: true }, { name: "Measured", color: "s1", points }], marker: doublings.value });
    const rounds = points[doublings.value - 1][1];
    const slope = gossipTheory(2, fanout.value);
    numbers.set({ peers: 2 ** doublings.value, rounds: digits(rounds), more: `${slope.toFixed(1)} rounds` });
    say(`${2 ** doublings.value} peers need about ${digits(rounds)} rounds. Twice as many peers only need about ${slope.toFixed(1)} rounds more, no matter how large the network is.`);
  }

  measure();
  return {};
}
