// The tools on the left: what the pointer does, its options, and the catalog of things to add.
import { act, catalog, inspect, onState, run, selected, setField, state } from "./bridge.js";
import { TOOLS, addKind } from "./commands.js";
import { $, drag, errorText, h, isPhone, setAttr } from "./dom.js";
import { fieldList } from "./fields.js";
import { icon } from "./icons.js";
import { popover, togglePopover } from "./popover.js";
import { toast } from "./toast.js";
import { addAtPointer, overView } from "./viewport.js";

let options = null;

export function buildShelf() {
  const add = h("button", { type: "button", class: "tool add", "aria-label": "Add", tip: "Add", "aria-haspopup": "dialog", "aria-expanded": "false", testid: "add", onclick: () => showCatalog(add) }, icon("plus"));
  const buttons = TOOLS.map((t) => h("button", {
    type: "button", class: "tool", "aria-label": t.label, "aria-pressed": "false", tip: t.label, keys: t.keys, testid: `tool-${t.name}`,
    onclick: (event) => {
      const again = state().tool === t.name;
      if (!again) act({ type: "tool", name: t.name });
      if (again && options) options.close();
      else showOptions(event.currentTarget);
    },
  }, icon(t.name)));
  $("shelf").append(add, h("hr"), ...buttons);
  onState((s, changed) => {
    if (changed("space")) {
      add.dataset.space = s.space;
      buttons.forEach((b, i) => { b.hidden = !!TOOLS[i].space && TOOLS[i].space !== s.space; });
    }
    if (!changed("tool")) return;
    buttons.forEach((b, i) => setAttr(b, "aria-pressed", TOOLS[i].name === s.tool));
    // On a phone the row is longer than the screen.
    buttons.find((b, i) => TOOLS[i].name === s.tool)?.scrollIntoView({ block: "nearest", inline: "nearest" });
    if (options?.tool !== s.tool) options?.close(false);
  });
}

/** What the active tool can be told, next to its button. A tool without options opens nothing. */
function showOptions(owner) {
  // Its options are always in sight, in drawbar.js.
  if (state().tool === "draw") return;
  const panel = inspect("tool");
  const fields = panel?.sections.flatMap((s) => s.fields) ?? [];
  if (!fields.length) return;
  const body = h("div", { class: "fields" });
  const tool = TOOLS.find((t) => t.name === state().tool);
  const rows = fieldList(body);
  const isCut = tool.name === "cut";
  const depth = () => inspect("tool")?.sections.flatMap((s) => s.fields).find((f) => f.icon === "cut");
  const kind = isCut && depth() ? cutKind(depth) : null;
  const show = () => {
    const now = inspect("tool")?.sections.flatMap((s) => s.fields) ?? [];
    const partial = !isCut || !depth() || depth().value < 1;
    rows(now.filter((f) => !isCut || f.icon !== "cut" || partial));
    kind?.show();
    planes && (planes.hidden = !selected().length || state().space === "2d");
  };
  const planes = isCut ? cutPlanes() : null;
  const content = h("div", { class: "tool-options" }, h("h3", {}, icon(tool.name, "s"), tool.label), kind?.el, body, planes);
  options = popover(owner, content, { side: isPhone() ? "top" : "right", gap: 10, label: `Options of ${tool.label}`, focus: false, testid: "tool-options", onclose: () => { options = null; stop(); } });
  options.tool = tool.name;
  const stop = onState(show);
  show();
}

/** Complete or partial, as two pictures. */
function cutKind(depth) {
  let last = 0.5;
  const picture = (deep) => `<svg viewBox="0 0 64 44" aria-hidden="true"><path class="a" d="${deep ? "M8 10h20v26H8zM36 14h20v26H36z" : "M8 10h21v14h6V10h21v26H8z"}"/><path class="b" d="M32 3v${deep ? 39 : 20}"/></svg>`;
  const buttons = [["Partial", false], ["Complete", true]].map(([label, deep]) => {
    const b = h("button", { type: "button", role: "radio", testid: `cut-${label.toLowerCase()}`, onclick: () => setField(depth(), deep ? 1 : last) }, label);
    b.insertAdjacentHTML("afterbegin", picture(deep));
    return b;
  });
  return {
    el: h("div", { class: "cut-kind", role: "radiogroup", "aria-label": "Depth of the cut" }, buttons),
    show: () => {
      const value = depth()?.value ?? 1;
      if (value < 1) last = value;
      setAttr(buttons[0], "aria-checked", value < 1);
      setAttr(buttons[1], "aria-checked", value >= 1);
    },
  };
}

