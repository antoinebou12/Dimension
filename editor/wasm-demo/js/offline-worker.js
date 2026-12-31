// Traces its share of a picture away from the page, with an instance of the WASM of its own.
import init, { Studio } from "../pkg/editor.js";

let studio = null;
let stopped = false;
/** Numbers of the last order and of the last scene. A new one ends the one before. */
let latest = 0;
let scenes = 0;
let ready = Promise.resolve();

// A message comes back at once, but a timer waits for some milliseconds.
const { port1, port2 } = new MessageChannel();
const pause = () => new Promise((go) => { port1.onmessage = go; port2.postMessage(0); });

self.onmessage = async ({ data }) => {
  stopped = data.type === "stop";
  if (stopped) return;
  const mine = ++latest;
  if (data.type === "start") scenes = mine;
  const post = (message, transfer = []) => self.postMessage({ run: data.run, ...message }, transfer);
  try {
    // One after the other, because a new view needs the scene of the order before it.
    const before = ready.catch(() => {});
    ready = before.then(() => prepare(data, mine));
    await ready;
    if (mine !== latest || data.share[0] < 0) return;
    if (data.type !== "finish") return await trace(data, mine, post);
    const pixels = studio.offlinePixels();
    post({ type: "picture", pixels }, [pixels.buffer]);
  } catch (error) {
    post({ type: "error", message: String(error?.message ?? error) });
  }
};

async function prepare({ type, module, options, scene, share: [place, count], look, parts }, mine) {
  if (!studio) {
    await init({ module_or_path: module });
    studio = new Studio();
  }
  if (type === "start") {
    const bytes = new Uint8Array(await scene.arrayBuffer());
    if (mine !== scenes) return;
    studio.offlineStart(options, bytes);
  } else if (type === "turn") studio.offlineTurn(look);
  if (type === "finish") for (const part of parts) studio.offlineJoin(part.place, count, part.sums);
  else if (place >= 0) studio.offlineShare(place, count);
}

async function trace({ share: [place] }, mine, post) {
  let shown = 0;
  for (;;) {
    const now = JSON.parse(studio.offlineSample(60));
    const time = performance.now();
    const type = stopped && !now.done ? "stopped" : "progress";
    // Each round at the start, then twice a second.
    if (now.done || stopped || now.samples < 4 || time - shown > 500) {
      shown = time;
      const tiles = studio.offlineNews();
      const message = { type, now, tiles };
      // The first worker keeps its own part and gets the others to take the noise out.
      if (now.done && now.denoise && place > 0) message.sums = studio.offlineSums();
      post(message, [tiles.buffer, ...(message.sums ? [message.sums.buffer] : [])]);
    } else {
      post({ type, now });
    }
    if (now.done || stopped) return;
    await pause();
    if (mine !== latest) return;
  }
}
