// Five ways to make a file smaller, on different kinds of files. The files are drawn byte by byte.

import { colors, mix, rgb } from "../view.js";
import { barChart } from "../chart.js";
import { caption, choice, controls, readouts } from "../ui.js";
import { count } from "../mesh.js";
import { Pixels } from "../pixels.js";
import { bytesOf, letters, setHeight, sheet } from "../flat.js";

const PROSE = `A letter that appears often gets a short code, and a rare letter gets a long one. This is an old idea. The telegraph used it long before there were computers: the most common letter was a single dot, and the rare ones took four signals. People who sent a hundred messages a day saved a lot of time with it.
A computer first treats all letters alike. Each one takes eight bits, no matter if it is a space or the letter q. In a normal text, about one character in six is a space, and more than half of all characters come from a small group of seven. So most of the bits say very little that you could not have guessed.
There is a second way to save room. Whole words come again and again, and so do endings, names and phrases. If a word was already there a moment ago, it is enough to say where. The longer the text, the better this works, because there is more to look back at. A short note has hardly any repeats, but a thick book is full of them.
Both ways work together. First replace the repeats, and then give short codes to whatever is left. The files that you download, the pictures on a page and the pages themselves were all packed like this before they were sent to you.`;

const FILES = {
  prose: ["English text", "There are few repeats in a short text, so copies alone save little. But some letters are frequent, and that is enough for Huffman."],
  page: ["This web page", "The source of the page that you read now. It has the same tags and words again and again. So copies help a lot, and Huffman makes the rest even smaller."],
  picture: ["Simple picture", "64 × 64 pixels with only four shades. Long rows of the same pixel are easy for run lengths. DEFLATE finds them too, and writes them with even fewer bits. A photo would not have them."],
  tile: ["Repeated pattern", "The same 64 random bytes, 64 times. No two neighbors are the same, and no byte is much more frequent. Only the coders with LZ77 inside see the pattern."],
  coins: ["Two letters", "Random letters, but only A and B. One bit for each letter is the limit, and Huffman reaches it. There is no other pattern."],
  random: ["Random bytes", "Nothing works, and all files even get a bit larger. No method can make every file smaller, because then two files would have to become the same one."],
};
const CODERS = [["runs", "Run lengths"], ["huffman", "Huffman"], ["lz77", "LZ77"], ["both", "LZ77, then Huffman"], ["deflate", "DEFLATE"]];
const COLUMNS = 64;

export function mount(root, { byteEntropy, compressBytes, decompressBytes, compressionSample }) {
  const file = choice(root, "File", Object.entries(FILES).map(([id, [name]]) => [id, name]), "prose", () => pack());
  const say = caption(root);
  const view = sheet(root, "The bytes of the file and of the five compressed files as gray squares, 64 in a row");
  const chart = barChart(root, { title: "Size in bytes", format: count });
  const numbers = readouts(root, { before: "Before", best: "Smallest", limit: "Limit for codes for single bytes", back: "Decoded again" });
  const result = caption(root);
  controls(root).button("Damage one byte in each file", () => damage());
  let results = [];
  let pictures = [];
  let page = null;
  let dirty = true;

  function bytes() {
    if (file.value === "prose") return bytesOf(PROSE);
    if (file.value === "page") return page ?? new Uint8Array();
    return compressionSample(file.value);
  }

  function pack() {
    const data = bytes();
    say(FILES[file.value][1]);
    if (!data.length) return;
    results = CODERS.map(([id, name]) => ({ id, name, data: compressBytes(id, data) }));
    pictures = [{ name: "Before", data }, ...results].map(({ name, data: content }) => ({ name, content, pixels: null }));
    const same = results.every(({ id, data: packed }) => {
      const back = decompressBytes(id, packed);
      return back.length === data.length && back.every((byte, i) => byte === data[i]);
    });
    const best = results.reduce((a, b) => (b.data.length < a.data.length ? b : a));
    chart.update([{ name: "Before", value: data.length, color: "muted" }, ...results.map((r) => ({ name: r.name, value: r.data.length, color: r === best ? "s3" : "s1" }))]);
    numbers.set({
      before: `${count(data.length)} bytes`, best: `${best.name}, ${Math.round((100 * best.data.length) / data.length)} %`,
      limit: `${count(Math.ceil((byteEntropy(data) * data.length) / 8))} bytes`, back: same ? "all the same" : "not the same!",
    });
    result("");
    dirty = true;
  }

  /** Changes a byte in the middle of each compressed file, and tells what the decoder makes of it. */
  function damage() {
    const data = bytes();
    const outcome = results.map(({ id, name, data: packed }) => {
      const broken = packed.slice();
      broken[Math.floor(0.6 * broken.length)] ^= 0x55;
      try {
        const back = decompressBytes(id, broken);
        const wrong = data.reduce((sum, byte, i) => sum + (byte !== back[i]), 0);
        return `${name}: ${count(wrong)} wrong ${wrong === 1 ? "byte" : "bytes"}`;
      } catch (error) {
        return `${name}: error, ${error.message ?? error}`;
      }
    });
    result(`${outcome.join(". ")}.`);
  }

  function paint(content) {
    const [dark, light, none] = [rgb(mix(colors.stage, colors.ink, 0.85)), rgb(mix(colors.stage, colors.ink, 0.12)), rgb(colors.stage)];
    const pixels = new Pixels(COLUMNS, Math.ceil(content.length / COLUMNS));
    return pixels.paint((i) => (i < content.length ? dark.map((d, k) => d + ((light[k] - d) * content[i]) / 255) : none));
  }

  function draw() {
    const c = view.context;
    const small = view.width < 560;
    const wide = view.width / pictures.length;
    const tallest = Math.max(...pictures.map(({ content }) => Math.ceil(content.length / COLUMNS)));
    const side = Math.min((wide - 12) / COLUMNS, 340 / tallest);
    setHeight(view, 40 + side * tallest);
    view.clear();
    pictures.forEach((picture, i) => {
      picture.pixels ??= paint(picture.content);
      const x = i * wide + (wide - side * COLUMNS) / 2;
      const name = small ? picture.name.replace("LZ77, then Huffman", "Both").replace("Run lengths", "Runs").replace("DEFLATE", "Deflate") : picture.name;
      letters(c, name, i * wide + wide / 2, 16, { size: small ? 11 : 13 });
      picture.pixels.draw(c, x, 30, side * COLUMNS, side * picture.pixels.height);
      c.strokeStyle = colors.line;
      c.lineWidth = 1;
      c.strokeRect(x - 0.5, 29.5, side * COLUMNS + 1, side * picture.pixels.height + 1);
    });
  }

  fetch(location.pathname).then((answer) => answer.arrayBuffer()).then((buffer) => {
    page = new Uint8Array(buffer);
    if (file.value === "page") pack();
  });
  pack();
  return {
    redraw() {
      for (const picture of pictures) picture.pixels = null;
      dirty = true;
    },
    frame() {
      if (dirty || view.dirty) draw();
      dirty = view.dirty = false;
    },
  };
}
