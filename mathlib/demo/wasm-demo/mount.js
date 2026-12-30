/**
 * Starts the demos of a page, as `demos/js/main.js` does for the algorithm pages, but with mathlib.
 *
 * Each `<div class="demo" data-demo="name">` loads `name.js` from the folder of the page when it
 * scrolls into view. The module exports `mount(root, lib)`, which returns `{ frame(dt), redraw() }`.
 * Pictures and controls come from the algorithm pages: `demos/js/view.js`, `plot.js` and `ui.js`.
 *
 * A section with `data-subtitle` shows that text below the title when `single.js` shows it alone.
 */
import { initLib, needBuild } from "./shared.js";
import { readColors } from "../demos/js/view.js";

const running = new Map();

/** The canvases do not know about CSS, so they are drawn again in the colors of the new theme. */
function followTheme() {
  const apply = () => {
    readColors();
    for (const demo of running.values()) demo.redraw?.();
  };
  apply();
  new MutationObserver(apply).observe(document.documentElement, { attributeFilter: ["data-theme"] });
}

function followSection() {
  const line = document.querySelector(".subtitle")?.firstChild;
  if (line?.nodeType !== Node.TEXT_NODE) return;
  const all = line.textContent;
  const apply = () => {
    const alone = document.querySelector(".single section[data-subtitle]:not([hidden])");
    line.textContent = alone ? `${alone.dataset.subtitle} ` : all;
  };
  addEventListener("hashchange", apply);
  apply();
}

function fail(root, error) {
  console.error(error);
  root.dataset.state = "failed";
  const note = document.createElement("p");
  note.className = "failure";
  note.textContent = `This demo stopped: ${error.message ?? error}. Reload the page to start it again.`;
  root.append(note);
}

async function start(root, lib) {
  root.dataset.state = "loading";
  try {
    const { mount } = await import(new URL(`${root.dataset.demo}.js`, document.baseURI).href);
    running.set(root, mount(root, lib) ?? {});
    root.dataset.state = "ready";
  } catch (error) {
    fail(root, error);
  }
}

async function main() {
  followSection();
  followTheme();
  const roots = [...document.querySelectorAll("[data-demo]")];
  let lib;
  try {
    lib = await initLib();
  } catch (error) {
    for (const root of roots) fail(root, new Error(needBuild));
    throw error;
  }
  const visible = new Set();
  const observer = new IntersectionObserver((entries) => {
    for (const { target, isIntersecting } of entries) {
      isIntersecting ? visible.add(target) : visible.delete(target);
      if (isIntersecting && !target.dataset.state) start(target, lib);
    }
  }, { rootMargin: "200px" });
  roots.forEach((root) => observer.observe(root));

  let last = performance.now();
  const frame = (now) => {
    const dt = Math.min((now - last) / 1000, 0.1);
    last = now;
    for (const root of visible) {
      if (root.dataset.state !== "ready") continue;
      try {
        running.get(root).frame?.(dt);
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
