// Lightweight zero-dependency WebGPU renderer for Dimension Studio.
// Provides hardware depth24plus depth testing, procedural albedo + bump shading,
// multi-light illumination, and clean fallback when WebGPU is unavailable.

const WGSL_TRI = /* wgsl */ `
struct Uniforms {
  vp : mat4x4<f32>,
  light_dir : vec4<f32>,
  eye : vec4<f32>,
  params : vec4<f32>, // x=ambient, y=mode(0 shaded,1 flat,3 normals), z=alpha, w=bump_strength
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

  // Triplanar-style UV pick from dominant normal axis for crisp procedural textures.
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
  let bs = u.params.w * 0.35;
  n = normalize(n + t * (bump_n.x * bs) + b * (bump_n.y * bs));

  let mode = i32(u.params.y + 0.5);
  if (mode == 3) {
    return vec4<f32>(n * 0.5 + vec3<f32>(0.5), u.params.z);
  }
  let base = in.col * mix(vec3<f32>(1.0), tex_albedo, clamp(u.params.w * 0.75, 0.0, 0.85));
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
  constructor(canvas, adapter, device, context, format) {
    this.canvas = canvas;
    this.adapter = adapter;
    this.device = device;
    this.context = context;
    this.format = format;
    this.width = 0;
    this.height = 0;
    this.depthTex = null;
    this.texturesReady = false;
    this.initPipelines();
  }

  static async tryCreate(canvas) {
    if (!navigator.gpu) return null;
    try {
      const adapter = await navigator.gpu.requestAdapter();
      if (!adapter) return null;
      const device = await adapter.requestDevice();
      const context = canvas.getContext("webgpu");
      if (!context) return null;
      const format = navigator.gpu.getPreferredCanvasFormat();
      context.configure({ device, format, alphaMode: "opaque" });
      return new WebGpuBackend(canvas, adapter, device, context, format);
    } catch {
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

    this.triUniBuf = dev.createBuffer({
      size: 112,
      usage: GPUBufferUsage.UNIFORM | GPUBufferUsage.COPY_DST,
    });
    this.lineUniBuf = dev.createBuffer({
      size: 80,
      usage: GPUBufferUsage.UNIFORM | GPUBufferUsage.COPY_DST,
    });

    // Default 2x2 white albedo & flat normal textures until Rust procedural maps are uploaded.
    this.albedoTex = this.createRgbaTexture(2, 2, new Uint8Array(2 * 2 * 4).fill(255));
    const flatN = new Uint8Array([128, 128, 255, 128, 128, 128, 255, 128, 128, 128, 255, 128, 128, 128, 255, 128]);
    this.bumpTex = this.createRgbaTexture(2, 2, flatN);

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
        targets: [{
          format: this.format,
          blend: {
            color: { srcFactor: "src-alpha", dstFactor: "one-minus-src-alpha", operation: "add" },
            alpha: { srcFactor: "one", dstFactor: "one-minus-src-alpha", operation: "add" },
          },
        }],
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
        targets: [{
          format: this.format,
          blend: {
            color: { srcFactor: "src-alpha", dstFactor: "one-minus-src-alpha", operation: "add" },
            alpha: { srcFactor: "one", dstFactor: "one-minus-src-alpha", operation: "add" },
          },
        }],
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
    if (!albedoBytes?.length || !bumpBytes?.length) return;
    this.albedoTex.destroy?.();
    this.bumpTex.destroy?.();
    this.albedoTex = this.createRgbaTexture(size, size, albedoBytes);
    this.bumpTex = this.createRgbaTexture(size, size, bumpBytes);
    this.texturesReady = true;
    this.rebuildBindGroups();
  }

  rebuildBindGroups() {
    this.triBind = this.device.createBindGroup({
      layout: this.triPipeline.getBindGroupLayout(0),
      entries: [
        { binding: 0, resource: { buffer: this.triUniBuf } },
        { binding: 1, resource: this.sampler },
        { binding: 2, resource: this.albedoTex.createView() },
        { binding: 3, resource: this.bumpTex.createView() },
      ],
    });
    this.lineBind = this.device.createBindGroup({
      layout: this.linePipeline.getBindGroupLayout(0),
      entries: [{ binding: 0, resource: { buffer: this.lineUniBuf } }],
    });
  }

  ensureDepth(pw, ph) {
    if (this.depthTex && this.width === pw && this.height === ph) return;
    this.depthTex?.destroy();
    this.width = pw;
    this.height = ph;
    this.depthTex = this.device.createTexture({
      size: [pw, ph, 1],
      format: "depth24plus",
      usage: GPUTextureUsage.RENDER_ATTACHMENT,
    });
  }

  renderFrame({ pw, ph, bg, vp, lightDir, eye, ambient, modeInt, bumpStrength, floorVerts, solidVerts, softVerts, lineVerts, tetVerts }) {
    this.ensureDepth(pw, ph);
    const dev = this.device;

    const allTris = new Float32Array(floorVerts.length + solidVerts.length + softVerts.length);
    allTris.set(floorVerts, 0);
    allTris.set(solidVerts, floorVerts.length);
    allTris.set(softVerts, floorVerts.length + solidVerts.length);

    const allLines = new Float32Array(lineVerts.length + tetVerts.length);
    allLines.set(lineVerts, 0);
    allLines.set(tetVerts, lineVerts.length);

    const triUni = new Float32Array(28);
    triUni.set(vp, 0);
    triUni.set([lightDir[0], lightDir[1], lightDir[2], 0], 16);
    triUni.set([eye[0], eye[1], eye[2], 0], 20);
    triUni.set([ambient, modeInt, 1.0, bumpStrength], 24);
    dev.queue.writeBuffer(this.triUniBuf, 0, triUni);

    const lineUni = new Float32Array(20);
    lineUni.set(vp, 0);
    lineUni.set([0.9, 0, 0, 0], 16);
    dev.queue.writeBuffer(this.lineUniBuf, 0, lineUni);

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

    if (allTris.length >= 9) {
      const vb = dev.createBuffer({
        size: Math.max(36, allTris.byteLength),
        usage: GPUBufferUsage.VERTEX | GPUBufferUsage.COPY_DST,
      });
      dev.queue.writeBuffer(vb, 0, allTris);
      pass.setPipeline(this.triPipeline);
      pass.setBindGroup(0, this.triBind);
      pass.setVertexBuffer(0, vb);
      pass.draw(allTris.length / 9);
      vb.destroy?.();
    }

    if (allLines.length >= 6) {
      const lb = dev.createBuffer({
        size: Math.max(24, allLines.byteLength),
        usage: GPUBufferUsage.VERTEX | GPUBufferUsage.COPY_DST,
      });
      dev.queue.writeBuffer(lb, 0, allLines);
      pass.setPipeline(this.linePipeline);
      pass.setBindGroup(0, this.lineBind);
      pass.setVertexBuffer(0, lb);
      pass.draw(allLines.length / 6);
      lb.destroy?.();
    }

    pass.end();
    dev.queue.submit([encoder.finish()]);
  }
}
