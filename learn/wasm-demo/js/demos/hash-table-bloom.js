// A Bloom filter: every word sets a few bits, and a question looks only at these bits.

import { colors, mix } from "../view.js";
import { lineChart } from "../chart.js";
import { caption, controls, legend, readouts } from "../ui.js";
import { Queue, box, field, letters, setHeight, sheet, stroke } from "../flat.js";

const WORDS = "apple banana cherry grape lemon mango melon olive orange peach pear plum";
const percent = (x) => `${(100 * x).toFixed(1)} %`;

export function mount(root, { WordFilter, bloomFalseAlarms }) {
  const bar = controls(root);
  const words = field(bar, "Words in the set", { value: WORDS, rows: 2, max: 600, onInput: () => build() });
  const asked = field(controls(root), "Is this word in the set?", { value: "cherry", size: 14, max: 24, onInput: () => ask() });
  const view = sheet(root, "The bits of the filter, and the bits that belong to the word", "low");
  legend(root, [["s1", "Bit is 1"], ["s3", "Bit of the word, and it is 1"], ["bad", "Bit of the word, and it is 0"]]);
  const say = caption(root);
  const numbers = readouts(root, { set: "Bits that are 1", measured: "False alarms of this filter, measured", formula: "Formula" });
  const more = controls(root);
  const size = more.slider("Bits", { min: 32, max: 256, step: 32, value: 128 }, () => build());
  const hashes = more.slider("Bits per word that are set", { min: 1, max: 12, value: 3 }, () => (build(), measure()));
  const chart = lineChart(root, {
    title: "False alarms of a filter with 1000 words", x: "Size of the filter, in bits per word", y: "percent", log: true, height: 230,
  });
  const queue = new Queue(5);
  let filter = null;
  let bits = [];
  let places = [];
  let dirty = true;

  function build() {
    filter?.free();
    filter = new WordFilter(size.value, hashes.value);
    const list = new Set(words.value.toLowerCase().split(/[\s,]+/).filter(Boolean));
    for (const word of list) filter.insert(word);
    bits = filter.bits();
    const [measured, formula] = filter.alarms(list.size);
    numbers.set({ set: `${bits.reduce((a, b) => a + b, 0)} of ${bits.length}`, measured: percent(measured), formula: percent(formula) });
    filter.words = list;
    ask();
  }

  function ask() {
    const word = asked.value.trim().toLowerCase();
    places = word ? [...filter.places(word)] : [];
    const zeros = new Set(places.filter((place) => !bits[place])).size;
    const inside = filter.words.has(word);
    if (!word) say("Type a word.");
    else if (zeros) say(`“${word}” is surely not in the set. ${zeros === 1 ? "One of its bits is" : `${zeros} of its bits are`} 0, and the word would have set it to 1.`);
    else if (inside) say(`“${word}” is maybe in the set. All its bits are 1, and it really is in the set.`);
    else say(`“${word}” is maybe in the set. But this is a false alarm: other words have set all its bits.`);
    dirty = true;
  }

  function measure() {
    const lines = [{ name: "Formula", quiet: true, points: [] }, { name: "Measured", color: "s1", points: [] }];
    queue.start(8, (i) => {
      const perWord = 2 * (i + 1);
      const [measured, formula] = bloomFalseAlarms(1000 * perWord, hashes.value, 1000);
      lines[0].points.push([perWord, 100 * formula]);
      if (measured > 0) lines[1].points.push([perWord, 100 * measured]);
      chart.update({ series: lines });
    });
  }

  function draw() {
    const c = view.context;
    const columns = view.width < 480 ? 16 : 32;
    const rows = Math.ceil(bits.length / columns);
    const top = 48;
    const side = Math.min((view.width - 12) / columns, 24);
    setHeight(view, top + rows * side + 10);
    const left = (view.width - columns * side) / 2;
    const at = (place) => [left + (place % columns) * side, top + Math.floor(place / columns) * side];
    view.clear();
    bits.forEach((bit, i) => {
      const [x, y] = at(i);
      box(c, x + 1, y + 1, side - 2, side - 2, { fill: bit ? colors.s1 : mix(colors.stage, colors.shape, 0.3), radius: 3 });
    });
    const middle = view.width / 2;
    for (const place of new Set(places)) {
      const [x, y] = at(place);
      const color = bits[place] ? colors.s3 : colors.bad;
      stroke(c, [[middle, 30], [x + side / 2, y + side / 2]], color, 2);
      box(c, x, y, side, side, { fill: color, stroke: colors.stage, line: 1.5, radius: 3 });
      if (side > 13) letters(c, String(bits[place]), x + side / 2, y + side / 2, { color: "#fff", size: Math.min(12, 0.7 * side) });
    }
    const word = asked.value.trim() || "…";
    c.font = "600 14px system-ui, sans-serif";
    const wide = c.measureText(word).width + 24;
    box(c, middle - wide / 2, 6, wide, 26, { fill: colors.stage, stroke: colors.ink });
    letters(c, word, middle, 19, { size: 14 });
  }

  build();
  measure();
  return {
    redraw: () => (dirty = true),
    frame() {
      queue.run();
      if (dirty || view.dirty) draw();
      dirty = view.dirty = false;
    },
  };
}
