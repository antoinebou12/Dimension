// Scenes and models in and out: files, links, and the last scenes that the browser keeps.
import { act, onState, run, selected, state, studio } from "./bridge.js";
import { $, bytes, copyText, count, debounce, download, errorText, h, painted } from "./dom.js";
import { icon } from "./icons.js";
import { dialog } from "./popover.js";
import { kept, keepRecent, remember, remembered } from "./store.js";
import { toast } from "./toast.js";
import { thumbnail } from "./viewport.js";

const LONGEST_LINK = 100_000;
export const fileName = (ending) => `${state().name.replace(/[^\p{L}\p{N}._-]+/gu, "-").replace(/^-+|-+$/g, "").toLowerCase() || "scene"}${ending}`;

const back = { label: "Undo", run: () => act({ type: "undo" }) };
export function newScene(space = state().space) {
  keep();
  if (act({ type: "new_scene", space })) toast("New scene", "good", { icon: "file", action: back });
}
export function openScene({ id, space }) {
  keep();
  return act({ type: "load_preset", name: id, space });
}
export function openRecent(entry) {
  keep();
  return act({ type: "load", json: JSON.parse(entry.json) });
}

function pickFiles(accept, multiple, then = read) {
  const input = h("input", { type: "file", accept, multiple, hidden: true, testid: "file-input" });
  input.addEventListener("change", () => { then([...input.files]); input.remove(); });
  input.addEventListener("cancel", () => input.remove());
  document.body.append(input);
  input.click();
}
const MODELS = ".glb,.gltf,.usda,.urdf,.obj,.stl,.ecs.json,.hdr";
export const openFile = () => pickFiles(`.json,${MODELS}`, false);
export const importFiles = () => pickFiles(MODELS, true);

export function exportProfile() {
  try {
    download(fileName(".profile.csv"), studio.exportFile("profile_csv", "{}"), "text/csv");
  } catch (error) {
    toast(errorText(error), "bad");
  }
}

export function importProfile() {
  const [target] = selected();
  const space = state().space;
  pickFiles(".csv", false, async ([file]) => {
    if (!file) return;
    try {
      if (!/\.csv$/i.test(file.name) || file.size > 12 * 1024 * 1024) throw new Error("Choose a CSV file up to 12 MiB.");
      const data = new Uint8Array(await file.arrayBuffer());
      if (!state().profile_csv || state().space !== space || selected()[0]?.id !== target.id) throw new Error("Select the original terrain and try again.");
      studio.importFile(file.name, data);
      toast("Imported terrain elevations", "good");
    } catch (error) {
      toast(errorText(error), "bad");
    }
  });
}

export function clearProfile() {
  const [{ id }] = selected();
  act(state().space === "2d" ? { type: "set_profile", id, samples: [] } : { type: "set_profile3d", id, heights: [] });
}

/** Bright places of a picture become high ones, in the selected terrain or in a new one. */
export const importHeights = () => pickFiles("image/*", false, async ([file]) => {
  const [most, relief, wide] = [257, 4, 24];
  try {
    const picture = await createImageBitmap(file);
    const shrink = Math.min(1, most / Math.max(picture.width, picture.height));
    const count = [picture.width, picture.height].map((n) => Math.max(2, Math.round(n * shrink)));
    const context = new OffscreenCanvas(...count).getContext("2d");
    context.drawImage(picture, 0, 0, ...count);
    const { data } = context.getImageData(0, 0, ...count);
    const light = (i) => (0.2126 * data[i] + 0.7152 * data[i + 1] + 0.0722 * data[i + 2]) / 255;
    const heights = Array.from({ length: count[0] * count[1] }, (_, i) => relief * light(4 * i));
    const land = selected().find((n) => n.kind === "terrain");
    const size = [wide, relief, (wide * count[1]) / count[0]];
    const fresh = [{ type: "add", kind: "terrain", set: { "shape.size": size } }];
    act({ type: "batch", label: "Terrain from picture", commands: [...(land ? [] : fresh), { type: "heights", id: land?.id ?? null, count, heights }] });
  } catch (error) {
    toast(`${file.name}: ${errorText(error)}`, "bad");
  }
});

