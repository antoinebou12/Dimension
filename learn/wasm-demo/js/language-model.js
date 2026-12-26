// The two models of the page about language models: one learns while you watch, one is ready.

let live = null;
let trained = null;

/** The model that the first demo trains. The second demo can look inside of the same one. */
export const liveModel = ({ StoryModel }) => (live ??= new StoryModel());

/** Forgets everything that the live model has learned. */
export function newLiveModel({ StoryModel }) {
  live?.free();
  return (live = new StoryModel());
}

/** A copy of the model that has finished its training. Its weights are in a file of 8-bit numbers. */
export const trainedModel = ({ StoryModel }) =>
  (trained ??= (async () => {
    const answer = await fetch(new URL("../language-model/weights.bin", import.meta.url));
    if (!answer.ok) throw new Error(`The weights could not be loaded (${answer.status})`);
    const model = new StoryModel();
    model.load(new Uint8Array(await answer.arrayBuffer()));
    return model;
  })());

/** A letter as people read it: a space and a line end need a sign. */
export const sign = (letter) => ({ " ": "␣", "\n": "↵" })[letter] ?? letter;
