// Below the picture of the render window: the same picture, or an animation, from the program
// dimension-render. It uses all cores, and the command follows every setting.
import { state, studio } from "./bridge.js";
import { bytes, copyText, download, errorText, h, setText } from "./dom.js";
import { createField, segmented } from "./fields.js";
import { fileName, saveScene } from "./files.js";
import { icon } from "./icons.js";
import { remember, remembered } from "./store.js";
import { toast } from "./toast.js";

const RATES = [24, 30, 60];

export function offlineProgram() {
  const { frames, duration } = state().timeline;
  const wanted = { animation: false, fps: 30, ...remembered("offline-program", {}), seconds: Math.max(1, Math.round(duration) || 5), recording: false };
  const recorded = frames > 1;

  const code = h("code", { testid: "offline-command", tabIndex: 0, "aria-label": "Command" });
  const names = () => {
    const file = fileName(wanted.recording ? ".dimshot" : ".dimension.json");
    return { file, output: wanted.animation ? `${fileName("")}-frames/` : fileName(".png") };
  };
  const show = () => {
    const { file, output } = names();
    const count = wanted.animation ? Math.round(wanted.seconds * wanted.fps) : undefined;
    setText(code, studio.offlineCommand(file, output, count, wanted.fps));
    rate.el.hidden = length.el.hidden = !wanted.animation;
  };
  const set = (key, value) => {
    wanted[key] = value;
    remember("offline-program", { animation: wanted.animation, fps: wanted.fps });
    for (const [name, part] of Object.entries({ animation: kind, fps: rate, recording: source })) part.set(wanted[name]);
    show();
  };
  const kind = segmented({ value: wanted.animation, label: "What to render", items: [{ value: false, label: "Picture", icon: "image" }, { value: true, label: "Animation", icon: "film" }], onchange: (v) => set("animation", v) });
  const rate = segmented({ value: wanted.fps, label: "Pictures per second", items: RATES.map((v) => ({ value: v, label: String(v), hint: "Pictures per second" })), onchange: (v) => set("fps", v) });
  const source = segmented({ value: wanted.recording, label: "What to save", items: [{ value: false, label: "Scene", icon: "file", hint: "Small. The program simulates it again" }, { value: true, label: "Recording", icon: "record", hint: "Large. Shows exactly what was recorded" }], onchange: (v) => set("recording", v) });
  source.el.hidden = !recorded;
  const time = () => ({ path: "seconds", type: "number", label: "Seconds", icon: "clock", value: wanted.seconds, min: 0.1, max: 600, step: 0.1 });
  const length = createField(time(), (v) => { set("seconds", v); length.update(time()); });

  const save = () => {
    if (!wanted.recording) return saveScene();
    try {
      const data = studio.offlineFilm();
      download(names().file, data);
      toast(`Saved ${names().file}, ${bytes(data.byteLength)}`, "good", { icon: "download" });
    } catch (error) {
      toast(errorText(error), "bad");
    }
  };
  const copy = async () => {
    try {
      await copyText(code.textContent);
      toast("Copied the command. Run it in the folder of the saved file.", "good", { icon: "copy" });
    } catch (error) {
      toast(errorText(error), "bad");
    }
  };
  const el = h("section", { class: "offline-program", testid: "offline-program" },
    h("h3", {}, icon("cpu", "s"), "On all cores of this computer, with ", h("a", { href: "https://github.com/antoinebou12/Dimension/blob/main/docs/offline-rendering.md", target: "_blank", rel: "noopener", text: "dimension-render" })),
    h("div", { class: "row" }, kind.el, length.el, rate.el, source.el),
    h("div", { class: "row command" }, code,
      h("button", { type: "button", class: "btn", testid: "offline-copy", onclick: copy }, icon("copy", "s"), "Copy"),
      h("button", { type: "button", class: "btn", testid: "offline-file", onclick: save }, icon("download", "s"), "Save file")));
  return { el, show };
}
