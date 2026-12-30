// How often each search finds the answer: twelve questions with known answers.

import { lineChart } from "../chart.js";
import { controls, h, readouts } from "../ui.js";
import { HUT, KNOWN } from "../rag-texts.js";

const RRF = 60;
const KINDS = [["words", "Words", "s1"], ["letters", "Letters", "s2"], ["ranks", "Both", "s3"]];
const SIZES = Array.from({ length: 15 }, (_, i) => 10 + 5 * i);

export function mount(root, { RagTool }) {
  const bar = controls(root);
  const size = bar.slider("Words in a chunk", { min: 10, max: 80, step: 5, value: 35 }, () => update());
  const share = bar.slider("Shared with the next chunk", { min: 0, max: 50, step: 10, value: 30, format: (v) => `${v}%` }, () => update());
  const top = bar.slider("Chunks in the prompt", { min: 1, max: 5, value: 1 }, () => update());
  const numbers = readouts(root, Object.fromEntries(KINDS.map(([kind, name]) => [kind, name])));
  const split = h("div", { class: "main-side" });
  root.append(split);
  const [left, right] = [h("div", { class: "scroll-x" }), h("div")];
  split.append(left, right);
  const chart = lineChart(right, { title: "Questions with their answer in the prompt, out of 12", x: "Words in a chunk", y: "Questions" });
  const table = h("table", { class: "compare" });
  left.append(table);

  /** Place of the answer in each ranking for each question. 0 means that it was not found. */
  function places(words) {
    const tool = new RagTool(HUT, words, Math.round((words * share.value) / 100));
    const all = KNOWN.map(([question, phrase]) => KINDS.map(([kind]) => tool.placeOf(question, phrase, kind, RRF)));
    tool.free();
    return all;
  }

  const good = (place) => place > 0 && place <= top.value;

  function update() {
    const now = places(size.value);
    const counts = KINDS.map((_, k) => now.filter((row) => good(row[k])).length);
    numbers.set(Object.fromEntries(KINDS.map(([kind], k) => [kind, `${counts[k]} of ${KNOWN.length}`])));
    table.replaceChildren(
      h("thead", {}, h("tr", {}, h("th", { style: "white-space: normal" }, "Place of the answer"), ...["Words", "Letters", "Both"].map((name) => h("th", {}, name)))),
      h("tbody", {}, ...KNOWN.map(([question], i) => h("tr", {}, h("th", { style: "white-space: normal" }, question),
        ...now[i].map((place) => h("td", { style: `color: var(--${good(place) ? "good" : "bad"}); font-weight: 600` }, place || "–"))))));
    const lines = SIZES.map((words) => [words, places(words)]);
    chart.update({
      marker: size.value,
      series: KINDS.map(([, name, color], k) => ({ name, color, points: lines.map(([words, rows]) => [words, rows.filter((row) => good(row[k])).length]) })),
    });
  }

  update();
  return {};
}
