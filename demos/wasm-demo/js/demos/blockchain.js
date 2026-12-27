// A chain of four blocks with a text in each. A change breaks all later links, until they are mined again.

import { View, colors, fade } from "../view.js";
import { caption, controls, digits, h, legend, readouts, stage } from "../ui.js";
import { disc, hexReversed, segment, write } from "../networks.js";

const TEXTS = ["Monday: sun, 21 °C", "Tuesday: wind, 18 °C", "Wednesday: rain, 14 °C", "Thursday: fog, 11 °C"];
const FIRST_TIME = 1_700_000_000;
const TEN_MINUTES = 600;
/** Milliseconds of mining in each frame. */
const BUDGET = 8;
/** Tries in one call. */
const PORTION = 2000;
/** The picture also shows tries that miss the target by up to this many bits. */
const NEAR = 7;

export function mount(root, { blockHeader, blockIsSolved, blockSearch, blockTargetBits, blockWork, doubleSha256 }) {
  const bar = controls(root);
  const zeros = bar.slider("Zero bits that a hash needs", { min: 8, max: 24, value: 18 }, () => mineAll(0));
  const main = bar.button("Mine the broken blocks", () => (job ? stop() : mineAll(blocks.findIndex((b) => !b.valid))));
  bar.button("Start again", () => {
    blocks.forEach((block, i) => (block.text = block.input.value = TEXTS[i]));
    mineAll(0);
  });
  const say = caption(root);
  const cards = h("div", { class: "blocks" });
  root.append(cards);
  const heading = h("h3", {}, "Tries for this block");
  root.append(heading);
  const canvas = stage(root, "Tries for the current block. The higher a dot, the more zero bits its hash has at the start", "low");
  legend(root, [["s1", "Almost enough zero bits"], ["good", "Enough, so the block is solved"]]);
  const numbers = readouts(root, { tries: "Tries", expected: "Needed on average", rate: "Hashes per second here", time: "Time for this block" });

  const view = new View(canvas, { flat: true });
  const blocks = TEXTS.map((text, i) => {
    const input = h("input", { type: "text", value: text, maxlength: 60, "aria-label": `Text of block ${i + 1}` });
    const [state, reason, previous, content, nonce, hash] = ["span", "p", "dd", "dd", "dd", "dd"].map((tag) => h(tag, { class: tag === "dd" ? "mono" : "" }));
    const button = h("button", { type: "button", onclick: () => begin(i, false) }, "Mine this block");
    const card = h("div", {},
      h("h3", {}, `Block ${i + 1}`, state), input,
      h("dl", {}, h("dt", {}, "Hash of the block before"), previous, h("dt", {}, "Hash of the text"), content, h("dt", {}, "Number to try (nonce)"), nonce, h("dt", {}, "Hash of this block"), hash),
      reason, button);
    cards.append(card);
    const block = { text, input, card, state, reason, cells: { previous, content, nonce, hash }, previous: new Uint8Array(32), nonce: 0 };
    input.addEventListener("input", () => {
      block.text = input.value;
      if (job && job.i >= i) stop();
      check();
    });
    return block;
  });
  let bits = 0;
  let job = null;
  let last = { i: 0, tries: 0, near: [], spent: 0 };
  let dirty = true;

  const header = (i, nonce) =>
    blockHeader(1, blocks[i].previous, doubleSha256(new TextEncoder().encode(blocks[i].text)), FIRST_TIME + i * TEN_MINUTES, bits, nonce);

  function leadingZeros(hash) {
    // The last byte of the hash has the highest value.
    let n = 0;
    for (let i = 31; i >= 0; i--) {
      if (hash[i]) return n + Math.clz32(hash[i]) - 24;
      n += 8;
    }
    return n;
  }

  /** The first digits, with the zeros at the start in bold. */
  function short(bytes) {
    const text = hexReversed(bytes).slice(0, 20);
    const start = text.match(/^0*/)[0];
    return [h("b", {}, start), `${text.slice(start.length)}…`];
  }

  /** Computes all hashes again and shows which blocks are valid. */
  function check() {
    blocks.forEach((block, i) => {
      const bytes = header(i, block.nonce);
      block.hash = doubleSha256(bytes);
      const before = blocks[i - 1];
      const linked = !before || block.previous.every((byte, k) => byte === before.hash[k]);
      const solved = blockIsSolved(bytes);
      const mining = job?.i === i;
      block.valid = solved && linked && (!before || before.valid) && !mining;
      block.card.dataset.valid = mining ? "" : block.valid ? "yes" : "no";
      block.state.textContent = mining ? "mining" : block.valid ? "valid" : "broken";
      block.reason.textContent = mining ? "Trying numbers …"
        : !linked ? "The block before has another hash now."
        : !solved ? "The hash has too few zero bits."
        : !block.valid ? "It stands on a broken block."
        : "All fits.";
      block.cells.previous.replaceChildren(...short(block.previous));
      block.cells.content.textContent = hexReversed(doubleSha256(new TextEncoder().encode(block.text))).slice(0, 20) + "…";
      block.cells.nonce.textContent = block.nonce.toLocaleString("en");
      block.cells.hash.replaceChildren(...short(block.hash));
    });
    main.textContent = job ? "Stop" : "Mine the broken blocks";
    main.disabled = !job && blocks.every((b) => b.valid);
    const broken = blocks.filter((b) => !b.valid).length;
    if (job) say(`Block ${job.i + 1} needs a hash with at least ${zeros.value} zero bits at the start. Nobody can compute such a number, so the computer tries one after the other.`);
    else if (!broken) say("All blocks are valid. Now change a letter in one of the first blocks.");
    else say(`${broken} of 4 blocks are broken. A liar has to mine all of them again, and be faster than everyone who goes on with the honest chain.`);
    dirty = true;
  }

  function begin(i, more) {
    if (i < 0) return;
    if (i > 0) blocks[i].previous = blocks[i - 1].hash.slice();
    blocks[i].nonce = 0;
    job = { i, more, next: 0, tries: 0, near: [], spent: 0 };
    last = job;
    heading.textContent = `Tries for block ${i + 1}`;
    check();
  }

  function mineAll(from) {
    bits = blockTargetBits(zeros.value);
    begin(from, true);
  }

  function stop() {
    job = null;
    check();
  }

  /** Tries as many numbers as fit into one frame. */
  function work() {
    const start = performance.now();
    const { i } = job;
    const easier = Math.max(0, zeros.value - NEAR);
    let spent = 0;
    let done = false;
    while (!done && spent < BUDGET) {
      const found = blockSearch(header(i, job.next), easier, PORTION);
      if (found === undefined) {
        job.next += PORTION;
      } else {
        const bytes = header(i, found);
        job.next = found + 1;
        done = blockIsSolved(bytes);
        job.near.push([job.next, leadingZeros(doubleSha256(bytes)), done]);
        blocks[i].nonce = found;
      }
      spent = performance.now() - start;
    }
    job.tries = job.next;
    job.spent += spent;
    const { more } = job;
    if (done) {
      job = null;
      check();
      if (more && i + 1 < blocks.length) begin(i + 1, true);
    } else {
      blocks[i].cells.nonce.textContent = job.next.toLocaleString("en");
    }
    dirty = true;
  }

  function draw() {
    const c = view.context;
    const expected = blockWork(bits);
    numbers.set({
      tries: last.tries.toLocaleString("en"),
      expected: Math.round(expected).toLocaleString("en"),
      rate: last.spent > 0 ? `${digits(last.tries / last.spent / 1000, 2)} million` : "–",
      time: `${digits(last.spent / 1000, 2)} s`,
    });
    view.clear();
    const [x0, x1, top, bottom] = [40, view.width - 16, 26, view.height - 30];
    const need = zeros.value;
    const [low, high] = [Math.max(0, need - NEAR) - 0.6, need + 4.5];
    const most = Math.max(1.6 * expected, 1.05 * last.tries);
    const x = (tries) => x0 + ((x1 - x0) * tries) / most;
    const y = (n) => bottom - ((bottom - top) * (Math.min(n, high) - low)) / (high - low);
    for (let n = Math.ceil(low); n <= high; n += 2) {
      segment(c, x0, y(n), x1, y(n), colors.line, 1);
      write(c, String(n), x0 - 8, y(n), { size: 11, weight: 400, align: "right", color: colors.muted });
    }
    segment(c, x0, y(need - 0.5), x1, y(need - 0.5), colors.good, 2, [7, 5]);
    write(c, "Enough zero bits", x1, y(need - 0.5) - 11, { size: 12, align: "right", color: colors.good, halo: true });
    write(c, "Zero bits at the start of the hash", 10, 11, { size: 12, align: "left", weight: 400, color: colors["ink-2"] });
    segment(c, x(expected), top, x(expected), bottom, colors.muted, 1, [3, 4]);
    write(c, "average", x(expected), bottom + 12, { size: 11, weight: 400, color: colors.muted });
    write(c, "0 tries", x0, bottom + 12, { size: 11, align: "left", weight: 400, color: colors.muted });
    if (job) segment(c, x(last.tries), top, x(last.tries), bottom, colors.ink, 1);
    for (const [tries, n, solved] of last.near) {
      if (solved) disc(c, x(tries), y(n), 7, colors.good, colors.stage);
      else disc(c, x(tries), y(n), 3.5, fade(colors.s1, 0.75));
    }
  }

  mineAll(0);
  return {
    redraw: () => (dirty = true),
    frame() {
      if (job) work();
      if (dirty || view.dirty) draw();
      dirty = view.dirty = false;
    },
  };
}
