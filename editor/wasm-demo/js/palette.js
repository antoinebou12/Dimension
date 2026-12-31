// Ctrl+K: every command, every thing to add and every scene in one list.
import { catalog } from "./bridge.js";
import { COMMANDS, addKind, item } from "./commands.js";
import { h, setAttr } from "./dom.js";
import { openScene } from "./files.js";
import { icon } from "./icons.js";
import { dialog } from "./popover.js";

function all() {
  const commands = Object.keys(COMMANDS).filter((n) => n !== "palette").map((n) => [n, item(n)]).filter(([, i]) => i && !i.disabled)
    .map(([, i]) => ({ ...i, part: "Command" }));
  const things = catalog().groups.flatMap((g) => g.items.map((i) => ({ label: `Add ${i.label.toLowerCase()}`, icon: i.icon, group: g.id, part: g.label, run: () => addKind(i.id) })));
  const scenes = (list, part) => catalog()[list].map((p) => ({ label: `Open ${p.label}`, icon: p.icon, part: `${p.space.toUpperCase()} ${part}`, space: p.space, run: () => openScene(p) }));
  return [...commands, ...things, ...scenes("presets", "scene"), ...scenes("scenarios", "scenario")];
}

/** Higher is better, 0 is no match: the start of a word beats the middle, and letters may be left out. */
function score(text, query) {
  if (!query) return 1;
  const t = text.toLowerCase();
  const at = t.indexOf(query);
  if (at >= 0) return (at === 0 || t[at - 1] === " " ? 100 : 60) - at * 0.1 - t.length * 0.05;
  let from = 0;
  for (const c of query) {
    from = t.indexOf(c, from) + 1;
    if (!from) return 0;
  }
  return 10 - from * 0.05;
}

export function showPalette() {
  if (document.querySelector("dialog.palette")) return;
  const items = all();
  const input = h("input", { type: "text", role: "combobox", placeholder: "Search a command, an object or a scene", "aria-label": "Find a command", "aria-expanded": "true", "aria-controls": "palette-list", autocomplete: "off", spellcheck: false, testid: "palette-input" });
  const list = h("ul", { id: "palette-list", role: "listbox", "aria-label": "Commands" });
  let at = 0;
  let found = [];
  const window = dialog({ title: "Search", className: "palette", testid: "palette" }, h("label", { class: "palette-search" }, icon("search"), input), list);

  const mark = (next) => {
    at = Math.min(found.length - 1, Math.max(0, next));
    [...list.children].forEach((el, i) => setAttr(el, "aria-selected", i === at));
    list.children[at]?.scrollIntoView({ block: "nearest" });
    input.setAttribute("aria-activedescendant", list.children[at]?.id ?? "");
  };
  const choose = (i) => {
    window.close();
    i?.run();
  };
  const show = () => {
    const query = input.value.trim().toLowerCase();
    found = items.map((i) => [score(i.label, query) || score(`${i.part} ${i.label}`, query) * 0.5, i]).filter(([s]) => s > 0).sort((a, b) => b[0] - a[0]).slice(0, 60).map(([, i]) => i);
    list.replaceChildren(...found.map((i, k) => h("li", { role: "option", id: `palette-${k}`, data: { ...(i.group && { group: i.group }), ...(i.space && { of: i.space }) }, onclick: () => choose(i), onpointermove: () => at !== k && mark(k) },
      icon(i.icon, i.group ? "tint" : ""), h("span", { text: i.label }), h("small", { text: i.part }), i.keys && h("kbd", { text: i.keys }))));
    if (!found.length) list.append(h("li", { class: "empty", text: "Nothing has this name" }));
    mark(0);
  };
  input.addEventListener("input", show);
  input.addEventListener("keydown", (event) => {
    const step = { ArrowDown: 1, ArrowUp: -1, PageDown: 8, PageUp: -8 }[event.key];
    if (step) mark(at + step);
    else if (event.key === "Enter") choose(found[at]);
    else return;
    event.preventDefault();
  });
  show();
  input.focus();
}
