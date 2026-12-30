// Zero-dependency WebGPU renderer for Dimension Studio, rewritten from scratch.
// Uses persistent growable vertex buffers (never destroyed before queue.submit),
// separate per-pass 16-byte-aligned uniform buffers with 4 placeable point lights,
// WebGPU [0, 1] NDC depth projection, and automatic error-scope fallback to WebGL2.

const TRI_UNIFORM_BYTES = 256;
const LINE_UNIFORM_BYTES = 80;

const WGSL_TRI = /* wgsl */ `
struct Uniforms {
  vp : mat4x4<f32>,
  light_dir : vec4<f32>,
  eye : vec4<f32>,
  params : vec4<f32>,      // x=ambient, y=mode(0 shaded, 1 flat, 3 normals), z=alpha, w=bump_strength
  extra_meta : vec4<f32>,  // x=extra_light_count
  extra_pos : array<vec4<f32>, 4>,
  extra_col : array<vec4<f32>, 4>,
};

@group(0) @binding(0) var<uniform> u : Uniforms;
@group(0) @binding(1) var tex_samp : sampler;
@group(0) @binding(2) var albedo_tex : texture_2d<f32>;
@group(0) @binding(3) var bump_tex : texture_2d<f32>;

struct VsIn {
  @location(0) pos : vec3<f32>,
  @location(1) norm : vec3<f32>,
  @location(2) col : vec3<f32>,
};

struct VsOut {
  @builtin(position) clip : vec4<f32>,
  @location(0) pos : vec3<f32>,
  @location(1) norm : vec3<f32>,
  @location(2) col : vec3<f32>,
};

@vertex
fn vs_main(in : VsIn) -> VsOut {
  var out : VsOut;
  out.clip = u.vp * vec4<f32>(in.pos, 1.0);
  out.pos = in.pos;
  out.norm = in.norm;
  out.col = in.col;
  return out;
}

@fragment
fn fs_main(in : VsOut, @builtin(front_facing) front : bool) -> @location(0) vec4<f32> {
  var n = normalize(in.norm);
  if (!front) { n = -n; }

  // Triplanar projection from dominant normal axis for seamless procedural maps.
  let an = abs(n);
  var uv : vec2<f32>;
  if (an.y >= an.x && an.y >= an.z) {
    uv = in.pos.xz * 0.45;
  } else if (an.x >= an.z) {
    uv = in.pos.zy * 0.45;
  } else {
    uv = in.pos.xy * 0.45;
  }

  let tex_albedo = textureSample(albedo_tex, tex_samp, uv).rgb;
  let bump_n = textureSample(bump_tex, tex_samp, uv).xyz * 2.0 - vec3<f32>(1.0);
  let ref_up = select(vec3<f32>(0.0, 1.0, 0.0), vec3<f32>(1.0, 0.0, 0.0), abs(n.y) > 0.9);
  let t = normalize(cross(ref_up, n));
  let b = cross(n, t);
  let bs = u.params.w * 0.34;
  n = normalize(n + t * (bump_n.x * bs) + b * (bump_n.y * bs));

  let mode = i32(u.params.y + 0.5);
  if (mode == 3) {
    return vec4<f32>(n * 0.5 + vec3<f32>(0.5), u.params.z);
  }

  let base = in.col * mix(vec3<f32>(1.0), tex_albedo, clamp(u.params.w * 0.72, 0.0, 0.85));
  let ldir = normalize(u.light_dir.xyz);
  let ndl = max(dot(n, ldir), 0.0);
  let vdir = normalize(u.eye.xyz - in.pos);
  let hvec = normalize(ldir + vdir);
  let spec = pow(max(dot(n, hvec), 0.0), 38.0) * 0.24;
  let hemi = 0.72 + 0.28 * (0.5 + 0.5 * n.y);
  let rim = pow(1.0 - max(dot(n, vdir), 0.0), 3.0) * 0.14;

  var col : vec3<f32>;
  if (mode == 1) {
    col = base * (0.42 + 0.62 * ndl);
  } else {
    let amb = u.params.x;
    col = base * (amb * hemi + (1.0 - amb) * ndl * 0.92) + vec3<f32>(spec + rim);
    let extra_count = i32(u.extra_meta.x + 0.5);
    for (var i : i32 = 0; i < 4; i = i + 1) {
      if (i >= extra_count) { break; }
      let lp = u.extra_pos[i];
      let to_l = lp.xyz - in.pos;
      let d = max(length(to_l), 0.1);
      let range = max(lp.w, 1.0);
      let att = clamp(1.0 - d / range, 0.0, 1.0);
      let p_diff = max(dot(n, to_l / d), 0.0) * att * att * 0.65;
      col = col + base * u.extra_col[i].xyz * p_diff;
    }
  }
  return vec4<f32>(clamp(col, vec3<f32>(0.0), vec3<f32>(1.0)), u.params.z);
}
`;

