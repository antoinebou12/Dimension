// Textures from noise: tiles in the material tab, and a window to change a recipe with a live picture.
import { act, catalog, fieldsOf, studio } from "./bridge.js";
import { errorText, h, iconButton, paint, setAttr } from "./dom.js";
import { createField } from "./fields.js";
import { icon } from "./icons.js";
import { makeSection } from "./inspector.js";
import { dialog } from "./popover.js";
import { toast } from "./toast.js";

const pictures = new Map();
/** Canvas with a recipe, or its icon if Rust cannot make it. */
export function texturePicture(recipe, size, name = "texture") {
  const key = `${size}|${JSON.stringify(recipe)}`;
  if (!pictures.has(key)) {
    try {
      if (pictures.size > 200) pictures.clear();
      pictures.set(key, studio.texturePixels(JSON.stringify(recipe), size));
    } catch {
      return icon(name, "l");
    }
  }
  return paint(h("canvas", { class: "texture", "aria-hidden": "true" }), pictures.get(key), size, size);
}
const kindOf = (recipe) => recipe?.kind ?? recipe?.id;
const inUse = () => fieldsOf("material").find((f) => f.type === "texture");

/** Section of the material tab: one tile per recipe. */
export function textureTiles() {
  const section = makeSection("material/+", { id: "textures", label: "Texture from noise", icon: "noise" });
  const items = catalog().textures;
  const tiles = items.map((item) => h("button", { type: "button", class: "texture-tile", "aria-label": item.label, tip: item.label, "aria-pressed": "false", testid: `texture-${item.id}`, onclick: () => {
    const used = inUse()?.value;
    if (kindOf(used) === item.id) showTexture(used);
    else act({ type: "texture", recipe: item.recipe });
  } }, h("span", { text: item.label })));
  const edit = h("button", { type: "button", class: "btn", testid: "texture-edit", onclick: () => showTexture(inUse()?.value ?? items[0].recipe) }, icon("settings", "s"), "Change the recipe");
  const off = h("button", { type: "button", class: "btn quiet", text: "No texture", onclick: () => act({ type: "set", id: inUse().id, path: inUse().path, value: null }) });
  section.inner.append(h("div", { class: "texture-tiles" }, tiles), h("div", { class: "row" }, edit, off));
  // The pictures take a moment, so they come one by one after the panel is there.
  const later = (i) => {
    if (!tiles[i]) return;
    tiles[i].prepend(texturePicture(items[i].recipe, 64, items[i].icon));
    requestAnimationFrame(() => later(i + 1));
  };
  requestAnimationFrame(() => later(0));
  return { ...section, update: () => {
    const used = kindOf(inUse()?.value);
    items.forEach((item, i) => setAttr(tiles[i], "aria-pressed", item.id === used));
    off.hidden = !used;
  } };
}

const at = (recipe, path) => path.split(".").reduce((v, key) => v?.[key], recipe);
function changed(recipe, path, value) {
  const next = structuredClone(recipe);
  const keys = path.split(".");
  const last = keys.pop();
  keys.reduce((v, key) => v[key], next)[last] = value;
  return next;
}

/** Window with the picture on the left and the recipe on the right. */
export function showTexture(start) {
  let recipe = structuredClone(start);
  let item = catalog().textures.find((t) => t.id === kindOf(recipe)) ?? catalog().textures[0];
  const stage = h("div", { class: "texture-stage" });
  const fields = h("div", { class: "fields" });
  const kinds = h("div", { class: "texture-tiles", role: "listbox", "aria-label": "Recipes" }, catalog().textures.map((t) => h("button", {
    type: "button", class: "texture-tile", role: "option", data: { id: t.id }, onclick: () => { item = t; recipe = structuredClone(t.recipe); build(); draw(); },
  }, texturePicture(t.recipe, 64, t.icon), h("span", { text: t.label }))));
  let waiting = 0;
  const draw = () => {
    cancelAnimationFrame(waiting);
    waiting = requestAnimationFrame(() => {
      const picture = texturePicture(recipe, 256, item.icon);
      stage.style.backgroundImage = picture.toDataURL ? `url(${picture.toDataURL()})` : "";
      stage.replaceChildren(...(picture.toDataURL ? [] : [picture]));
    });
  };
  const build = () => {
    for (const k of kinds.children) setAttr(k, "aria-selected", k.dataset.id === item.id);
    fields.replaceChildren(...(item.fields ?? []).map((f) => {
      const row = createField({ ...f, value: at(recipe, f.path), default: at(item.recipe, f.path) }, (value) => {
        recipe = changed(recipe, f.path, value);
        row.update({ ...f, value, default: at(item.recipe, f.path) });
        draw();
      });
      return row.el;
    }));
  };
  const seed = () => item.fields?.find((f) => /seed/i.test(f.path));
  const dice = iconButton("noise", "Another seed", () => { recipe = changed(recipe, seed().path, Math.floor(Math.random() * 1000)); build(); draw(); }, { hidden: !seed() });
  const window = dialog({ title: "Texture from noise", icon: "texture", className: "texture-window", testid: "texture-window" },
    h("div", { class: "body" }, h("div", {}, stage, kinds), h("div", { class: "scroll" }, fields)),
    h("footer", {}, dice, h("span", { class: "grow" }), h("button", { type: "button", class: "btn primary", testid: "texture-apply", onclick: () => {
      if (act({ type: "texture", recipe })) window.close();
    } }, icon("check", "s"), "Put it on the object")));
  build();
  draw();
}

/** The field type `texture` of the inspector. */
export function textureField(field) {
  let value = field.value;
  const holder = h("button", { type: "button", class: "texture-field", "aria-label": "Change the texture", onclick: () => value && showTexture(value) });
  const show = (f) => {
    if (JSON.stringify(f.value) === holder.dataset.now) return;
    value = f.value;
    holder.dataset.now = JSON.stringify(value);
    holder.disabled = !value;
    try {
      holder.replaceChildren(value ? texturePicture(value, 64) : icon("texture"), h("span", { text: value ? catalog().textures.find((t) => t.id === kindOf(value))?.label ?? "Texture" : "None" }));
    } catch (error) {
      toast(errorText(error), "bad");
    }
  };
  show(field);
  return { el: holder, update: show };
}