/** Cuts the selection through its middle, for those who cannot or do not want to drag. */
function cutPlanes() {
  const cut = (axis) => {
    const values = inspect("tool").sections.flatMap((s) => s.fields);
    const depth = values.find((f) => f.icon === "cut")?.value;
    const kerf = values.find((f) => f.icon === "ruler")?.value;
    const place = inspect("object")?.sections.flatMap((s) => s.fields).find((f) => f.type === "vector" && f.icon === "move");
    if (!place) return toast("Select an object to cut", "info");
    const normal = [0, 0, 0].with(axis, 1);
    try {
      toast(run({ type: "cut", origin: place.value, normal, depth, kerf })?.message ?? "Cut", "good", { icon: "cut" });
    } catch (error) {
      toast(errorText(error), "bad");
    }
  };
  return h("div", { class: "planes" }, h("span", { text: "Through the middle, across" }), h("div", {}, ["X", "Y", "Z"].map((name, i) =>
    h("button", { type: "button", class: `btn axis-${name.toLowerCase()}`, text: name, "aria-label": `Cut across ${name}`, testid: `cut-${name.toLowerCase()}`, onclick: () => cut(i) }))));
}

/** The catalog: tiles in the colors of their groups. A click adds, dragging puts it somewhere. */
export function showCatalog(owner) {
  const search = h("input", { class: "input", type: "search", placeholder: "Search", "aria-label": "Search things to add" });
  const groups = catalog().groups.map((g) => h("section", { data: { group: g.id }, "aria-label": g.label },
    h("h3", {}, icon(g.icon, "s tint"), g.label),
    h("div", { class: "tiles" }, g.items.map((item) => tile(item, g)))));
  const nothing = h("p", { class: "empty", hidden: true, text: "Nothing has this name" });
  const box = h("div", { class: "catalog" }, h("label", { class: "search" }, icon("search", "s"), search), h("div", { class: "scroll" }, groups, nothing));
  search.addEventListener("input", () => {
    const q = search.value.trim().toLowerCase();
    for (const g of groups) {
      let left = 0;
      for (const t of g.querySelectorAll(".tile")) { t.hidden = !`${t.textContent} ${g.ariaLabel}`.toLowerCase().includes(q); left += !t.hidden; }
      g.hidden = !left;
    }
    nothing.hidden = groups.some((g) => !g.hidden);
  });
  search.addEventListener("keydown", (event) => event.key === "Enter" && box.querySelector(".tile:not([hidden])")?.click());
  const open = togglePopover(owner, box, { side: isPhone() ? "top" : "right", gap: 10, label: "Add", testid: "catalog", className: "pop-catalog", focus: !isPhone() });

  function tile(item, group) {
    const el = h("button", { type: "button", class: "tile", tip: item.hint || undefined, testid: `add-${item.id}` }, icon(item.icon, "l tint"), h("span", { text: item.label }));
    let dragged = false;
    el.addEventListener("click", () => { if (!dragged) { addKind(item.id); if (isPhone()) open.close(); } });
    el.addEventListener("pointerdown", (event) => {
      if (event.button || event.pointerType === "touch") return;
      dragged = false;
      let ghost = null;
      drag(event, {
        move: (x, y, e) => {
          if (!ghost && Math.hypot(x, y) < 6) return;
          dragged = true;
          ghost ??= open.el.appendChild(h("div", { class: "ghost", data: { group: group.id } }, icon(item.icon, "l tint")));
          ghost.style.translate = `${e.clientX}px ${e.clientY}px`;
          ghost.classList.toggle("ok", overView(e));
        },
        end: (_x, _y, e) => {
          ghost?.remove();
          if (dragged && overView(e)) { open.close(false); addAtPointer(item.id, e); }
          setTimeout(() => { dragged = false; });
        },
      });
    });
    return el;
  }
}