const WGSL_LINE = /* wgsl */ `
struct LineUniforms {
  vp : mat4x4<f32>,
  alpha : vec4<f32>,
};

@group(0) @binding(0) var<uniform> u : LineUniforms;

struct VsIn {
  @location(0) pos : vec3<f32>,
  @location(1) col : vec3<f32>,
};

struct VsOut {
  @builtin(position) clip : vec4<f32>,
  @location(0) col : vec3<f32>,
};

@vertex
fn vs_main(in : VsIn) -> VsOut {
  var out : VsOut;
  out.clip = u.vp * vec4<f32>(in.pos, 1.0);
  out.col = in.col;
  return out;
}

@fragment
fn fs_main(in : VsOut) -> @location(0) vec4<f32> {
  return vec4<f32>(in.col, u.alpha.x);
}
`;

export class WebGpuBackend {
  constructor(canvas, adapter, device, context, format, onError) {
    this.canvas = canvas;
    this.adapter = adapter;
    this.device = device;
    this.context = context;
    this.format = format;
    this.onError = onError;
    this.width = 0;
    this.height = 0;
    this.depthTex = null;
    this.failed = false;
    this.verifiedFirstFrame = false;

    // Persistent growable vertex buffers so buffers are never destroyed before queue.submit.
    this.vb = {
      floor: { buf: null, cap: 0 },
      solid: { buf: null, cap: 0 },
      soft: { buf: null, cap: 0 },
      grid: { buf: null, cap: 0 },
      wire: { buf: null, cap: 0 },
      tet: { buf: null, cap: 0 },
    };

    device.addEventListener?.("uncapturederror", (ev) => {
      if (this.failed) return;
      this.failed = true;
      const msg = ev?.error?.message || "WebGPU uncaptured error";
      this.onError?.(msg);
    });
    device.lost?.then((info) => {
      if (this.failed) return;
      this.failed = true;
      this.onError?.(info?.message || "WebGPU device lost");
    });

    this.initPipelines();
  }

  static async tryCreate(canvas, onError) {
    if (!navigator.gpu) return null;
    try {
      const adapter = await navigator.gpu.requestAdapter();
      if (!adapter) return null;
      const device = await adapter.requestDevice();
      const context = canvas.getContext("webgpu");
      if (!context) return null;
      const format = navigator.gpu.getPreferredCanvasFormat();
      context.configure({ device, format, alphaMode: "opaque" });

      device.pushErrorScope?.("validation");
      const backend = new WebGpuBackend(canvas, adapter, device, context, format, onError);
      const err = await device.popErrorScope?.().catch((e) => e);
      if (err) {
        backend.dispose();
        onError?.(err.message || "WebGPU pipeline validation error");
        return null;
      }
      return backend;
    } catch (err) {
      onError?.(err?.message || "WebGPU initialization failed");
      return null;
    }
  }

