// The graphics card through WebGPU: buffers, compute shaders, and numbers that come back.

export const NEED = "This part runs on the graphics card and needs a browser with WebGPU, for example a new Chrome, Edge or Safari. The other demos on this page work without it.";

let card;
/** The card, or null if this browser has none for us. All demos of a page share it. */
export const openCard = () => (card ??= open().catch((error) => (console.warn(error), null)));

async function open() {
  const adapter = await navigator.gpu?.requestAdapter();
  // A fallback is the processor that plays a graphics card, far too slow for this.
  if (!adapter || (adapter.info?.isFallbackAdapter ?? adapter.isFallbackAdapter)) return null;
  const clock = adapter.features.has("timestamp-query");
  const device = await adapter.requestDevice({ requiredFeatures: clock ? ["timestamp-query"] : [] });
  return new Card(adapter, device, clock);
}

class Card {
  constructor(adapter, device, clock) {
    this.device = device;
    const { vendor, architecture, description } = adapter.info ?? {};
    this.name = description || [vendor, architecture].filter(Boolean).join(" ") || "unknown";
    this.lost = null;
    device.lost.then(({ reason, message }) => {
      if (reason !== "destroyed") this.lost = message || "the graphics card stopped";
    });
    device.addEventListener("uncapturederror", ({ error }) => {
      console.error(error.message);
      this.lost ??= error.message;
    });
    this.modules = new Map();
    if (clock) this.clock = new Clock(device);
  }

  /** `content` is a number of bytes, or a typed array to start with. */
  buffer(content, role = "storage") {
    const { STORAGE, UNIFORM, INDIRECT, COPY_DST, COPY_SRC } = GPUBufferUsage;
    const usage = { storage: STORAGE | COPY_SRC, calls: STORAGE | INDIRECT, uniform: UNIFORM }[role];
    const data = typeof content === "number" ? null : content;
    const buffer = this.device.createBuffer({ size: Math.max(4, data ? data.byteLength : content), usage: usage | COPY_DST });
    if (data) this.write(buffer, data);
    return buffer;
  }

  /** A small buffer of numbers that are the same for all workers. */
  uniform(data) {
    const buffer = this.buffer(Math.ceil(data.byteLength / 16) * 16, "uniform");
    this.write(buffer, data);
    return buffer;
  }

  write(buffer, data, at = 0) {
    this.device.queue.writeBuffer(buffer, at, data);
  }

  module(code) {
    if (!this.modules.has(code)) this.modules.set(code, this.device.createShaderModule({ code }));
    return this.modules.get(code);
  }

  /**
   * One entry point of a compute shader. `groups` has lists of `{ at, buffers }`. If a place has
   * several buffers, they take turns.
   */
  async kernel(code, entry, groups) {
    const pipeline = await this.device.createComputePipelineAsync({ layout: "auto", compute: { module: this.module(code), entryPoint: entry }, label: entry });
    const sets = groups.map((bindings, group) => Array.from({ length: Math.max(...bindings.map(({ buffers }) => buffers.length)) }, (_, i) =>
      this.device.createBindGroup({
        layout: pipeline.getBindGroupLayout(group),
        entries: bindings.map(({ at, buffers }) => ({ binding: at, resource: { buffer: buffers[i % buffers.length] } })),
      })));
    return { pipeline, sets };
  }

  /**
   * Runs passes in their order. Each has five numbers: the kernel, 1 if the buffer `calls` knows how
   * many teams of workers start, their number or the place there, the turn, and the round.
   */
  submit(kernels, passes, calls, timed = false) {
    const encoder = this.device.createCommandEncoder();
    const clock = timed && this.clock?.free ? this.clock : null;
    const pass = encoder.beginComputePass(clock ? { timestampWrites: clock.writes } : {});
    for (let i = 0; i < passes.length; i += 5) {
      const [kernel, call, number, turn, round] = passes.subarray(i, i + 5);
      const { pipeline, sets } = kernels[kernel];
      pass.setPipeline(pipeline);
      sets.forEach((set, group) => pass.setBindGroup(group, set[(group ? round : turn) % set.length]));
      if (call) pass.dispatchWorkgroupsIndirect(calls, 12 * number);
      else pass.dispatchWorkgroups(number);
    }
    pass.end();
    clock?.resolve(encoder);
    this.device.queue.submit([encoder.finish()]);
    clock?.read();
  }

  /** Copies a buffer back. Resolves to its bytes. */
  async read(buffer, size = buffer.size) {
    const copy = this.device.createBuffer({ size, usage: GPUBufferUsage.COPY_DST | GPUBufferUsage.MAP_READ });
    const encoder = this.device.createCommandEncoder();
    encoder.copyBufferToBuffer(buffer, 0, copy, 0, size);
    this.device.queue.submit([encoder.finish()]);
    try {
      await copy.mapAsync(GPUMapMode.READ);
      return copy.getMappedRange().slice(0);
    } finally {
      copy.destroy();
    }
  }
}

/** Measures how long a job takes on the card itself, without the way there. */
class Clock {
  constructor(device) {
    const querySet = device.createQuerySet({ type: "timestamp", count: 2 });
    this.writes = { querySet, beginningOfPassWriteIndex: 0, endOfPassWriteIndex: 1 };
    this.inside = device.createBuffer({ size: 16, usage: GPUBufferUsage.QUERY_RESOLVE | GPUBufferUsage.COPY_SRC });
    this.outside = device.createBuffer({ size: 16, usage: GPUBufferUsage.COPY_DST | GPUBufferUsage.MAP_READ });
    this.free = true;
    /** Milliseconds, smoothed. */
    this.value = 0;
  }

  resolve(encoder) {
    encoder.resolveQuerySet(this.writes.querySet, 0, 2, this.inside, 0);
    encoder.copyBufferToBuffer(this.inside, 0, this.outside, 0, 16);
  }

  async read() {
    this.free = false;
    await this.outside.mapAsync(GPUMapMode.READ).catch(() => {});
    if (this.outside.mapState !== "mapped") return;
    const [start, end] = new BigUint64Array(this.outside.getMappedRange());
    const spent = Number(end - start) / 1e6;
    this.outside.unmap();
    if (spent > 0 && spent < 1000) this.value += (spent - this.value) * (this.value ? 0.1 : 1);
    this.free = true;
  }
}
