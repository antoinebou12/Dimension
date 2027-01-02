// The playground extras of the catalog: physical materials for bodies and a side panel that runs any website demo next to Studio.
import { act, selected, state } from "./bridge.js";
import { h, iconButton } from "./dom.js";
import { icon } from "./icons.js";
import { toast } from "./toast.js";

/** Density in kg/m³, friction and bounce: the numbers 2D materials use, shared so both spaces feel alike. */
const PHYSICAL = [
  ["steel", "Steel", "metal", 7800, 0.35, 0.2],
  ["wood", "Wood", "wood", 650, 0.55, 0.15],
  ["ice", "Ice", "snow", 917, 0.03, 0.05],
  ["rubber", "Rubber", "rubber", 1100, 1.1, 0.8],
  ["glass", "Glass", "glass", 2500, 0.3, 0.15],
  ["stone", "Stone", "stone", 2600, 0.75, 0.05],
  ["foam", "Foam", "foam", 90, 0.6, 0.05],
];

/** What can be dropped on a body: in 2D one field sets everything, in 3D there is no such field, so the numbers go in one by one. Magnets make two bodies pull at each other. */
export function finishes() {
  if (state().space === "2d") {
    return [["plain", "Plain", "paint"], ...PHYSICAL.map(([id, label, icon]) => [id, label, icon]), ["paper", "Paper", "paper"]]
      .map(([id, label, icon]) => ({ id, label, icon, hint: label }));
  }
  return [...PHYSICAL.map(([id, label, icon, density, friction, bounce]) =>
    ({ id, label, icon, hint: `${label}: ${density} kg/m³, friction ${friction}, bounce ${bounce}` })),
  { id: "magnet", label: "Magnet", icon: "magnet", hint: "Pulls at iron and other magnets" },
  { id: "iron", label: "Iron", icon: "magnet", hint: "Attracted by magnets" }];
}

/** Applies a finish to the selection (after a drag, to the body under the pointer). */
export function applyFinish(item) {
  const ids = selected().map((node) => node.id);
  if (!ids.length) return toast("Select a body first, then choose a material.", "info");
  const sets = state().space === "2d"
    ? [["physics.material", item.id]]
    : item.id === "magnet" || item.id === "iron"
      ? [["physics.magnet", item.id]]
      : (() => {
          const [, , , density, friction, bounce] = PHYSICAL.find(([id]) => id === item.id);
          return [["physics.by_density", true], ["physics.density", density], ["physics.friction", friction], ["physics.bounce", bounce]];
        })();
  return act({ type: "batch", label: `${item.label} material`, commands: ids.flatMap((id) => sets.map(([path, value]) => ({ type: "set", id, path, value }))) });
}

let listed = null;

/** The demos of the website, read from its start page so the list is the one that is published. */
export function demoList() {
  listed ??= fetch(new URL("../index.html", location.href))
    .then((response) => {
      if (!response.ok) throw new Error(response.status);
      return response.text();
    })
    .then((html) => {
      const page = new DOMParser().parseFromString(html, "text/html");
      const items = [...page.querySelectorAll('a.box[href^="demos/"]')].map((a) => {
        const href = a.getAttribute("href");
        return {
          id: href.split("/")[1],
          label: a.querySelector("strong")?.textContent.trim() || href,
          hint: a.querySelector("span")?.textContent.trim(),
          href,
          icon: "play",
        };
      });
      if (!items.length) throw new Error("no demos");
      return items;
    })
    .catch((error) => {
      listed = null;
      throw error;
    });
  return listed;
}

let panel = null;

/** Runs a website demo in a panel beside Studio, so its simulation keeps going while the scene is edited. Scenes are the way to share one physics world. */
export function showDemo(item) {
  closeDemo();
  const frame = h("iframe", { src: new URL(item.href, new URL("../index.html", location.href)).href, title: item.label, testid: "demo-frame" });
  panel = h("section", { class: "demo-side slab", "aria-label": item.label, testid: "demo-panel" },
    h("header", {}, icon("play", "s"), h("span", { text: item.label }), h("span", { class: "grow" }),
      iconButton("close", "Close demo", closeDemo, { testid: "demo-close" })),
    frame);
  document.body.append(panel);
  panel.querySelector("button")?.focus({ preventScroll: true });
  addEventListener("keydown", onKey);
  return panel;
}

function onKey(event) {
  if (event.key === "Escape") closeDemo();
}

export function closeDemo() {
  removeEventListener("keydown", onKey);
  panel?.remove();
  panel = null;
}