  initPipelines() {
    const dev = this.device;
    const triMod = dev.createShaderModule({ code: WGSL_TRI });
    const lineMod = dev.createShaderModule({ code: WGSL_LINE });

    this.sampler = dev.createSampler({
      magFilter: "linear",
      minFilter: "linear",
      addressModeU: "repeat",
      addressModeV: "repeat",
    });

    const mkUni = (size) => dev.createBuffer({
      size,
      usage: GPUBufferUsage.UNIFORM | GPUBufferUsage.COPY_DST,
    });

    // Separate uniform buffers per pass so writeBuffer never clobbers another draw in the same submit.
    this.uni = {
      floor: mkUni(TRI_UNIFORM_BYTES),
      solid: mkUni(TRI_UNIFORM_BYTES),
      soft: mkUni(TRI_UNIFORM_BYTES),
      grid: mkUni(LINE_UNIFORM_BYTES),
      wire: mkUni(LINE_UNIFORM_BYTES),
      tet: mkUni(LINE_UNIFORM_BYTES),
    };

    this.albedoTex = this.createRgbaTexture(2, 2, new Uint8Array(16).fill(255));
    const flatN = new Uint8Array([128, 128, 255, 255, 128, 128, 255, 255, 128, 128, 255, 255, 128, 128, 255, 255]);
    this.bumpTex = this.createRgbaTexture(2, 2, flatN);

    const alphaBlend = {
      color: { srcFactor: "src-alpha", dstFactor: "one-minus-src-alpha", operation: "add" },
      alpha: { srcFactor: "one", dstFactor: "one-minus-src-alpha", operation: "add" },
    };

    this.triPipeline = dev.createRenderPipeline({
      layout: "auto",
      vertex: {
        module: triMod,
        entryPoint: "vs_main",
        buffers: [{
          arrayStride: 9 * 4,
          attributes: [
            { shaderLocation: 0, offset: 0, format: "float32x3" },
            { shaderLocation: 1, offset: 12, format: "float32x3" },
            { shaderLocation: 2, offset: 24, format: "float32x3" },
          ],
        }],
      },
      fragment: {
        module: triMod,
        entryPoint: "fs_main",
        targets: [{ format: this.format, blend: alphaBlend }],
      },
      primitive: { topology: "triangle-list", cullMode: "none" },
      depthStencil: { format: "depth24plus", depthWriteEnabled: true, depthCompare: "less-equal" },
    });

    this.linePipeline = dev.createRenderPipeline({
      layout: "auto",
      vertex: {
        module: lineMod,
        entryPoint: "vs_main",
        buffers: [{
          arrayStride: 6 * 4,
          attributes: [
            { shaderLocation: 0, offset: 0, format: "float32x3" },
            { shaderLocation: 1, offset: 12, format: "float32x3" },
          ],
        }],
      },
      fragment: {
        module: lineMod,
        entryPoint: "fs_main",
        targets: [{ format: this.format, blend: alphaBlend }],
      },
      primitive: { topology: "line-list" },
      depthStencil: { format: "depth24plus", depthWriteEnabled: false, depthCompare: "less-equal" },
    });

    this.rebuildBindGroups();
  }

  createRgbaTexture(w, h, bytes) {
    const tex = this.device.createTexture({
      size: [w, h, 1],
      format: "rgba8unorm",
      usage: GPUTextureUsage.TEXTURE_BINDING | GPUTextureUsage.COPY_DST,
    });
    this.device.queue.writeTexture(
      { texture: tex },
      bytes,
      { bytesPerRow: w * 4, rowsPerImage: h },
      [w, h, 1],
    );
    return tex;
  }

  uploadProceduralMaps(albedoBytes, bumpBytes, size) {
    if (this.failed || !albedoBytes?.length || !bumpBytes?.length) return;
    const prevAlbedo = this.albedoTex;
    const prevBump = this.bumpTex;
    this.albedoTex = this.createRgbaTexture(size, size, albedoBytes);
    this.bumpTex = this.createRgbaTexture(size, size, bumpBytes);
    this.rebuildBindGroups();
    // Safe to destroy old textures after bind groups point to new ones and no open encoder references them.
    prevAlbedo?.destroy?.();
    prevBump?.destroy?.();
  }

