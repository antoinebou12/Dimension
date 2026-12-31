// The export window: a card per format, its options, and the real size of the file.
import { catalog, state, studio } from "./bridge.js";
import { bytes, copyText, debounce, download, errorText, h, painted, setAttr, setText } from "./dom.js";
import { createField, segmented } from "./fields.js";
import { fileName } from "./files.js";
import { icon } from "./icons.js";
import { showOffline } from "./offline.js";
import { dialog } from "./popover.js";
import { remember, remembered } from "./store.js";
import { toast } from "./toast.js";
import { pictureOfView } from "./viewport.js";

/** What a format can take, and whether people can read it. */
const FORMATS = {
  json: { ending: ".dimension.json", text: true },
  glb: { ending: ".glb", options: ["animation", "textures", "selection"] },
  usda: { ending: ".usda", text: true, options: ["animation", "selection"] },
  usdz: { ending: ".usdz", options: ["animation", "textures", "selection"] },
  ecs: { ending: ".ecs.json", text: true, options: ["textures", "selection"] },
  obj: { ending: ".zip", options: ["textures", "selection"] },
  stl: { ending: ".stl", options: ["selection"] },
  csv: { ending: ".csv", text: true, options: ["selection"] },
  png: { ending: ".png", picture: true },
};
const about = (id) => FORMATS[id] ?? { ending: `.${id}`, options: ["animation", "textures", "selection"] };

export function showExport() {
  const formats = catalog().formats;
  const options = { animation: true, fps: 30, textures: true, texture_size: 1024, selection: false, ...remembered("export", {}) };
  let format = formats.find((f) => f.id === remembered("format")) ?? formats.find((f) => f.id === "glb") ?? formats[0];
  let file = null;
  let asked = 0;

  const cards = formats.map((f) => h("button", { type: "button", role: "radio", class: "format", testid: `format-${f.id}`, onclick: () => choose(f) },
    icon(f.icon, "l"), h("b", { text: f.label }), h("span", { text: f.hint })));
  const list = h("div", { class: "formats", role: "radiogroup", "aria-label": "Format" }, cards);
  const offline = state().space === "3d" && h("button", { type: "button", class: "btn", testid: "export-offline", tip: "With the path tracer, here or as a command for all cores", onclick: () => { window.close(); showOffline(); } }, icon("offline", "s"), "Render offline…");
  list.addEventListener("keydown", (event) => {
    const by = { ArrowRight: 1, ArrowDown: 1, ArrowLeft: -1, ArrowUp: -1 }[event.key];
    if (!by) return;
    event.preventDefault();
    const next = cards[(cards.indexOf(document.activeElement) + by + cards.length) % cards.length];
    next.click();
    next.focus();
  });
  const fields = h("div", { class: "fields" });
  const title = h("h3");
  const size = h("output", { class: "num", testid: "export-size" });
  const save = h("button", { type: "button", class: "btn primary", testid: "export-download", onclick: () => deliver((name, data) => { download(name, data); toast(`Saved ${name}, ${bytes(data.byteLength ?? data.size)}`, "good", { icon: "download" }); }) }, icon("download", "s"), "Download");
  const copy = h("button", { type: "button", class: "btn", testid: "export-copy", onclick: () => deliver(async (_name, data) => { await copyText(new TextDecoder().decode(data)); toast(`Copied ${bytes(data.byteLength)}`, "good", { icon: "copy" }); }) }, icon("copy", "s"), "Copy");

  const window = dialog({ title: "Export", icon: "export", className: "export", testid: "export-dialog", onclose: () => { asked = -1; } },
    h("div", { class: "body" }, list, h("section", { class: "export-options" }, title, fields)),
    h("footer", {}, h("div", { class: "file-size" }, icon("file", "s"), size), h("span", { class: "grow" }), offline, copy, save));

  const set = (key, value) => {
    options[key] = value;
    remember("export", options);
    show();
  };
  const row = (path, type, label, name, more = {}) => createField({ path, type, label, icon: name, value: options[path], ...more }, (v) => set(path, v)).el;
  const choice = (path, label, name, values, unit) => {
    const seg = segmented({ value: options[path], label, items: values.map((v) => ({ value: v, label: String(v) })), onchange: (v) => set(path, v) });
    return h("div", { class: "field f-choice" }, h("div", { class: "head" }, h("span", { class: "label" }, icon(name, "s"), h("span", { text: label }), h("small", { text: unit }))), seg.el);
  };
  function show() {
    cards.forEach((c, i) => { const on = formats[i] === format; setAttr(c, "aria-checked", on); c.tabIndex = on ? 0 : -1; });
    const { options: can = [], text } = about(format.id);
    const { frames, duration } = state().timeline;
    setText(title, format.label);
    copy.hidden = !text;
    fields.replaceChildren(...[
      can.includes("animation") && row("animation", "toggle", "Animation", "timeline", { hint: "The recording as keyframes" }),
      can.includes("animation") && options.animation && !frames && h("p", { class: "note", text: "Nothing is recorded yet. Press play first, or export the scene as it stands." }),
      can.includes("animation") && options.animation && !!frames && h("p", { class: "note", text: `${duration.toFixed(1)} seconds are recorded.` }),
      can.includes("animation") && options.animation && !!frames && choice("fps", "Rate", "fps", [12, 24, 30, 60], "per second"),
      can.includes("textures") && row("textures", "toggle", "Textures", "texture"),
      can.includes("textures") && options.textures && choice("texture_size", "Size of a texture", "image", [256, 512, 1024, 2048], "px"),
      can.includes("selection") && state().selection.length > 0 && row("selection", "toggle", `Only the ${state().selection.length} selected`, "select"),
      !can.length && h("p", { class: "note", text: format.hint }),
    ].filter(Boolean));
    file = null;
    setText(size, "Measuring");
    save.disabled = copy.disabled = true;
    measure();
  }
  function choose(f) {
    format = f;
    remember("format", f.id);
    show();
  }
  const measure = debounce(120, async () => {
    const mine = ++asked;
    await painted();
    if (mine !== asked) return;
    try {
      const { picture, options: can = [] } = about(format.id);
      const wanted = { animation: options.animation, fps: options.fps, textures: options.textures, texture_size: options.texture_size, selection: options.selection && state().selection.length > 0 };
      const made = picture ? await pictureOfView() : studio.exportFile(format.id, JSON.stringify(can.length ? wanted : {}));
      if (mine !== asked) return;
      file = made;
      setText(size, bytes(file.byteLength ?? file.size));
      save.disabled = copy.disabled = false;
    } catch (error) {
      if (mine !== asked) return;
      setText(size, "No file");
      toast(errorText(error), "bad");
    }
  });
  async function deliver(how) {
    try {
      await how(fileName(about(format.id).ending), file);
    } catch (error) {
      toast(errorText(error), "bad");
    }
  }
  show();
  cards[formats.indexOf(format)].focus();
  return window;
}
