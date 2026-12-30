// Which messages are there in time? Datagrams against a connection, for each time that a program may wait.

import { caption, controls, readouts } from "../ui.js";
import { lineChart } from "../chart.js";

const COUNT = 5000;
const INTERVAL = 20;
const LIMITS = Array.from({ length: 121 }, (_, i) => 5 * i);

export function mount(root, { UdpRace, udpLosses }) {
  const chart = lineChart(root, { title: "Messages that are there in time", x: "The program waits for at most … ms", y: "Messages in time", format: (v) => `${Math.round(v)}%`, height: 290 });
  const numbers = readouts(root, { udp: "UDP in time", tcp: "TCP in time", better: "Better here" });
  const say = caption(root);
  const bar = controls(root);
  const patience = bar.slider("The program waits for", { min: 0, max: 600, step: 5, value: 150, format: (v) => `${v} ms` }, () => show());
  const loss = bar.slider("Lost on the way", { min: 0, max: 20, value: 5, format: (v) => `${v}%` }, () => run());
  const delay = bar.slider("Time for the way", { min: 10, max: 200, step: 5, value: 60, format: (v) => `${v} ms` }, () => run());

  let shares = { udp: [], tcp: [] };

  function run() {
    const race = new UdpRace(INTERVAL, delay.value, 20, udpLosses(COUNT, loss.value / 100, 4), loss.value / 100, 1);
    const limits = Float64Array.from(LIMITS);
    const percent = (ordered) => Array.from(race.shares(ordered, limits), (share) => 100 * share);
    shares = { udp: percent(false), tcp: percent(true) };
    race.free();
    show();
  }

  function show() {
    const line = (name, color, list) => ({ name, color, points: list.map((share, i) => [LIMITS[i], share]) });
    chart.update({ series: [line("UDP", "s1", shares.udp), line("TCP", "s2", shares.tcp)], marker: patience.value });
    const at = LIMITS.indexOf(patience.value);
    const [udp, tcp] = [shares.udp[at], shares.tcp[at]];
    const same = Math.abs(udp - tcp) < 0.05;
    numbers.set({ udp: `${udp.toFixed(1)}%`, tcp: `${tcp.toFixed(1)}%`, better: same ? "both" : udp > tcp ? "UDP" : "TCP" });
    say(explain(udp, tcp, same));
  }

  function explain(udp, tcp, same) {
    if (udp === 0) return `The way alone takes ${delay.value} ms. If the program only waits ${patience.value} ms, nothing helps.`;
    if (same) return loss.value === 0 ? "Nothing gets lost, so both are equally good, apart from the greeting at the start." : "At this point, both lines meet.";
    if (udp > tcp) return `A lost datagram is gone, but it does not make the others late. TCP brings everything, but ${(100 - tcp).toFixed(0)}% of it is too late for this program.`;
    return "The program has enough time for the second copies and for everything that waited behind them. So it is better to get them all.";
  }

  run();
  return {};
}