  rebuildBindGroups() {
    const triLayout = this.triPipeline.getBindGroupLayout(0);
    const mkTriBg = (uniBuf) => this.device.createBindGroup({
      layout: triLayout,
      entries: [
        { binding: 0, resource: { buffer: uniBuf } },
        { binding: 1, resource: this.sampler },
        { binding: 2, resource: this.albedoTex.createView() },
        { binding: 3, resource: this.bumpTex.createView() },
      ],
    });
    const lineLayout = this.linePipeline.getBindGroupLayout(0);
    const mkLineBg = (uniBuf) => this.device.createBindGroup({
      layout: lineLayout,
      entries: [{ binding: 0, resource: { buffer: uniBuf } }],
    });

    this.bg = {
      floor: mkTriBg(this.uni.floor),
      solid: mkTriBg(this.uni.solid),
      soft: mkTriBg(this.uni.soft),
      grid: mkLineBg(this.uni.grid),
      wire: mkLineBg(this.uni.wire),
      tet: mkLineBg(this.uni.tet),
    };
  }

  ensureDepth(pw, ph) {
    if (this.depthTex && this.width === pw && this.height === ph) return;
    this.depthTex?.destroy?.();
    this.width = pw;
    this.height = ph;
    this.depthTex = this.device.createTexture({
      size: [pw, ph, 1],
      format: "depth24plus",
      usage: GPUTextureUsage.RENDER_ATTACHMENT,
    });
  }

  uploadVertexSlot(slotName, data) {
    const slot = this.vb[slotName];
    const f32 = data instanceof Float32Array ? data : new Float32Array(data);
    const needed = Math.max(64, Math.ceil(f32.byteLength / 4) * 4);
    if (!slot.buf || slot.cap < needed) {
      slot.buf?.destroy?.();
      slot.cap = Math.max(needed * 2, 4096);
      slot.buf = this.device.createBuffer({
        size: slot.cap,
        usage: GPUBufferUsage.VERTEX | GPUBufferUsage.COPY_DST,
      });
    }
    this.device.queue.writeBuffer(slot.buf, 0, f32);
    return slot.buf;
  }

  writeTriUniform(buf, vp, lightDir, eye, ambient, modeInt, alpha, bumpStrength, pointLights) {
    const data = new Float32Array(TRI_UNIFORM_BYTES / 4);
    data.set(vp, 0);
    data.set([lightDir[0], lightDir[1], lightDir[2], 0], 16);
    data.set([eye[0], eye[1], eye[2], 0], 20);
    data.set([ambient, modeInt, alpha, bumpStrength], 24);
    data.set([pointLights.count, 0, 0, 0], 28);
    data.set(pointLights.posArr, 32);
    data.set(pointLights.colArr, 48);
    this.device.queue.writeBuffer(buf, 0, data);
  }

  writeLineUniform(buf, vp, alpha) {
    const data = new Float32Array(LINE_UNIFORM_BYTES / 4);
    data.set(vp, 0);
    data.set([alpha, 0, 0, 0], 16);
    this.device.queue.writeBuffer(buf, 0, data);
  }

