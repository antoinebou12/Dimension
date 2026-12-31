// The render window: settings on the right, the picture that gets clearer on the left.
import { fieldsOf, inspect, onState, parse, studio } from "./bridge.js";
import { count, download, errorText, h, paint, setText } from "./dom.js";
import { fieldList } from "./fields.js";
import { fileName } from "./files.js";
import { icon } from "./icons.js";
import { offlineProgram } from "./offline-program.js";
import { dialog } from "./popover.js";
import { toast } from "./toast.js";

/** The settings as the path tracer wants them: the last part of each path is the name. */
export const settings = () => Object.fromEntries(fieldsOf("offline").filter((f) => f.type !== "button" && f.type !== "info" && f.path !== "offline.quality").map((f) => [f.path.split(".").at(-1), f.value]));

/** Same messages as the worker, but in slices on the page. Only if a worker cannot start. */
function renderHere(options, listen) {
  let stopped = false;
  studio.offlineStart(options);
  const slice = () => {
    try {
      const now = parse(studio.offlineSample(24));
      listen({ type: "picture", now, pixels: studio.offlinePixels() });
      if (now.done || stopped) return listen({ type: "end", stopped });
      requestAnimationFrame(slice);
    } catch (error) {
      listen({ type: "error", message: errorText(error) });
    }
  };
  requestAnimationFrame(slice);
  return { stop: () => { stopped = true; }, kill: () => { stopped = true; } };
}

function renderInWorker(options, listen) {
  const worker = new Worker(new URL("./offline-worker.js", import.meta.url), { type: "module" });
  let ready = false;
  let other = null;
  worker.onmessage = ({ data }) => {
    if (data.type === "ready") ready = true;
    listen(data);
    if (data.type === "end" || data.type === "error") worker.terminate();
  };
  worker.onerror = (event) => {
    event.preventDefault();
    worker.terminate();
    if (ready) return listen({ type: "error", message: event.message || "The render stopped" });
    try {
      other = renderHere(options, listen);
      toast("This browser cannot render in the background, so the page may stutter.", "info");
    } catch (error) {
      listen({ type: "error", message: errorText(error) });
    }
  };
  const scene = studio.offlineScene();
  worker.postMessage({ type: "start", options, scene: scene.buffer }, [scene.buffer]);
  return { stop: () => (other ? other.stop() : worker.postMessage({ type: "stop" })), kill: () => { other?.kill(); worker.terminate(); } };
}

const clock = (ms) => (ms < 1000 ? "under a second" : ms < 60_000 ? `${Math.ceil(ms / 1000)} s` : `${Math.floor(ms / 60_000)} min ${Math.round((ms % 60_000) / 1000)} s`);

export function showOffline() {
  let job = null;
  let size = [0, 0];
  let started = 0;
  const canvas = h("canvas", { testid: "offline-picture", role: "img", "aria-label": "Rendered picture" });
  const empty = h("div", { class: "offline-empty" }, icon("offline", "l"), h("p", { text: "The path tracer follows light through the scene. The picture starts rough and gets clearer with every sample." }));
  const bar = h("progress", { max: 1, value: 0, "aria-label": "Progress" });
  const note = h("output", { class: "num", testid: "offline-progress" });
  const fields = h("div", { class: "scroll" });
  const lists = new Map();
  const start = h("button", { type: "button", class: "btn primary", testid: "offline-start", onclick: () => (job ? job.stop() : begin()) }, icon("play", "s"), h("span", { text: "Render" }));
  const save = h("button", { type: "button", class: "btn", testid: "offline-save", disabled: true, onclick: () => canvas.toBlob((blob) => { const name = fileName("-render.png"); download(name, blob); toast(`Saved ${name}`, "good", { icon: "image" }); }) }, icon("image", "s"), "Save PNG");
  const program = offlineProgram();
  canvas.hidden = true;
  bar.hidden = true;

  dialog({ title: "Render offline", icon: "offline", className: "offline", testid: "offline-dialog", onclose: () => { job?.kill(); unwatch(); } },
    h("div", { class: "body" }, h("div", { class: "offline-left" }, h("div", { class: "offline-stage" }, canvas, empty, bar), program.el), fields),
    h("footer", {}, note, h("span", { class: "grow" }), save, start));

  const show = () => {
    for (const part of inspect("offline")?.sections ?? []) {
      if (!lists.has(part.id)) {
        const inner = h("div", { class: "fields" });
        fields.append(h("section", {}, h("h3", {}, icon(part.icon, "s"), part.label), inner));
        lists.set(part.id, fieldList(inner));
      }
      lists.get(part.id)(part.fields.filter((f) => f.type !== "button"));
    }
    program.show();
  };
  const unwatch = onState(show);
  show();

  const running = (on) => {
    fields.inert = on;
    start.classList.toggle("primary", !on);
    start.replaceChildren(icon(on ? "stop" : "play", "s"), h("span", { text: on ? "Stop" : "Render" }));
    bar.hidden = !on;
    if (!on) job = null;
  };
  function begin() {
    const options = settings();
    size = [options.width, options.height];
    started = performance.now();
    save.disabled = true;
    setText(note, "Preparing");
    running(true);
    try {
      job = typeof Worker === "function" ? renderInWorker(JSON.stringify(options), listen) : renderHere(JSON.stringify(options), listen);
    } catch (error) {
      running(false);
      setText(note, "");
      toast(errorText(error), "bad");
    }
  }
  function listen(message) {
    if (message.type === "error") {
      running(false);
      setText(note, "");
      return toast(message.message, "bad");
    }
    const time = performance.now() - started;
    if (message.now) {
      const { samples, target, rays, progress = samples / target, done } = message.now;
      bar.value = progress;
      const rest = done ? (message.pixels ? "" : ", removing the noise") : progress > 0.01 ? `, ${clock((time / progress) * (1 - progress))} left` : "";
      setText(note, `${count(samples)} of ${count(target)} samples, ${count(rays / 1e6)} million rays${rest}`);
    }
    if (message.pixels) {
      canvas.hidden = false;
      empty.hidden = true;
      size = [message.now.width ?? size[0], message.now.height ?? size[1]];
      paint(canvas, message.pixels, ...size);
      canvas.style.aspectRatio = `${size[0]} / ${size[1]}`;
      save.disabled = false;
    }
    if (message.type === "end") {
      running(false);
      toast(message.stopped ? "Stopped. The picture so far can be saved." : `Rendered in ${clock(time)}`, "good", { icon: "offline" });
    }
  }
}
