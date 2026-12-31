// The first window: go on with the last scene, start one, or take the tour.
import { catalog } from "./bridge.js";
import { h } from "./dom.js";
import { newScene, openFile, openRecent, openScene } from "./files.js";
import { icon } from "./icons.js";
import { dialog } from "./popover.js";
import { recent } from "./store.js";
import { startTour } from "./tour.js";

const ago = (when) => {
  const minutes = Math.round((Date.now() - when) / 60_000);
  if (minutes < 1) return "Just now";
  if (minutes < 60) return `${minutes} min ago`;
  if (minutes < 1440) return `${Math.round(minutes / 60)} h ago`;
  return new Date(when).toLocaleDateString("en-US", { month: "short", day: "numeric" });
};

export function showWelcome() {
  const then = (f) => () => { window.close(); f(); };
  const card = (preset) => h("button", { type: "button", class: "scene-card", testid: `scene-${preset.id}`, tip: preset.hint, onclick: then(() => openScene(preset)) },
    h("span", { class: "art" }, icon(preset.icon)), h("b", { text: preset.label }));
  const room = (space, label, name, text) => {
    const cards = (list) => h("div", { class: "cards", data: { list } }, catalog()[list].filter((p) => p.space === space).map(card));
    return h("section", { class: "room", data: { of: space } },
      h("header", {}, icon(name), h("h3", { text: label }), h("p", { text }),
        h("button", { type: "button", class: "btn", testid: `new-${space}`, onclick: then(() => newScene(space)) }, icon("plus", "s"), "Empty scene")),
      cards("presets"), h("h4", {}, icon("marker", "s"), "Scenarios"), cards("scenarios"));
  };
  const last = recent();
  const kept = last.length > 0 && h("section", { class: "kept", "aria-label": "Recent" },
    last.slice(0, 4).map((r, i) => h("button", { type: "button", class: "kept-card", data: { of: r.space }, testid: i ? "recent" : "continue", onclick: then(() => openRecent(r)) },
      r.picture ? h("img", { src: r.picture, alt: "" }) : h("span", { class: "art" }, icon(r.space === "2d" ? "polygon" : "cube")),
      h("span", {}, h("b", { text: i ? r.name : `Continue with ${r.name}` }), h("small", { text: ago(r.when) })))));
  const window = dialog({ title: "Dimension Studio", className: "welcome", testid: "welcome" },
    h("div", { class: "body" }, kept,
      room("3d", "3D", "cube", "Bodies, models, cloth and water, light and pictures"),
      room("2d", "2D", "polygon", "Polygons with a solver of their own")),
    h("footer", {},
      h("button", { type: "button", class: "btn quiet", testid: "welcome-tour", onclick: then(() => startTour()) }, icon("tutorial", "s"), "Take the tour"),
      h("button", { type: "button", class: "btn quiet", testid: "welcome-open", onclick: then(openFile) }, icon("open", "s"), "Open a file"),
      h("span", { class: "grow" }),
      h("button", { type: "button", class: "btn", testid: "welcome-close", onclick: () => window.close() }, "Go to the studio")));
  window.querySelector("header").prepend(h("img", { src: "../mathlib/icon.svg", alt: "", width: 30, height: 30 }));
  (window.querySelector("[data-testid=continue]") ?? window.querySelector(".scene-card"))?.focus();
  return window;
}