  renderFrame({ pw, ph, bg, vp, lightDir, eye, ambient, algo, modeInt, bumpStrength, pointLights, geom }) {
    if (this.failed) return false;
    this.ensureDepth(pw, ph);
    const dev = this.device;

    const checkFirst = !this.verifiedFirstFrame && typeof dev.pushErrorScope === "function";
    if (checkFirst) dev.pushErrorScope("validation");

    // Prepare all buffers and uniforms BEFORE recording/submitting so nothing is invalidated mid-frame.
    const triDraws = [];
    if (geom.floorVerts.length >= 9) {
      this.writeTriUniform(this.uni.floor, vp, lightDir, eye, ambient, 0, 1.0, 0.0, pointLights);
      triDraws.push({ slot: "floor", bg: this.bg.floor, buf: this.uploadVertexSlot("floor", geom.floorVerts), count: geom.floorVerts.length / 9 });
    }
    if (algo !== "wireframe" && geom.solidVerts.length >= 9) {
      const alpha = algo === "tet-wireframe" ? 0.52 : 1.0;
      this.writeTriUniform(this.uni.solid, vp, lightDir, eye, ambient, modeInt, alpha, bumpStrength, pointLights);
      triDraws.push({ slot: "solid", bg: this.bg.solid, buf: this.uploadVertexSlot("solid", geom.solidVerts), count: geom.solidVerts.length / 9 });
    }
    if (algo !== "wireframe" && geom.softVerts.length >= 9) {
      const alpha = algo === "tet-wireframe" ? 0.42 : 0.94;
      this.writeTriUniform(this.uni.soft, vp, lightDir, eye, ambient, modeInt, alpha, bumpStrength, pointLights);
      triDraws.push({ slot: "soft", bg: this.bg.soft, buf: this.uploadVertexSlot("soft", geom.softVerts), count: geom.softVerts.length / 9 });
    }

    const lineDraws = [];
    if (geom.gridLines.length >= 6) {
      this.writeLineUniform(this.uni.grid, vp, 0.85);
      lineDraws.push({ bg: this.bg.grid, buf: this.uploadVertexSlot("grid", geom.gridLines), count: geom.gridLines.length / 6 });
    }
    if (geom.wireVerts.length >= 6) {
      this.writeLineUniform(this.uni.wire, vp, 0.95);
      lineDraws.push({ bg: this.bg.wire, buf: this.uploadVertexSlot("wire", geom.wireVerts), count: geom.wireVerts.length / 6 });
    }
    if (geom.tetVerts.length >= 6) {
      this.writeLineUniform(this.uni.tet, vp, algo === "tet-wireframe" ? 0.92 : 0.65);
      lineDraws.push({ bg: this.bg.tet, buf: this.uploadVertexSlot("tet", geom.tetVerts), count: geom.tetVerts.length / 6 });
    }

    const encoder = dev.createCommandEncoder();
    const view = this.context.getCurrentTexture().createView();
    const pass = encoder.beginRenderPass({
      colorAttachments: [{
        view,
        clearValue: { r: bg[0], g: bg[1], b: bg[2], a: 1 },
        loadOp: "clear",
        storeOp: "store",
      }],
      depthStencilAttachment: {
        view: this.depthTex.createView(),
        depthClearValue: 1.0,
        depthLoadOp: "clear",
        depthStoreOp: "store",
      },
    });

    if (triDraws.length) {
      pass.setPipeline(this.triPipeline);
      for (const d of triDraws) {
        pass.setBindGroup(0, d.bg);
        pass.setVertexBuffer(0, d.buf);
        pass.draw(d.count);
      }
    }

    if (lineDraws.length) {
      pass.setPipeline(this.linePipeline);
      for (const d of lineDraws) {
        pass.setBindGroup(0, d.bg);
        pass.setVertexBuffer(0, d.buf);
        pass.draw(d.count);
      }
    }

    pass.end();
    dev.queue.submit([encoder.finish()]);

    if (checkFirst) {
      this.verifiedFirstFrame = true;
      dev.popErrorScope().then((err) => {
        if (err && !this.failed) {
          this.failed = true;
          this.onError?.(err.message || "WebGPU first-frame validation error");
        }
      }).catch((e) => {
        if (!this.failed) {
          this.failed = true;
          this.onError?.(e?.message || "WebGPU error scope lost");
        }
      });
    }
    return true;
  }

  dispose() {
    for (const slot of Object.values(this.vb)) slot.buf?.destroy?.();
    for (const buf of Object.values(this.uni)) buf?.destroy?.();
    this.depthTex?.destroy?.();
    this.albedoTex?.destroy?.();
    this.bumpTex?.destroy?.();
  }
}
