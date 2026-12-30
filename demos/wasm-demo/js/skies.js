// The sky that all demos of the page about HDR lighting share.

import { choice, h } from "./ui.js";

const followers = new Set();
let current = null;

/** Shows a new sky in all demos, and then frees the old one. */
function show(next) {
  const old = current;
  current = next;
  for (const follow of followers) follow(next);
  old?.sky.free();
}

/** Buttons for the presets. Calls `follow({ id, name, sky })` for the present sky and each later one. */
export function skies(root, { HdrSky }, follow) {
  const all = HdrSky.presets();
  const presets = [];
  for (let i = 0; i < all.length; i += 2) presets.push([all[i], all[i + 1]]);
  const names = new Map(presets);
  if (!current) current = { id: "day", name: names.get("day"), sky: new HdrSky("day") };
  const row = choice(root, "Sky", presets, current.id, (id) => show({ id, name: names.get(id), sky: new HdrSky(id) }));
  const change = (next) => {
    row.value = next.id;
    follow(next);
  };
  followers.add(change);
  return () => change(current);
}

/** A place to drop a `.hdr` file, or to pick one. The file stays in the browser. */
export function dropZone(root, { HdrSky }) {
  const say = h("span", {}, "or drop it here. It stays on your computer.");
  const input = h("input", { type: "file", accept: ".hdr", id: "sky-file" });
  const zone = h("div", { class: "drop-file" }, h("label", { for: "sky-file" }, "Open an .hdr file"), input, say);
  const open = async (file) => {
    if (!file) return;
    try {
      const sky = HdrSky.fromFile(new Uint8Array(await file.arrayBuffer()));
      show({ id: "file", name: file.name, sky });
      say.textContent = `${file.name} now lights all demos on this page.`;
      zone.dataset.state = "done";
    } catch (error) {
      say.textContent = `${file.name}: ${error.message ?? error}`;
      zone.dataset.state = "failed";
    }
  };
  input.addEventListener("change", () => open(input.files[0]));
  zone.addEventListener("dragover", (e) => {
    e.preventDefault();
    zone.dataset.state = "over";
  });
  zone.addEventListener("dragleave", () => (zone.dataset.state = ""));
  zone.addEventListener("drop", (e) => {
    e.preventDefault();
    open(e.dataTransfer.files[0]);
  });
  root.append(zone);
}
