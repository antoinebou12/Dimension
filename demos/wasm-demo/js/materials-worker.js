// One of the threads that make a picture. It works as long as the page keeps asking.

import init, { MaterialStudio } from "../pkg/demos.js";

let loaded;
const ready = new Promise((done) => (loaded = done));
let studio = null;
let job = 0;
let until = 0;
let working = false;

onmessage = async ({ data }) => {
  try {
    if ("program" in data) {
      await init(data.program && { module_or_path: data.program });
      loaded();
      return;
    }
    await ready;
    if (data.start) {
      studio?.free();
      studio = new MaterialStudio(...data.start);
      job = data.job;
    }
    until = performance.now() + 700;
    if (!working) await work();
  } catch (error) {
    postMessage({ job, error: String(error) });
  }
};

async function work() {
  working = true;
  while (performance.now() < until) {
    const stop = performance.now() + 250;
    do studio.add(200);
    while (performance.now() < stop);
    const light = studio.collected();
    postMessage({ job, light }, [light.buffer]);
    // Lets the next message in, such as the start of another picture.
    await new Promise((done) => setTimeout(done));
  }
  working = false;
}
