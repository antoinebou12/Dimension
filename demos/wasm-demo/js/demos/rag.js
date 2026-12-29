// Hybrid BM25 + TF-IDF cosine Retrieval-Augmented Generation (RAG) demo.

import { View, colors } from "../view.js";
import { caption, controls, h, readouts, stage } from "../ui.js";

const PRESET_QUERIES = [
  "How does XPBD keep rope stiffness invariant?",
  "How does 2D FFT filter image noise?",
  "Why does UDP avoid head-of-line blocking?",
  "What prevents penetration in Offset Geometric Contact?",
];

export function mount(root, { ragQueryJson }) {
  const top = h("div", { class: "controls" });
  const input = h("input", {
    type: "text",
    value: PRESET_QUERIES[0],
    "aria-label": "RAG question",
    style: "flex: 1 1 260px; padding: 0.45rem 0.65rem; border-radius: 6px; border: 1px solid var(--border); background: var(--card); color: var(--text);",
  });
  const askBtn = h("button", { type: "button" }, "Retrieve & answer");
  top.append(input, askBtn);
  root.append(top);

  const presets = h("div", { class: "example-selector", role: "group", "aria-label": "Sample questions" });
  PRESET_QUERIES.forEach((q, i) => {
    const b = h("button", {
      type: "button",
      onclick: () => {
        input.value = q;
        run();
      },
    }, ["XPBD", "2D FFT", "UDP", "OGC"][i]);
    presets.append(b);
  });
  root.append(presets);

  const bar = controls(root);
  const alpha = bar.slider(
    "BM25 weight (vs TF-IDF cosine)",
    { min: 0, max: 100, step: 5, value: 60, format: (v) => `${v}%` },
    () => run(),
  );
  const topK = bar.slider("Retrieved chunks k", { min: 1, max: 5, value: 3 }, () => run());

  const stats = readouts(root, {
    topScore: "Top hybrid score",
    topSource: "Top source",
    matched: "Matched terms",
  });
  const chartCanvas = stage(root, "Horizontal bar chart comparing BM25, TF-IDF cosine, and hybrid scores across top retrieved chunks.", "wide");
  chartCanvas.style.maxHeight = "155px";
  const chartView = new View(chartCanvas, { flat: true });
  const answerBox = h("div", {
    class: "math-box",
    style: "text-align: left; font-size: 0.94rem; line-height: 1.5; margin-bottom: 0.85rem;",
  });
  const chunksList = h("div", { style: "display: grid; gap: 0.55rem;" });
  const say = caption(root);
  root.append(answerBox, chunksList);

  let lastHits = [];
  function drawChart() {
    chartView.dirty = false;
    const c = chartView.context;
    const w = chartView.width;
    const ht = chartView.height;
    chartView.clear();
    if (!lastHits.length) return;
    const maxBm25 = Math.max(1e-6, ...lastHits.map((it) => it.bm25));
    const padL = 56, padR = 16, padT = 18, padB = 10;
    const pw = w - padL - padR;
    const rowH = Math.max(18, (ht - padT - padB) / lastHits.length);
    c.font = "600 10.5px system-ui, sans-serif";
    c.fillStyle = colors.ink;
    c.fillText("Hybrid (blue) vs BM25 (teal) vs TF-IDF cosine (orange)", padL, 12);
    lastHits.forEach((hit, i) => {
      const y = padT + i * rowH + 4;
      c.fillStyle = colors.ink;
      c.textAlign = "right";
      c.fillText(`[${i + 1}]`, padL - 8, y + 11);
      const bh = Math.max(3, (rowH - 10) / 3);
      c.fillStyle = "#2563eb";
      c.fillRect(padL, y, Math.max(2, hit.score * pw), bh);
      c.fillStyle = "#0d9488";
      c.fillRect(padL, y + bh + 1, Math.max(2, (hit.bm25 / maxBm25) * pw), bh);
      c.fillStyle = "#ea580c";
      c.fillRect(padL, y + (bh + 1) * 2, Math.max(2, hit.tfidf * pw), bh);
    });
    c.textAlign = "left";
  }

  function run() {
    const data = JSON.parse(ragQueryJson(input.value, alpha.value / 100, topK.value));
    answerBox.replaceChildren(
      h("strong", {}, "Grounded answer: "),
      h("span", {}, data.answer),
    );
    chunksList.replaceChildren();
    data.hits.forEach((hit, i) => {
      const barFill = h("div", {
        style: `height: 6px; border-radius: 3px; background: var(--accent0); width: ${Math.max(4, Math.min(100, hit.score * 100))}%;`,
      });
      const card = h(
        "div",
        {
          style: "padding: 0.65rem 0.8rem; border: 1px solid var(--border); border-radius: 8px; background: var(--card);",
        },
        h(
          "div",
          { style: "display: flex; justify-content: space-between; gap: 0.5rem; font-size: 0.82rem; font-weight: 600; margin-bottom: 0.25rem;" },
          h("span", {}, `[${i + 1}] ${hit.title}`),
          h("span", { style: "color: var(--muted);" }, `score ${hit.score.toFixed(2)} (BM25 ${hit.bm25.toFixed(2)}, cos ${hit.tfidf.toFixed(2)})`),
        ),
        h("div", { style: "font-size: 0.88rem; margin-bottom: 0.35rem;" }, hit.text),
        h("div", { style: "height: 6px; border-radius: 3px; background: var(--border); overflow: hidden;" }, barFill),
      );
      chunksList.append(card);
    });

    const first = data.hits[0];
    lastHits = data.hits;
    drawChart();
    stats.set({
      topScore: first ? first.score.toFixed(2) : "0.00",
      topSource: first ? first.title : "none",
      matched: first && first.terms.length ? first.terms.join(", ") : "none",
    });
    say("Shift the slider between pure TF-IDF cosine (0%) and pure BM25 (100%) to see how lexical length saturation re-ranks chunks.");
  }

  askBtn.addEventListener("click", run);
  input.addEventListener("keydown", (e) => {
    if (e.key === "Enter") run();
  });
  run();
  return { redraw: drawChart, frame() { if (chartView.dirty) drawChart(); } };
}
