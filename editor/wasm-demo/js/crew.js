// Several workers trace one picture. Each has a WASM of its own and takes every n-th tile.
import { compiled } from "./bridge.js";

/** The page keeps a core for itself, and each worker needs memory for a copy of the scene. */
const SIZE = Math.max(1, Math.min(8, (navigator.hardwareConcurrency || 2) - 1, navigator.deviceMemory || 8));

/** `listen` gets `progress`, `picture`, `end` and `error`. An `early` error means that no worker could start. */
export function crew(listen) {
  let workers = [];
  /** Numbers of the workers that share this picture. */
  let mates = [];
  /** The worker that takes the noise out of a picture. It hears nothing until that is done. */
  let busy = -1;
  let heard = false;
  let run = 0;
  let width = 0;
  let height = 0;
  let pixels = null;
  let last = [];
  let idle = [];
  let sums = [];
  let ending = "";
  let drawing = false;

  function hire() {
    [busy, heard] = [-1, false];
    workers = Array.from({ length: SIZE }, (_, index) => {
      const worker = new Worker(new URL("./offline-worker.js", import.meta.url), { type: "module" });
      worker.onmessage = ({ data }) => {
        heard = true;
        if (index === busy) busy = -1;
        if (data.run === run) hear(mates.indexOf(index), data);
      };
      worker.onerror = (event) => {
        event.preventDefault();
        fail(event.message || "The render stopped", !heard);
      };
      return worker;
    });
  }

  function kill() {
    for (const worker of workers) worker.terminate();
    workers = [];
    run += 1;
  }

  function fail(message, early = false) {
    kill();
    listen({ type: "error", message, early });
  }

  function begin(order) {
    run += 1;
    [last, idle, sums, ending] = [[], [], [], ""];
    // What no worker has traced yet is transparent.
    pixels = new Uint8ClampedArray(4 * width * height);
    mates = [...workers.keys()].filter((index) => index !== busy || SIZE === 1);
    workers.forEach((worker, index) => {
      const place = mates.indexOf(index);
      // Everybody needs a new scene, for the turns after it.
      if (place >= 0 || order.type === "start") worker.postMessage({ run, share: [place, mates.length], ...order });
    });
  }

  function now() {
    const all = last.filter(Boolean);
    const sum = (name) => all.reduce((total, one) => total + one[name], 0);
    const samples = all.length < mates.length ? 0 : Math.min(...all.map((one) => one.samples));
    return { ...all[0], samples, progress: sum("progress") / mates.length, rays: sum("rays"), done: ending === "done" };
  }

  function hear(place, data) {
    if (data.type === "error") return fail(data.message);
    if (data.now) last[place] = data.now;
    if (data.tiles?.length) lay(data.tiles);
    if (data.sums) sums.push({ place, sums: data.sums });
    if (data.pixels) {
      pixels = data.pixels;
      ending = "picture";
      return finish();
    }
    if (data.type === "stopped" || data.now?.done) idle[place] = data.type;
    draw(data.tiles?.length > 0);
    if (idle.filter(Boolean).length < mates.length || ending) return;
    if (idle.includes("stopped")) ending = "stopped";
    else if (last[0].denoise) {
      // Only the whole picture can lose its noise.
      ending = "done";
      busy = mates[0];
      listen({ type: "progress", now: now() });
      return workers[busy].postMessage({ run, type: "finish", parts: sums, share: [0, mates.length] }, sums.map((part) => part.sums.buffer));
    } else ending = "picture";
    finish();
  }

  function finish() {
    listen({ type: "picture", now: { ...now(), done: ending === "picture", width, height }, pixels });
    listen({ type: "end", stopped: ending === "stopped" });
  }

  function draw(changed) {
    listen({ type: "progress", now: now() });
    if (!changed || drawing) return;
    drawing = true;
    const mine = run;
    requestAnimationFrame(() => {
      drawing = false;
      if (mine === run && !ending) listen({ type: "picture", now: now(), pixels });
    });
  }

  /** Puts tiles in their places. Each has its left, top, width and height in front. */
  function lay(tiles) {
    const numbers = new DataView(tiles.buffer, tiles.byteOffset);
    for (let at = 0; at < tiles.length; ) {
      const [left, top, w, h] = [0, 2, 4, 6].map((k) => numbers.getUint16(at + k, true));
      at += 8;
      for (let y = top; y < top + h; y += 1, at += 4 * w) pixels.set(tiles.subarray(at, at + 4 * w), 4 * (y * width + left));
    }
  }

  return {
    start(options, scene) {
      if (!workers.length) hire();
      ({ width, height } = options);
      // The workers read the blob on their own, so the page does not have to copy the scene for each.
      begin({ type: "start", module: compiled, options: JSON.stringify(options), scene: new Blob([scene]) });
    },
    /** The same scene from somewhere else. That starts at once, because the scene stays prepared. */
    turn: (look) => begin({ type: "turn", look }),
    stop: () => workers.forEach((worker) => worker.postMessage({ type: "stop" })),
    kill,
  };
}
