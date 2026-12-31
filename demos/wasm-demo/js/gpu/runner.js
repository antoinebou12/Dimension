// Runs a simulation of the engine on the card. Rust decides what happens, and this file only does it.

const all = (count, make) => Array.from({ length: count }, (_, i) => make(i));

export class Runner {
  /**
   * `lab` is a scene from Rust. Its `plan()` names the buffers and the kernels, `step()` gives the
   * passes to run, and `writes()` what has to change on the card before.
   */
  static async create(card, lab) {
    const plan = lab.plan();
    const roles = all(plan.buffers, (i) => plan.role(i));
    const buffers = roles.map((role, i) => {
      const content = plan.content(i);
      return card.buffer(content.length ? content : plan.bytes(i), role);
    });
    const kernels = await Promise.all(all(plan.kernels, (i) => card.kernel(plan.shader(i), plan.entry(i), byGroup(plan.bindings(i), buffers))));
    plan.free();
    return Object.assign(new Runner(), { card, lab, buffers, kernels, calls: buffers[roles.indexOf("calls")], gone: false });
  }

  /** One step. `hand` is what the user does in it, if the scene wants to know. */
  step(timed, ...hand) {
    const passes = this.lab.step(...hand);
    this.send();
    this.card.submit(this.kernels, passes, this.calls, timed);
  }

  send() {
    const words = this.lab.writes();
    for (let i = 0; i < words.length; ) {
      const [buffer, at, count] = words.subarray(i, i + 3);
      this.card.write(this.buffers[buffer], words.subarray(i + 3, i + 3 + count), 4 * at);
      i += 3 + count;
    }
  }

  /**
   * Copies buffers back and calls `use` with their bytes. Resolves to what it returns, or to null if
   * the simulation is over by then. Only inside of `use` it is sure that `lab` still exists.
   */
  async read(numbers, use) {
    const contents = await Promise.all(numbers.map((i) => this.card.read(this.buffers[i])));
    return this.gone ? null : use(...contents);
  }

  destroy() {
    this.gone = true;
    for (const buffer of this.buffers) buffer.destroy();
    this.lab.free();
  }
}

/** Bindings by group, from a flat list of `group, place, how many buffers, their numbers`. */
function byGroup(flat, buffers) {
  const groups = [];
  for (let i = 0; i < flat.length; ) {
    const [group, at, count] = flat.subarray(i, i + 3);
    (groups[group] ??= []).push({ at, buffers: Array.from(flat.subarray(i + 3, i + 3 + count), (b) => buffers[b]) });
    i += 3 + count;
  }
  return groups;
}
