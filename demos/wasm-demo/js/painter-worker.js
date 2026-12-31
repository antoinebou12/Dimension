// One thread that lets a picture grow. It starts again at once when the page asks for other settings.

import init, * as wasm from "../pkg/demos.js";

/** Milliseconds between two looks at the messages of the page. */
const SLICE = 30;
/** Until the first round is complete, the old picture stays, but not longer than this. */
const PATIENCE = 200;

let loaded;
const ready = new Promise((done) => (loaded = done));
let job = null;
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
      job?.painter.free();
      job = null;
      const { name, options, pixels, rounds, seconds, view } = data.start;
      const painter = new wasm[name](...options);
      job = { id: data.id, painter, view, pixels, most: rounds * pixels, seconds, painted: 0, spent: 0, credit: 2 };
    } else if (job && data.view) {
      job.view = data.view;
      if (done()) send();
    } else if (job && data.ask) {
      const [method, ...values] = data.ask;
      postMessage({ id: job.id, answer: job.painter[method](...values) });
    } else if (job && data.more) {
      job.credit = 2;
    }
    if (!working) await work();
  } catch (error) {
    working = false;
    postMessage({ id: data.id ?? job?.id, error: String(error?.message ?? error) });
  }
};

const done = () => job.painted >= job.most || job.spent >= 1000 * job.seconds;

function send() {
  const picture = job.painter.picture(...job.view);
  postMessage({ id: job.id, picture, rounds: job.painter.rounds(), numbers: job.painter.numbers(), spent: job.spent, done: done() }, [picture.buffer]);
}

async function work() {
  working = true;
  // Without credit, the page is hidden or slow, and more pictures would only pile up.
  while (job && job.credit > 0 && !done()) {
    const start = performance.now();
    const left = 1000 * job.seconds - job.spent;
    do {
      const count = Math.min(256, job.most - job.painted);
      job.painter.paint(count);
      job.painted += count;
    } while (performance.now() - start < Math.min(SLICE, left) && job.painted < job.most);
    job.spent += performance.now() - start;
    if (job.painted >= job.pixels || job.spent > PATIENCE || done()) {
      send();
      job.credit--;
    }
    // Lets the next message in.
    await new Promise((next) => setTimeout(next));
  }
  working = false;
}
