// The tools on the left: what the pointer does, its options, and the catalog of things to add.
import { act, catalog, studio, inspect, onState, run, selected, setField, state } from "./bridge.js";
import { TOOLS, addKind } from "./commands.js";
import { $, drag, errorText, h, isPhone, setAttr } from "./dom.js";
import { fieldList } from "./fields.js";
import { icon } from "./icons.js";
import { popover, togglePopover } from "./popover.js";
import { toast } from "./toast.js";
import { addAtPointer, local, overView, pick } from "./viewport.js";

import { applyFinish, demoList, finishes, showDemo } from "./playground.js";

let options = null;

export function buildShelf() {
  const add = h("button", { type: "button", class: "tool add", "aria-label": "Add", tip: "Add objects, scenes and materials", "aria-haspopup": "dialog", "aria-expanded": "false", testid: "add", onclick: () => showCatalog(add) }, icon("plus"));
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
  const groups = [];
  const list = h("div", { class: "scroll" });
  const hint = h("p", { class: "mix-hint" });
  const offset = h("div", { class: "mix-offset" }, [...(state().space === "3d" ? "XYZ" : "XY")].map((axis) =>
    h("label", {}, axis, h("input", { type: "number", step: "any", value: "0", "aria-label": axis + " offset", class: "input" }))));
  const tabs = ["Objects", "Scenes", "Materials", "Demos"].map((name) =>
    h("button", { type: "button", text: name, testid: "catalog-" + name.toLowerCase(), onclick: () => change(name) }));
  let mode;
  async function change(name) {
    mode = name;
    for (const tab of tabs) setAttr(tab, "aria-pressed", tab.textContent === name);
    search.value = "";
    offset.hidden = name !== "Scenes";
    hint.hidden = name === "Objects";
    groups.length = 0;
    list.replaceChildren();
    const { presets, scenarios } = catalog();
    let sections;
    if (name === "Objects") sections = catalog().groups;
    if (name === "Scenes") {
      hint.textContent = "Add a scene to this world. Set its offset in metres or drag it into place.";
      sections = [["Presets", presets], ["Scenarios", scenarios]].map(([label, items]) => ({
        id: "scene", label, icon: "cube", items: items.filter((item) => item.space === state().space),
      }));
    }
    if (name === "Materials") {
      hint.textContent = "Tap to apply to the selection or drag onto a body.";
      sections = [{ id: "finish", label: "Physical materials", icon: "material", items: finishes() }];
    }
    if (name === "Demos") {
      hint.textContent = "Loading demos…";
      try {
        const items = await demoList();
        if (mode !== name || !box.isConnected || groups.length) return;
        hint.textContent = "Run a separate demo beside Studio. Use Scenes for shared physics.";
        sections = [{ id: "demo", label: "Website demos", icon: "play", items }];
      } catch {
        if (mode === name) hint.textContent = "Could not load the website demo list. Reopen this tab to retry.";
        return;
      }
    }
    for (const g of sections) {
      if (!g.items.length) continue;
      groups.push(h("section", { data: { group: g.id }, "aria-label": g.label },
        h("h3", {}, icon(g.icon, "s tint"), g.label),
        h("div", { class: "tiles" }, g.items.map((item) => tile(item, g)))));
    }
    list.replaceChildren(...groups, nothing);
    list.scrollTop = 0;
    search.dispatchEvent(new Event("input"));
    open?.place();
  }
  const nothing = h("p", { class: "empty", hidden: true, text: "Nothing has this name" });
  const box = h("div", { class: "catalog" }, h("label", { class: "search" }, icon("search", "s"), search), h("div", { class: "mix-tabs" }, tabs), hint, offset, list);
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

  if (!open) return;
  change("Objects");

  function use(item, event) {
    if (mode === "Objects") {
      if (event) addAtPointer(item.id, event);
      else addKind(item.id);
      return;
    }
    if (mode === "Demos") return showDemo(item);
    if (mode === "Materials") {
      if (event) pick(event);
      return applyFinish(item);
    }
    const at = event ? [...studio.place(...local(event))] : [...offset.querySelectorAll("input")].map((i) => i.valueAsNumber);
    if (!event && at.length === 2) at.push(0);
    if (at.length !== 3 || !at.every(Number.isFinite)) return toast("Choose a position on the ground or enter a number for each offset.", "bad");
    const result = act({ type: "mix_preset", name: item.id, offset: at });
    if (result && !event) act({ type: "view", name: "home" });
  }

  function tile(item, group) {
    const el = h("button", { type: "button", class: "tile", tip: item.hint || undefined, testid: `${mode === "Objects" ? "add" : group.id}-${item.id}` }, icon(item.icon, "l tint"), h("span", { text: item.label }));
    let dragged = false;
    el.addEventListener("click", () => { if (!dragged) { use(item); if (mode !== "Objects" || isPhone()) open.close(); } });
    el.addEventListener("pointerdown", (event) => {
      if (event.button || mode === "Demos" || !event.isPrimary) return;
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
          if (dragged && e.type === "pointerup" && !open.el.contains(document.elementFromPoint(e.clientX, e.clientY)) && overView(e)) { open.close(false); use(item, e); }
          setTimeout(() => { dragged = false; });
        },
      });
    });
    return el;
  }
}
