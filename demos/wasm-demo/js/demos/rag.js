// One question on its way through RAG: chunks, two indexes, two rankings, one prompt, and quotes.

import { View, colors, fade } from "../view.js";
import { caption, choice, controls, h, player, readouts, stage } from "../ui.js";
import { WORD_COLORS, examples, fixed, textField, tone, write } from "../language.js";
import { activity } from "../uml.js";
import { HUT, QUESTIONS } from "../rag-texts.js";

/** The parts of the diagram that run in each step of the player. */
const STEPS = [["documents"], ["cut"], ["index"], ["question"], ["words", "letters"], ["merge"], ["prompt"], ["answer"]];
const [DOCUMENTS, CUT, INDEX, QUESTION, RANK, MERGE, PROMPT, ANSWER] = STEPS.keys();
const RRF = 60;

export function mount(root, { RagTool, lettersOf, wordsAndGaps }) {
  const field = textField(root, "Your question", QUESTIONS[0], () => ask(), { max: 120 });
  examples(root, QUESTIONS, (text) => {
    field.value = text;
    ask();
  });
  const steps = player(root, { label: "Step", interval: 3.2, onChange: () => show() });
  const say = caption(root);
  const diagram = activity(root, {
    boxes: [
      ["documents", "Documents", { kind: "object" }],
      ["cut", "Cut into chunks", { tone: "s3" }],
      ["index", "Build two indexes", { tone: "s3" }],
      ["question", "Question", { kind: "object", tone: "s1" }],
      ["both", "", { kind: "bar" }],
      ["words", "Find equal words", { note: "BM25" }],
      ["letters", "Find similar letters", { note: "TF-IDF, cosine" }],
      ["merge", "Merge the rankings"],
      ["prompt", "Write the prompt"],
      ["answer", "Answer with sources"],
    ],
    arrows: [
      ["documents", "cut"], ["cut", "index"], ["index", "both"], ["question", "both"],
      ["both", "words"], ["both", "letters"], ["words", "merge"], ["letters", "merge"],
      ["merge", "prompt"], ["prompt", "answer"],
    ],
    onPick: (name) => {
      const step = STEPS.findIndex((parts) => parts.includes(name));
      if (step >= 0) steps.go(step);
    },
  });
  const canvas = stage(root, "All documents as rows with one small box for each word. Bars below show the chunks with their numbers");
  const view = new View(canvas, { flat: true });
  const merging = choice(root, "How to merge", [["ranks", "Merge by place (RRF)"], ["scores", "Merge by points"]], "ranks", () => ask());
  const bar = controls(root);
  const size = bar.slider("Words in a chunk", { min: 10, max: 80, step: 5, value: 35 }, () => build());
  const overlap = bar.slider("Words that two chunks share", { min: 0, max: 40, value: 10 }, () => build());
  const count = bar.slider("Chunks in the prompt", { min: 1, max: 5, value: 3 }, () => ask());
  const weight = bar.slider("Weight of equal words", { min: 0, max: 100, step: 5, value: 60, format: (v) => `${v}%` }, () => ask());
  const numbers = readouts(root, { chunks: "Chunks", first: "Best chunk is from", similar: "Best sentence, similarity" });
  const panel = h("div");
  root.append(panel);
  const own = h("details", { class: "panel" }, h("summary", {}, "Use your own documents"));
  root.append(own);
  const source = textField(own, "Text. A line that starts with # is the title of the next document", HUT, () => build(), { lines: 12, max: 6000 });

  let tool = null;
  let documents = [];
  let chunks = [];
  // What the current question found.
  let words = [];
  let found = { words: [], letters: [], merged: [] };
  let sources = [];
  let quotes = [];
  let chosen = 0;
  let dirty = true;

  const pairs = (flat) => Array.from({ length: flat.length / 2 }, (_, i) => ({ chunk: flat[2 * i], score: flat[2 * i + 1] }));
  const colorOf = (i) => WORD_COLORS[i % WORD_COLORS.length];
  const titleOf = (chunk) => documents[chunks[chunk].document].title;

  function build() {
    // More than half of a chunk would put three chunks on top of each other.
    const most = Math.floor(size.value / 2);
    overlap.input.max = most;
    overlap.value = Math.min(overlap.value, most);
    tool?.free();
    tool = new RagTool(source.value, size.value, overlap.value);
    const texts = tool.documents();
    documents = Array.from({ length: texts.length / 2 }, (_, i) => ({ title: texts[2 * i], pieces: wordsAndGaps(texts[2 * i + 1]) }));
    const flat = tool.chunks();
    chunks = Array.from({ length: flat.length / 3 }, (_, i) => ({ document: flat[3 * i], start: flat[3 * i + 1], end: flat[3 * i + 2] }));
    layout();
    ask();
  }

  function ask() {
    const question = field.value;
    const kind = merging.value;
    words = tool.questionWords(question);
    found = {
      words: pairs(tool.ranking(question, "words", 0)),
      letters: pairs(tool.ranking(question, "letters", 0)),
      merged: pairs(tool.ranking(question, kind, kind === "ranks" ? RRF : weight.value / 100)),
    };
    sources = found.merged.slice(0, count.value).map((hit) => hit.chunk);
    const flat = tool.quotes(question, sources, 2);
    quotes = Array.from({ length: flat.length / 5 }, (_, i) => {
      const [place, document, start, end, similarity] = flat.slice(5 * i, 5 * i + 5);
      return { place, document, start, end, similarity };
    });
    // A second sentence helps only if it fits nearly as well as the first one.
    quotes = quotes.filter((quote) => quote.similarity > 0.7 * quotes[0].similarity);
    chosen = found.merged[0]?.chunk ?? 0;
    weight.input.disabled = kind === "ranks";
    numbers.set({
      chunks: chunks.length,
      first: found.merged.length ? titleOf(found.merged[0].chunk) : "nothing found",
      similar: quotes.length ? fixed(quotes[0].similarity) : "–",
    });
    show();
  }

  /** The words `start` to `end` of a document as nodes, with `paint(i)` for the color of a word. */
  function passage(document, start, end, paint) {
    const { pieces } = documents[document];
    const nodes = [];
    for (let i = start; i < end; i++) {
      const color = paint(i, pieces[2 * i + 1].toLowerCase());
      nodes.push(color ? h("mark", { style: `background: var(--${color})` }, pieces[2 * i + 1]) : pieces[2 * i + 1]);
      nodes.push(i < end - 1 ? pieces[2 * i + 2] : pieces[2 * i + 2].trimEnd());
    }
    return nodes;
  }

  const wordColor = (_, word) => (words.includes(word) ? colorOf(words.indexOf(word)) : null);
  const card = (title, ...text) => h("div", {}, h("h3", {}, title), h("p", {}, ...text));
  const heading = (text) => h("h3", {}, text);
  const note = (text) => h("p", { class: "note" }, text);
  const none = () => h("div", { class: "opened" }, "No chunk has any of these words, or words with similar letters. So there is nothing to put into the prompt.");

  /** One panel for each step of the player. */
  const PANELS = {
    [DOCUMENTS]: () => [
      h("div", { class: "blocks" }, ...documents.map(({ title, pieces }, d) => card(title, ...passage(d, 0, (pieces.length - 1) / 2, () => null)))),
    ],
    [CUT]: () => {
      // Three chunks of one document, with the words that they share.
      const { document } = chunks[chosen] ?? { document: 0 };
      const mine = chunks.map((chunk, i) => ({ ...chunk, i })).filter((chunk) => chunk.document === document);
      const shared = (i, at) => mine.some((other) => other.i !== i && at >= other.start && at < other.end);
      return [
        heading(`The chunks of “${documents[document].title}”`),
        h("div", { class: "blocks" }, ...mine.map(({ i, start, end }) => card(`Chunk ${i + 1}`, ...passage(document, start, end, (at) => (shared(i, at) ? "s2" : null))))),
        note("Orange words are in two chunks. A sentence at a cut is then still whole in one of them, if it is not longer than the shared part."),
      ];
    },
    [INDEX]: () => {
      const known = words.length ? words : ["water", "bus"];
      const rows = known.map((word) => h("tr", {}, h("td", {}, word), h("td", {}, list(tool.list(word)))));
      const [word] = known;
      const near = closest(word);
      return [h("div", { class: "pair" },
        h("div", {}, heading("Words: which chunks have them?"),
          h("table", { class: "rows" }, h("thead", {}, h("tr", {}, h("th", {}, "Word"), h("th", {}, "Chunks"))), h("tbody", {}, ...rows)),
          note("Like the index at the end of a book. It only knows exactly the same word.")),
        h("div", {}, heading("Letters: which words are alike?"),
          letters(word, near), letters(near, word),
          note("Each word is cut into groups of three letters. The mark ␣ is its start or its end. Two forms of one word share many groups.")))];
    },
    [QUESTION]: () => {
      const pieces = wordsAndGaps(field.value).map((piece, i) => {
        if (i % 2 === 0) return piece;
        const place = words.indexOf(piece.toLowerCase());
        return place < 0 ? h("span", { style: "color: var(--muted)" }, piece) : h("mark", { style: `background: var(--${colorOf(place)})` }, piece);
      });
      return [
        h("div", { class: "opened" }, ...pieces),
        note(words.length
          ? "The gray words are in nearly every text, so the search leaves them out. The picture shows where the other words stand."
          : "All words of this question are common ones, so there is nothing to look for."),
      ];
    },
    [RANK]: () => {
      if (!found.merged.length) return [none()];
      return [
        h("div", { class: "pair" },
          h("div", {}, heading("By equal words"), ranking(found.words, (part) => part.rarity * part.weight)),
          h("div", {}, heading("By similar letters"), ranking(found.letters, (part) => part.share))),
        parts(),
      ];
    },
    [MERGE]: () => (found.merged.length ? [mergeTable()] : [none()]),
    [PROMPT]: () => [
      h("p", { class: "written", "data-value": "prompt" }, tool.prompt(field.value, Uint32Array.from(sources))),
      note("This whole text would go to the language model. It has the question, and the passages where the answer should be."),
    ],
    [ANSWER]: () => [
      h("div", { class: "opened", "data-value": "answer" }, ...(quotes.length
        ? quotes.flatMap(({ document, start, end, place }) => [...passage(document, start, end, wordColor), h("b", {}, ` [${place + 1}] `)])
        : ["The documents do not say anything about this."])),
      ...(quotes.length ? [h("ol", { class: "sources" }, ...sources.map((chunk) => h("li", {}, `${titleOf(chunk)}, chunk ${chunk + 1}`)))] : []),
      note("There is no language model on this page. It repeats the sentence of the sources that is most like the question. A real system sends the prompt to a model, which writes a new sentence."),
    ],
  };

  const list = (numbers) => (numbers.length ? [...numbers].map((n) => n + 1).join(", ") : "none");

  /** The word of the documents that shares most letters with another word, but is not the same. */
  function closest(word) {
    const mine = new Set(lettersOf(word));
    let best = ["", 0];
    for (const { pieces } of documents) {
      for (let i = 1; i < pieces.length; i += 2) {
        const other = pieces[i].toLowerCase();
        if (other === word) continue;
        const groups = lettersOf(other);
        const share = groups.filter((group) => mine.has(group)).length / Math.max(groups.length, mine.size);
        if (share > best[1]) best = [other, share];
      }
    }
    return best[0] || word;
  }

  function letters(word, other) {
    const same = new Set(lettersOf(other));
    return h("p", {}, h("b", {}, word), ": ", h("span", { class: "bit-row wrap" }, ...lettersOf(word).map((group) =>
      h("b", { style: `background: var(--${same.has(group) ? "s3" : "muted"})` }, group.replaceAll(" ", "␣")))));
  }

  const explain = (chunk) => {
    const flat = tool.explain(field.value, chunk);
    return words.map((word, w) => ({ word, count: flat[4 * w], rarity: flat[4 * w + 1], weight: flat[4 * w + 2], share: flat[4 * w + 3] }));
  };

  /** The best chunks of one ranking. The bars have a piece for each word of the question. */
  function ranking(hits, value) {
    if (!hits.length) return h("p", {}, "This search finds nothing.");
    const best = hits[0].score;
    return h("ol", { class: "hits" }, ...hits.slice(0, 5).map(({ chunk, score }) => {
      const pieces = explain(chunk).map((part, w) =>
        h("i", { title: `${part.word}: ${fixed(value(part))}`, style: `width: ${(100 * value(part)) / best}%; background: var(--${colorOf(w)})` }));
      return h("li", {}, h("button", { type: "button", "aria-current": chunk === chosen ? "true" : null, onclick: () => ((chosen = chunk), show()) },
        h("span", { class: "hit-name" }, `Chunk ${chunk + 1}, ${titleOf(chunk)}`), h("span", { class: "hit-score" }, fixed(score)), h("span", { class: "hit-bar" }, ...pieces)));
    }));
  }

  /** The chosen chunk with the points of each word. */
  function parts() {
    const { document, start, end } = chunks[chosen];
    const all = explain(chosen);
    const row = ({ word, count: copies, rarity, weight: worth, share }, w) => h("tr", {},
      h("th", {}, h("i", { class: "key", style: `background: var(--${colorOf(w)})` }), word),
      h("td", {}, copies), h("td", { style: "white-space: normal" }, `${fixed(rarity)} × ${fixed(worth)} = ${fixed(rarity * worth)}`), h("td", {}, fixed(share)));
    const sum = (value) => fixed(all.reduce((total, part) => total + value(part), 0));
    return h("div", {},
      h("div", { class: "opened" }, h("b", {}, `Chunk ${chosen + 1}: `), ...passage(document, start, end, wordColor)),
      h("div", { class: "scroll-x" }, h("table", { class: "compare" },
        h("thead", {}, h("tr", {}, ...["Word", "Count", "BM25: rarity × weight", "Cosine"].map((name) => h("th", { style: "white-space: normal" }, name)))),
        h("tbody", {}, ...all.map(row),
          h("tr", { "aria-current": "true" }, h("th", {}, "Sum"), h("td", {}, ""), h("td", {}, sum((p) => p.rarity * p.weight)), h("td", {}, sum((p) => p.share)))))));
  }

  function mergeTable() {
    const place = (hits, chunk) => hits.findIndex((hit) => hit.chunk === chunk) + 1;
    const byPlace = merging.value === "ranks";
    const share = weight.value / 100;
    const term = (hits, chunk, part) => {
      const at = place(hits, chunk);
      if (!at) return "0";
      return byPlace ? `1/(${RRF} + ${at})` : `${fixed(part)} · ${fixed(hits[at - 1].score / hits[0].score)}`;
    };
    const rows = found.merged.slice(0, 7).map(({ chunk, score }, i) => h("tr", { "aria-current": i < sources.length ? "true" : null },
      h("th", { style: "white-space: normal" }, `Chunk ${chunk + 1}, ${titleOf(chunk)}`),
      h("td", {}, place(found.words, chunk) || "–"), h("td", {}, place(found.letters, chunk) || "–"),
      h("td", { style: "white-space: normal" }, `${term(found.words, chunk, share)} + ${term(found.letters, chunk, 1 - share)} = ${fixed(score, byPlace ? 4 : 2)}`)));
    return h("div", {},
      h("div", { class: "scroll-x" }, h("table", { class: "compare" },
        h("thead", {}, h("tr", {}, ...["Chunk", "Place by words", "Place by letters", "Points"].map((name) => h("th", { style: "white-space: normal" }, name)))),
        h("tbody", {}, ...rows))),
      note(byPlace
        ? "Reciprocal rank fusion only looks at the places. The marked rows go into the prompt."
        : "Each ranking is divided by its best score, because the points of both have nothing to do with each other. The marked rows go into the prompt."));
  }

  function sentence() {
    const { step } = steps;
    const top = found.merged[0];
    if (step === DOCUMENTS) return `${documents.length} documents. Each small box in the picture is a word. A language model has never read them, and all of them together can be too long for it.`;
    if (step === CUT) return `The documents become ${chunks.length} chunks of up to ${size.value} words. ${overlap.value ? `Two neighbors share ${overlap.value} words, which are orange.` : "They share nothing, so some sentences are cut in two."}`;
    if (step === INDEX) return "Two indexes prepare the search: one for whole words, and one for groups of letters. All this happens once, before anyone asks.";
    if (step === QUESTION) return `Now somebody asks. ${words.length} ${words.length === 1 ? "word says" : "words say"} what the question is about.`;
    if (step === RANK) return "Each search gives points to the chunks and sorts them. Click a chunk to see where its points come from.";
    if (step === MERGE) return top ? `Both rankings become one. The best ${sources.length === 1 ? "chunk goes" : `${sources.length} chunks go`} into the prompt.` : "Both rankings are empty, so there is nothing to merge.";
    if (step === PROMPT) return "The prompt tells the model to use only these sources. That is the whole trick of RAG: the model does not have to remember the answer, it can read it.";
    return quotes.length ? "The sentence that is most like the question. The number leads to its source, so that you can check it." : "Nothing fits well enough. It is better to say so than to guess.";
  }

  function show() {
    diagram.mark(STEPS[steps.step]);
    say(sentence());
    panel.replaceChildren(...(chunks.length ? PANELS[steps.step]() : [h("div", { class: "opened" }, "There is no text to search in. Type one in the field below.")]));
    dirty = true;
  }

  // The picture: a strip of small boxes for each document, and below it a bar for each chunk.

  let grid = null;

  function layout() {
    const narrow = view.width < 560;
    const cell = narrow ? 5.2 : 13;
    const perLine = Math.max(1, Math.floor((view.width - 20) / cell));
    const strip = narrow ? 9 : 13;
    const lane = narrow ? 11 : 13;
    let y = 8;
    const rows = documents.map(({ pieces }) => {
      const count = (pieces.length - 1) / 2;
      const lines = Math.ceil(count / perLine);
      const top = y + 17;
      y = top + lines * (strip + 2 * lane + 7) + 5;
      return { top, count, lines };
    });
    grid = { cell, perLine, strip, lane, rows };
    canvas.style.height = `${Math.ceil(Math.max(y, 40))}px`;
  }

  /** The pieces of a range of words, one for each line that it touches. */
  function* spans(start, end) {
    const { cell, perLine } = grid;
    for (let at = start; at < end;) {
      const line = Math.floor(at / perLine);
      const stop = Math.min(end, (line + 1) * perLine);
      yield { line, x: 10 + (at - line * perLine) * cell, width: (stop - at) * cell - 1 };
      at = stop;
    }
  }

  function draw() {
    const { context: c } = view;
    const { step } = steps;
    const { cell, strip, lane, rows } = grid;
    view.clear();
    const lineHeight = strip + 2 * lane + 7;
    const quoted = (document, i) => step === ANSWER && quotes.some((q) => q.document === document && i >= q.start && i < q.end);
    documents.forEach(({ title, pieces }, d) => {
      const row = rows[d];
      write(c, title, 10, row.top - 5, { font: "600 12px system-ui, sans-serif", edge: false });
      for (let i = 0; i < row.count; i++) {
        const [{ line, x }] = spans(i, i + 1);
        const place = step >= QUESTION ? words.indexOf(pieces[2 * i + 1].toLowerCase()) : -1;
        c.fillStyle = place >= 0 ? tone(colorOf(place)) : quoted(d, i) ? colors.s3 : fade(colors.shape, step === DOCUMENTS ? 0.9 : 0.55);
        c.fillRect(x, row.top + line * lineHeight, cell - 1, strip);
      }
    });
    if (step === DOCUMENTS) return;
    const scores = (hits) => new Map(hits.map(({ chunk, score }) => [chunk, score / hits[0].score]));
    const [byWords, byLetters] = [scores(found.words), scores(found.letters)];
    let before = -1;
    let side = 0;
    chunks.forEach(({ document, start, end }, i) => {
      side = document === before ? 1 - side : 0;
      before = document;
      const place = step >= MERGE ? sources.indexOf(i) : -1;
      const all = [...spans(start, end)];
      const widest = all.reduce((a, b) => (b.width > a.width ? b : a));
      for (const span of all) {
        const y = rows[document].top + span.line * lineHeight + strip + 2 + side * lane;
        const tall = lane - 2;
        c.fillStyle = place >= 0 ? colors.s1 : fade(colors.s1, 0.1);
        c.beginPath();
        c.roundRect(span.x, y, span.width, tall, 3);
        c.fill();
        if (step === RANK) {
          c.fillStyle = fade(colors.s1, 0.85 * (byWords.get(i) ?? 0));
          c.fillRect(span.x, y, span.width, tall / 2);
          c.fillStyle = fade(colors.s3, 0.85 * (byLetters.get(i) ?? 0));
          c.fillRect(span.x, y + tall / 2, span.width, tall / 2);
        }
        if (step === CUT) {
          // The shared words, at the start and at the end.
          c.fillStyle = fade(colors.s2, 0.45);
          const last = i + 1 < chunks.length && chunks[i + 1].document === document ? chunks[i + 1].start : end;
          const first = i > 0 && chunks[i - 1].document === document ? chunks[i - 1].end : start;
          for (const [a, b] of [[start, first], [last, end]])
            for (const part of spans(a, b)) if (part.line === span.line) c.fillRect(part.x, y, part.width, tall);
        }
        c.strokeStyle = i === chosen && step === RANK ? colors.ink : fade(colors.s1, 0.55);
        c.lineWidth = i === chosen && step === RANK ? 2 : 1;
        c.beginPath();
        c.roundRect(span.x, y, span.width, tall, 3);
        c.stroke();
        if (span !== widest || span.width < 14) continue;
        const text = place >= 0 && step >= PROMPT ? `[${place + 1}]` : String(i + 1);
        write(c, text, span.x + span.width / 2, y + tall / 2 + 3.5, {
          align: "center", font: `600 ${lane - 3}px system-ui, sans-serif`, color: place >= 0 ? "#ffffff" : colors.ink, edge: step === RANK,
        });
      }
    });
  }

  build();
  steps.setMax(STEPS.length - 1);
  return {
    redraw: () => (dirty = true),
    frame(dt) {
      steps.tick(dt);
      if (view.dirty) layout();
      if (dirty || view.dirty) draw();
      dirty = view.dirty = false;
    },
  };
}
