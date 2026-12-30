// How many steps a search needs in networks of different sizes, next to the logarithm.

import { caption, controls, digits, readouts } from "../ui.js";
import { lineChart } from "../chart.js";

/** The network doubles from point to point: 2, 4, 8 and so on, up to 1024 peers. */
const DOUBLINGS = Array.from({ length: 10 }, (_, i) => i + 1);

export function mount(root, { dhtSteps }) {
  const chart = lineChart(root, { title: "Steps until the closest peer is found", x: "How often the network doubles, from one peer", y: "Steps", format: (v) => digits(v), height: 280 });
  const numbers = readouts(root, { peers: "Peers", average: "Steps on average", most: "The longest search", logarithm: "log₂ of the peers" });
  const say = caption(root);
  const bar = controls(root);
  const doublings = bar.slider("Network", { min: 1, max: DOUBLINGS.at(-1), value: 10, format: (v) => `${2 ** v} peers` }, () => show());
  const size = bar.slider("Peers in each bucket", { min: 2, max: 5, value: 2 }, () => {
    if (!known.has(size.value)) known.set(size.value, []);
    show();
  });

  /** Measured average and longest search by bucket size. Each frame adds one network. */
  const known = new Map([[2, []]]);
  const points = () => known.get(size.value);

  function show() {
    const list = points();
    const line = (name, color, i) => ({ name, color, points: list.map((point, j) => [DOUBLINGS[j], point[i]]) });
    chart.update({
      series: [{ name: "log₂ of the peers", points: DOUBLINGS.map((d) => [d, d]), quiet: true }, line("Longest", "s2", 1), line("Average", "s1", 0)],
      marker: doublings.value,
    });
    const point = list[doublings.value - 1];
    numbers.set({ peers: 2 ** doublings.value, average: point ? digits(point[0]) : "…", most: point ? point[1] : "…", logarithm: doublings.value });
    if (point) say(`In a network with ${2 ** doublings.value} peers, a search needs ${digits(point[0])} steps on average. That is less than the logarithm, because one of the ${size.value} peers in a bucket mostly shares some more bits by luck.`);
    else say("The computer builds the networks and searches in them …");
  }

  show();
  return {
    frame() {
      const list = points();
      if (list.length === DOUBLINGS.length) return;
      list.push(Array.from(dhtSteps(2 ** DOUBLINGS[list.length], size.value, 200, 9)));
      show();
    },
  };
}
