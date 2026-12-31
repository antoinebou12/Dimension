// Live GPU playback. Only one readback can be outstanding for a desk.
import { toast } from "./toast.js";
import { errorText } from "./dom.js";

let active;

export function stopGpu() {
  const old = active;
  active = null;
  old?.runner?.destroy();
}

function fail(session, error) {
  if (session !== active) return;
  stopGpu();
  session.pause();
  toast(errorText(error), "bad");
}

export async function startGpu(studio, pause) {
  stopGpu();
  const session = active = { pause };
  let lab;
  try {
    lab = studio.gpuRigid();
    const [{ openCard }, { Runner }] = await Promise.all([
      import("../../demos/js/gpu/device.js"),
      import("../../demos/js/gpu/runner.js"),
    ]);
    const card = await openCard();
    if (!card || card.lost) throw new Error(card?.lost || "GPU playback needs WebGPU hardware.");
    if (session !== active) return;
    const runner = await Runner.create(card, lab);
    lab = null;
    if (session !== active) return runner.destroy();
    session.runner = runner;
    session.outputs = Array.from(runner.lab.results());
    toast("Playing on GPU (" + card.name + ")");
  } catch (error) {
    fail(session, error);
  } finally {
    lab?.free();
  }
}

export function tickGpu(studio, ms, playing) {
  if (!playing) stopGpu();
  const session = active;
  if (!session) return studio.tick(ms);
  try {
    const due = studio.gpuDue(ms);
    const runner = session.runner;
    if (due && runner && !session.busy) {
      if (runner.card.lost) throw new Error(runner.card.lost);
      session.busy = true;
      runner.step(false);
      runner.read(session.outputs, (poses, found) => {
        if (session !== active) return;
        if (runner.card.lost) throw new Error(runner.card.lost);
        session.contacts = studio.gpuAccept(runner.lab, new Float32Array(poses), new Uint32Array(found));
        session.busy = false;
      }).catch((error) => fail(session, error));
    }
  } catch (error) {
    fail(session, error);
  }
  return true;
}

export const gpuStats = () => active ? { gpu: true, gpu_contacts: active.contacts ?? 0 } : {};
