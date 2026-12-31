// Loads the WASM module and starts each demo of a page when it scrolls into view.

import init, * as wasm from "../pkg/demos.js";
import { readColors } from "./view.js";
import { pace } from "./pace.js";

const running = new Map();

/** ../mathlib/theme.js switches the colors of all demo pages; the canvases have to follow. */
function followTheme() {
  const apply = () => {
    readColors();
    for (const demo of running.values()) demo.redraw?.();
  };
  apply();
  new MutationObserver(apply).observe(document.documentElement, { attributeFilter: ["data-theme"] });
}

function fail(root, error) {
  console.error(error);
  root.dataset.state = "failed";
  const note = document.createElement("p");
  note.className = "failure";
  note.textContent = `This demo stopped: ${error.message ?? error}. Reload the page to start it again.`;
  root.append(note);
}

async function start(root) {
  const name = root.dataset.demo;
  root.dataset.state = "loading";
  try {
    const { mount } = await import(`./demos/${name}.js`);
    running.set(root, mount(root, wasm) ?? {});
    root.dataset.state = "ready";
  } catch (error) {
    fail(root, error);
  }
}

async function main() {
  followTheme();
  const roots = [...document.querySelectorAll("[data-demo]")];
  try {
    await init();
  } catch (error) {
    for (const root of roots) fail(root, new Error("the WebAssembly module could not be loaded. Build it with “just build-demos-wasm”"));
    throw error;
  }
  const visible = new Set();
  const observer = new IntersectionObserver((entries) => {
    for (const { target, isIntersecting } of entries) {
      isIntersecting ? visible.add(target) : visible.delete(target);
      if (isIntersecting && !target.dataset.state) start(target);
    }
  }, { rootMargin: "200px" });
  roots.forEach((root) => observer.observe(root));

  let last = performance.now();
  const frame = (now) => {
    const dt = Math.min((now - last) / 1000, 0.1);
    pace((now - last) / 1000);
    last = now;
    for (const root of visible) {
      const demo = running.get(root);
      if (!demo?.frame || root.dataset.state !== "ready") continue;
      try {
        demo.frame(dt);
      } catch (error) {
        fail(root, error);
      }
    }
    requestAnimationFrame(frame);
  };
  requestAnimationFrame(frame);
  document.documentElement.dataset.ready = "true";
}

main();
