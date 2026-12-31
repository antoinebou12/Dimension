// The way back to the page the person came from, or to the start page.
import { h } from "./dom.js";
import { icon } from "./icons.js";

const KEY = "dimension-studio-back";
const START = new URL("../index.html", location.href).href;
const plain = (url) => url.replace(/#.*$/, "");

/** Remembered in the tab, because a reload or a link inside the studio hides where it began. */
function cameFrom() {
  const own = new URL("./", location.href).pathname;
  let from = null;
  try {
    const url = new URL(document.referrer);
    if (url.origin === location.origin && !url.pathname.startsWith(own)) from = url.href;
    if (from) sessionStorage.setItem(KEY, from);
    else from = sessionStorage.getItem(KEY);
  } catch {
    try { from = sessionStorage.getItem(KEY); } catch { /* storage is off */ }
  }
  return from ?? START;
}

/** "/demos/fluid-surface.html" is "Fluid surface". */
function nameOf(url) {
  const last = new URL(url).pathname.split("/").filter(Boolean).at(-1)?.replace(/\.html$/, "") ?? "";
  if (["", "index"].includes(last)) return "all demos";
  const words = decodeURIComponent(last).replaceAll(/[-_]+/g, " ");
  return words[0].toUpperCase() + words.slice(1);
}

export function backLink() {
  const to = cameFrom();
  const text = `Back to ${nameOf(to)}`;
  return h("a", { href: to, class: "way-back", "aria-label": text, tip: text, testid: "way-back", onclick: (event) => {
    if (event.ctrlKey || event.metaKey || event.shiftKey || event.button) return;
    // The step back in the history also brings back how far that page was scrolled.
    const entries = window.navigation?.entries() ?? [];
    const before = entries[(window.navigation?.currentEntry?.index ?? 0) - 1]?.url;
    if (!before || plain(before) !== plain(to)) return;
    event.preventDefault();
    history.back();
  } }, icon("back"), h("span", { text: "Back" }));
}