/** Reads files one after the other, and says what came in and how long it took. */
export async function read(files) {
  for (const file of files) {
    const done = toast(`Reading ${file.name}, ${bytes(file.size)}`, "info", { icon: "spin", ms: Infinity });
    try {
      const data = new Uint8Array(await file.arrayBuffer());
      await painted();
      const isScene = /\.json$/i.test(file.name) && !/\.ecs\.json$/i.test(file.name);
      if (isScene) keep();
      const start = performance.now();
      const answer = isScene ? run({ type: "load", json: JSON.parse(new TextDecoder().decode(data)) }) : JSON.parse(studio.importFile(file.name, data) || "{}");
      const time = performance.now() - start;
      const text = answer?.message || (isScene ? `Opened ${file.name}` : `${file.name}: ${count(answer?.ids?.length)} objects`);
      toast(`${text} (${time < 1000 ? `${Math.max(1, Math.round(time))} ms` : `${(time / 1000).toFixed(1)} s`})`, "good", { icon: "import", ms: 6000 });
    } catch (error) {
      toast(`${file.name}: ${error instanceof SyntaxError ? "this is not a scene file" : errorText(error)}`, "bad");
    } finally {
      done();
    }
  }
}

export function listenForDrops() {
  const veil = h("div", { class: "drop", hidden: true, testid: "drop" }, h("div", {}, icon("import", "l"), h("b", { text: "Let go to open" }), h("span", { text: "Scenes, glTF, OBJ, STL, USD, HDR skies" })));
  $("app").append(veil);
  let depth = 0;
  const files = (event) => event.dataTransfer?.types.includes("Files");
  addEventListener("dragenter", (event) => { if (files(event)) { depth += 1; veil.hidden = false; } });
  addEventListener("dragleave", (event) => { if (files(event) && --depth <= 0) { depth = 0; veil.hidden = true; } });
  addEventListener("dragover", (event) => files(event) && event.preventDefault());
  addEventListener("drop", (event) => {
    if (!files(event)) return;
    event.preventDefault();
    depth = 0;
    veil.hidden = true;
    read([...event.dataTransfer.files]);
  });
}

export function saveScene() {
  try {
    download(fileName(".dimension.json"), studio.exportFile("json", "{}"), "application/json");
    toast(`Saved ${fileName(".dimension.json")}`, "good", { icon: "save" });
  } catch (error) {
    toast(errorText(error), "bad");
  }
}

const throughStream = async (data, stream) => new Uint8Array(await new Response(new Blob([data]).stream().pipeThrough(stream)).arrayBuffer());
function toLink(data) {
  let text = "";
  for (let i = 0; i < data.length; i += 0x8000) text += String.fromCharCode(...data.subarray(i, i + 0x8000));
  return btoa(text).replaceAll("+", "-").replaceAll("/", "_").replace(/=+$/, "");
}
const fromLink = (text) => Uint8Array.from(atob(text.replaceAll("-", "+").replaceAll("_", "/")), (c) => c.charCodeAt(0));

/** The whole scene in the part of the address after "#", which browsers do not send to a server. */
export async function shareScene() {
  try {
    const packed = toLink(await throughStream(new TextEncoder().encode(JSON.stringify(JSON.parse(studio.document()))), new CompressionStream("deflate-raw")));
    if (packed.length > LONGEST_LINK) throw new Error(`This scene is too large for a link (${bytes(packed.length)}). Save it as a file instead.`);
    const link = `${location.origin}${location.pathname}#s=${packed}`;
    try {
      await copyText(link);
    } catch {
      return showLink(link);
    }
    toast(`Link copied, ${bytes(link.length)}. The scene is in the link, not on a server.`, "good", { icon: "link", ms: 6000 });
  } catch (error) {
    toast(errorText(error), "bad");
  }
}

/** For browsers that do not let the page copy. */
function showLink(link) {
  const field = h("textarea", { class: "input", readOnly: true, rows: 5, "aria-label": "Link", testid: "share-link" });
  field.value = link;
  dialog({ title: "Copy this link", icon: "link", className: "link", testid: "share-dialog" }, h("div", { class: "body" }, h("p", { class: "note", text: "The browser does not let this page copy. Press Ctrl+C. The scene is in the link, not on a server." }), field));
  field.focus();
  field.select();
}

