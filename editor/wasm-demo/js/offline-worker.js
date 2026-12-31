// Traces the picture away from the page, with an instance of the WASM of its own.
import init, { Studio } from "../pkg/editor.js";

const parse = (value) => (typeof value === "string" ? JSON.parse(value) : value);
const ready = init().then(() => new Studio());
let stopped = false;
/** Number of the picture. A new one ends the one before. */
let latest = 0;

self.onmessage = async ({ data }) => {
  stopped = data.type === "stop";
  if (stopped) return;
  const mine = ++latest;
  const { run } = data;
  try {
    const studio = await ready;
    if (mine !== latest) return;
    studio.offlineStart(data.options, new Uint8Array(data.scene));
    self.postMessage({ type: "ready", run });
    let shown = 0;
    for (;;) {
      const now = parse(studio.offlineSample(60));
      const time = performance.now();
      // A picture for each doubling at the start, then twice a second.
      if (now.done || stopped || time - shown > 500 || now.samples <= 4) {
        // The last picture also loses its noise, which can take a while.
        if (now.done) self.postMessage({ type: "progress", run, now });
        const pixels = studio.offlinePixels();
        shown = time;
        self.postMessage({ type: "picture", run, now, pixels }, [pixels.buffer]);
      } else {
        self.postMessage({ type: "progress", run, now });
      }
      if (now.done || stopped) break;
      // A pause, so that "stop" can arrive.
      await new Promise((go) => setTimeout(go));
      if (mine !== latest) return;
    }
    self.postMessage({ type: "end", run, stopped });
  } catch (error) {
    self.postMessage({ type: "error", run, message: String(error?.message ?? error) });
  }
};