/** `own` tells whether the person changed something, and did not only open a scene. */
const open = { "3d": { id: 1, own: false }, "2d": { id: 2, own: false } };
const OPENED = ["Open scene", "New scene"];

/** Puts back what was open in both spaces. Returns the entries. */
async function restore(here) {
  const found = {};
  for (const space of ["3d", "2d"]) {
    const entry = await kept.read(space, here);
    if (!entry) continue;
    try {
      studio.restore(entry.json);
      open[space] = { id: entry.id, own: !!entry.own };
      found[space] = entry;
    } catch (error) {
      toast(`The last ${space.toUpperCase()} scene cannot be read: ${errorText(error)}`, "bad");
    }
  }
  return found;
}

/** Opens what the address asks for, or else what was open the last time. Returns false if there is neither. */
export async function openAddress(query) {
  const packed = /^#s=(.+)$/.exec(location.hash)?.[1];
  const plain = query.get("scene");
  const preset = query.get("start");
  const again = ["reload", "back_forward"].includes(performance.getEntriesByType("navigation")[0]?.type);
  const old = await restore(again);
  const asked = packed || plain || preset;
  if (Object.keys(old).length && (again || !asked)) {
    const last = remembered("space", "3d");
    act({ type: "space", space: old[last] ? last : Object.keys(old)[0] });
    if (!again) toast(`${state().name} is as you left it`, "good", { icon: "file", ms: 7000, action: { label: "New scene", run: () => newScene() } });
    return true;
  }
  if (!asked) return false;
  if (preset === "3d" || preset === "2d") {
    act({ type: "new_scene", space: preset });
  } else {
    let json = null;
    if (packed || plain) {
      try {
        const data = packed ? await throughStream(fromLink(packed), new DecompressionStream("deflate-raw")) : fromLink(plain);
        json = JSON.parse(new TextDecoder().decode(data));
      } catch {
        toast("This link holds no scene. Perhaps a part of it is missing.", "bad");
        return true;
      }
    }
    if (!act(json ? { type: "load", json } : { type: "load_preset", name: preset })) return true;
  }
  // The scene that was here before is not lost.
  const before = old[state().space];
  if (before?.own) {
    keepRecent(before);
    toast(`Your scene ${before.name} is in File, Recent`, "info", { icon: "clock", ms: 7000, action: { label: "Open it", run: () => openRecent(before) } });
  }
  return true;
}

let warned = false;
const pending = new Set();
/** Keeps the scenes that changed, for a reload and for the next visit. */
async function keep() {
  const spaces = [...pending];
  pending.clear();
  for (const space of spaces) {
    try {
      const here = state();
      const json = studio.document(space);
      const name = space === here.space ? here.name : JSON.parse(json).name;
      const entry = { ...open[space], space, name, json, when: Date.now() };
      if (entry.own) keepRecent({ ...entry, picture: space === here.space ? thumbnail() : null });
      if (await kept.write(entry) || warned) continue;
      warned = true;
      toast("This scene is too large for the browser to keep. Save it as a file.", "info", { icon: "save", action: { label: "Save", run: saveScene }, ms: 10_000 });
    } catch (error) {
      console.warn("The scene was not kept", error);
    }
  }
}
export function autosave() {
  const later = debounce(1000, keep);
  const seen = {};
  onState((s, changed) => {
    if (changed("space")) remember("space", s.space);
    // A space that was opened by a link has changes at the first look.
    if (seen[s.space] === undefined ? s.can_undo : seen[s.space] !== s.edits) {
      pending.add(s.space);
      if (OPENED.includes(s.undo_label)) open[s.space] = { id: Date.now(), own: false };
      else if (s.can_undo) open[s.space].own = true;
    }
    seen[s.space] = s.edits;
    if (pending.size) later();
  });
  addEventListener("pagehide", keep);
  addEventListener("visibilitychange", () => document.hidden && keep());
}
