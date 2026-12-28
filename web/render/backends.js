import { wgsl, glVertex, glDepth, glDepthFragment, glFragment } from "./shaders.js";

const pack = instances => new Float32Array(instances.flatMap(i =>
  [i.position.x, i.position.y, i.position.z, i.scale.x, i.scale.y, i.scale.z]));
export function batches(instances) {
  const groups = new Map();
  for (const i of instances) {
    const key = i.mesh + ":" + i.material;
    if (!groups.has(key)) groups.set(key, { mesh: i.mesh, material: i.material, instances: [] });
    groups.get(key).instances.push(i);
  }
  let offset = 0;
  const result = [...groups.values()];
  for (const g of result) { g.offset = offset; offset += g.instances.length; }
  return { groups: result, data: pack(result.flatMap(g => g.instances)) };
}
const shadowSize = 1024;
const matrix = a => new Float32Array(a);

export class WebGPUBackend {
  static async create(canvas, scene, meshes, onLoss) {
    if (!navigator.gpu) throw Error("WebGPU unavailable");
    const adapter = await navigator.gpu.requestAdapter() ||
      await navigator.gpu.requestAdapter({ forceFallbackAdapter: true });
    if (!adapter) throw Error("No WebGPU adapter");
    const device = await adapter.requestDevice();
    const context = canvas.getContext("webgpu");
    if (!context) { device.destroy(); throw Error("No WebGPU canvas context"); }
    const backend = new WebGPUBackend();
    try { await backend.init(canvas, scene, meshes, device, context); }
    catch (e) { device.destroy(); throw e; }
    device.lost.then(info => { if (!backend.disposed) onLoss(info.message); });
    return backend;
  }
  async init(canvas, scene, meshes, device, context) {
    this.name = "webgpu"; this.device = device; this.context = context;
    this.bytes = 0; this.resources = [];
    const format = navigator.gpu.getPreferredCanvasFormat();
    context.configure({ device, format, alphaMode: "opaque" });
    const U = GPUBufferUsage, T = GPUTextureUsage;
    const buffer = (data, usage) => {
      const b = device.createBuffer({ size: Math.max(4, data.byteLength), usage: usage | U.COPY_DST });
      device.queue.writeBuffer(b, 0, data);
      this.resources.push(b); this.bytes += Math.max(4, data.byteLength); return b;
    };
    this.buffer = buffer;
    this.meshes = meshes.map(m => ({ v: buffer(m.vertices, U.VERTEX),
      i: buffer(m.indices, U.INDEX), count: m.indices.length }));
    this.globals = buffer(new Float32Array(36), U.UNIFORM);
    this.materials = scene.materials.map(m => buffer(new Float32Array(
      [...m.color, m.roughness, m.metallic, m.emissive, 0]), U.UNIFORM));
    this.maxInstances = scene.instances.length;
    this.instances = buffer(new Float32Array(this.maxInstances * 6), U.VERTEX);
    const all = batches(scene.instances);
    this.shadowInstances = buffer(all.data, U.VERTEX); this.shadowGroups = all.groups;
    this.shadow = device.createTexture({ size: [shadowSize, shadowSize], format: "depth32float",
      usage: T.RENDER_ATTACHMENT | T.TEXTURE_BINDING });
    this.bytes += shadowSize * shadowSize * 4;
    const shader = device.createShaderModule({ code: wgsl });
    const info = await shader.getCompilationInfo();
    if (info.messages.some(m => m.type === "error"))
      throw Error(info.messages.map(m => m.message).join("\n"));
    const vertex = { module: shader, entryPoint: "vertex", buffers: [
      { arrayStride: 24, attributes: [{ shaderLocation: 0, offset: 0, format: "float32x3" },
        { shaderLocation: 1, offset: 12, format: "float32x3" }] },
      { arrayStride: 24, stepMode: "instance", attributes: [
        { shaderLocation: 2, offset: 0, format: "float32x3" },
        { shaderLocation: 3, offset: 12, format: "float32x3" }] }] };
    this.main = await device.createRenderPipelineAsync({ layout: "auto", vertex,
      fragment: { module: shader, entryPoint: "fragment", targets: [{ format }] },
      primitive: { topology: "triangle-list" },
      depthStencil: { format: "depth24plus", depthWriteEnabled: true, depthCompare: "less" } });
    this.depth = await device.createRenderPipelineAsync({ layout: "auto",
      vertex: { ...vertex, entryPoint: "depthVertex" }, primitive: { topology: "triangle-list" },
      depthStencil: { format: "depth32float", depthWriteEnabled: true, depthCompare: "less",
        depthBias: 1, depthBiasSlopeScale: 1 } });
    this.globalMain = device.createBindGroup({ layout: this.main.getBindGroupLayout(0), entries: [
      { binding: 0, resource: { buffer: this.globals } },
      { binding: 1, resource: this.shadow.createView() },
      { binding: 2, resource: device.createSampler({ compare: "less-equal" }) }] });
    this.globalDepth = device.createBindGroup({ layout: this.depth.getBindGroupLayout(0),
      entries: [{ binding: 0, resource: { buffer: this.globals } }] });
    this.materialGroups = this.materials.map(b => device.createBindGroup({
      layout: this.main.getBindGroupLayout(1), entries: [{ binding: 0, resource: { buffer: b } }] }));
    this.format = format;
  }
  resize(w, h) {
    if (this.w === w && this.h === h) return;
    this.depthTexture?.destroy();
    this.bytes -= (this.w || 0) * (this.h || 0) * 4;
    this.w = w; this.h = h;
    this.depthTexture = this.device.createTexture({ size: [w, h], format: "depth24plus",
      usage: GPUTextureUsage.RENDER_ATTACHMENT });
    this.bytes += w * h * 4;
  }
  draw(frame, eye) {
    const d = this.device;
    d.queue.writeBuffer(this.globals, 0, matrix([...frame.view_projection, ...frame.light_projection, ...eye, 1]));
    const visible = batches(frame.instances);
    d.queue.writeBuffer(this.shadowInstances, 0, batches(frame.casters).data);
    d.queue.writeBuffer(this.instances, 0, visible.data);
    const encoder = d.createCommandEncoder();
    const drawGroups = (pass, groups, instances, materials) => {
      for (const g of groups) {
        const mesh = this.meshes[g.mesh];
        pass.setVertexBuffer(0, mesh.v); pass.setVertexBuffer(1, instances, g.offset * 24);
        pass.setIndexBuffer(mesh.i, "uint32");
        if (materials) pass.setBindGroup(1, this.materialGroups[g.material]);
        pass.drawIndexed(mesh.count, g.instances.length);
      }
    };
    const shadow = encoder.beginRenderPass({ colorAttachments: [], depthStencilAttachment: {
      view: this.shadow.createView(), depthClearValue: 1, depthLoadOp: "clear", depthStoreOp: "store" } });
    shadow.setPipeline(this.depth); shadow.setBindGroup(0, this.globalDepth);
    drawGroups(shadow, this.shadowGroups, this.shadowInstances, false); shadow.end();
    const pass = encoder.beginRenderPass({ colorAttachments: [{ view: this.context.getCurrentTexture().createView(),
      clearValue: { r: 0.32, g: 0.49, b: 0.65, a: 1 }, loadOp: "clear", storeOp: "store" }],
      depthStencilAttachment: { view: this.depthTexture.createView(), depthClearValue: 1,
        depthLoadOp: "clear", depthStoreOp: "store" } });
    pass.setPipeline(this.main); pass.setBindGroup(0, this.globalMain);
    drawGroups(pass, visible.groups, this.instances, true); pass.end();
    d.queue.submit([encoder.finish()]);
    return { draws: visible.groups.length + this.shadowGroups.length, instances: frame.instances.length };
  }
  destroy() {
    this.disposed = true; this.depthTexture?.destroy(); this.shadow?.destroy();
    for (const r of this.resources || []) r.destroy();
    this.context.unconfigure(); this.device.destroy();
  }
}

export class WebGLBackend {
  static async create(canvas, scene, meshes) {
    const gl = canvas.getContext("webgl2", { alpha: false, antialias: false });
    if (!gl) throw Error("WebGL2 unavailable");
    const b = new WebGLBackend(); b.init(gl, scene, meshes); return b;
  }
  init(gl, scene, meshes) {
    this.gl = gl; this.name = "webgl2"; this.bytes = 0; this.buffers = []; this.vaos = [];
    const program = (vs, fs) => {
      const shader = (type, src) => {
        const s = gl.createShader(type); gl.shaderSource(s, src); gl.compileShader(s);
        if (!gl.getShaderParameter(s, gl.COMPILE_STATUS)) throw Error(gl.getShaderInfoLog(s));
        return s;
      };
      const v = shader(gl.VERTEX_SHADER, vs), f = shader(gl.FRAGMENT_SHADER, fs);
      const p = gl.createProgram(); gl.attachShader(p, v); gl.attachShader(p, f); gl.linkProgram(p);
      gl.deleteShader(v); gl.deleteShader(f);
      if (!gl.getProgramParameter(p, gl.LINK_STATUS)) throw Error(gl.getProgramInfoLog(p));
      return p;
    };
    this.main = program(glVertex, glFragment); this.depth = program(glDepth, glDepthFragment);
    const buffer = (target, data, usage) => {
      const b = gl.createBuffer(); this.buffers.push(b); gl.bindBuffer(target, b);
      gl.bufferData(target, data, usage);
      this.bytes += typeof data === "number" ? data : data.byteLength; return b;
    };
    this.instanceBuffer = buffer(gl.ARRAY_BUFFER, scene.instances.length * 24, gl.DYNAMIC_DRAW);
    const all = batches(scene.instances);
    this.shadowBuffer = buffer(gl.ARRAY_BUFFER, all.data, gl.STATIC_DRAW); this.shadowGroups = all.groups;
    this.meshes = meshes.map(m => {
      const vao = gl.createVertexArray(); this.vaos.push(vao); gl.bindVertexArray(vao);
      const v = buffer(gl.ARRAY_BUFFER, m.vertices, gl.STATIC_DRAW);
      buffer(gl.ELEMENT_ARRAY_BUFFER, m.indices, gl.STATIC_DRAW);
      for (let a = 0; a < 2; a++) {
        gl.enableVertexAttribArray(a); gl.vertexAttribPointer(a, 3, gl.FLOAT, false, 24, a * 12);
      }
      gl.enableVertexAttribArray(2); gl.enableVertexAttribArray(3);
      gl.vertexAttribDivisor(2, 1); gl.vertexAttribDivisor(3, 1);
      return { vao, count: m.indices.length, v };
    });
    gl.bindVertexArray(null);
    this.shadow = gl.createTexture(); gl.bindTexture(gl.TEXTURE_2D, this.shadow);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.DEPTH_COMPONENT24, shadowSize, shadowSize, 0,
      gl.DEPTH_COMPONENT, gl.UNSIGNED_INT, null);
    for (const p of [gl.TEXTURE_MIN_FILTER, gl.TEXTURE_MAG_FILTER]) gl.texParameteri(gl.TEXTURE_2D, p, gl.NEAREST);
    for (const p of [gl.TEXTURE_WRAP_S, gl.TEXTURE_WRAP_T]) gl.texParameteri(gl.TEXTURE_2D, p, gl.CLAMP_TO_EDGE);
    this.fbo = gl.createFramebuffer(); gl.bindFramebuffer(gl.FRAMEBUFFER, this.fbo);
    gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.DEPTH_ATTACHMENT, gl.TEXTURE_2D, this.shadow, 0);
    gl.drawBuffers([gl.NONE]); gl.readBuffer(gl.NONE);
    if (gl.checkFramebufferStatus(gl.FRAMEBUFFER) !== gl.FRAMEBUFFER_COMPLETE) throw Error("Shadow framebuffer incomplete");
    gl.bindFramebuffer(gl.FRAMEBUFFER, null);
    this.bytes += shadowSize * shadowSize * 4; this.materials = scene.materials;
    gl.enable(gl.DEPTH_TEST); gl.depthFunc(gl.LESS);
  }
  resize(w, h) {
    if (this.w === w && this.h === h) return;
    this.bytes -= (this.w || 0) * (this.h || 0) * 4;
    this.w = w; this.h = h; this.bytes += w * h * 4;
  }
  draw(frame, eye) {
    const gl = this.gl, visible = batches(frame.instances);
    gl.bindBuffer(gl.ARRAY_BUFFER, this.shadowBuffer);
    gl.bufferSubData(gl.ARRAY_BUFFER, 0, batches(frame.casters).data);
    gl.bindBuffer(gl.ARRAY_BUFFER, this.instanceBuffer);
    gl.bufferSubData(gl.ARRAY_BUFFER, 0, visible.data);
    const uniform = (p, name) => gl.getUniformLocation(p, name);
    const draw = (groups, buffer, main) => {
      for (const g of groups) {
        const mesh = this.meshes[g.mesh]; gl.bindVertexArray(mesh.vao);
        gl.bindBuffer(gl.ARRAY_BUFFER, buffer);
        for (let a = 2; a <= 3; a++) gl.vertexAttribPointer(a, 3, gl.FLOAT, false, 24, g.offset * 24 + (a - 2) * 12);
        if (main) {
          const m = this.materials[g.material];
          gl.uniform4fv(uniform(this.main, "color"), m.color);
          gl.uniform3f(uniform(this.main, "params"), m.roughness, m.metallic, m.emissive);
        }
        gl.drawElementsInstanced(gl.TRIANGLES, mesh.count, gl.UNSIGNED_INT, 0, g.instances.length);
      }
    };
    gl.bindFramebuffer(gl.FRAMEBUFFER, this.fbo); gl.viewport(0, 0, shadowSize, shadowSize);
    gl.clear(gl.DEPTH_BUFFER_BIT); gl.useProgram(this.depth);
    gl.uniformMatrix4fv(uniform(this.depth, "light"), false, matrix(frame.light_projection));
    gl.enable(gl.POLYGON_OFFSET_FILL); gl.polygonOffset(1, 1);
    draw(this.shadowGroups, this.shadowBuffer, false); gl.disable(gl.POLYGON_OFFSET_FILL);
    gl.bindFramebuffer(gl.FRAMEBUFFER, null); gl.viewport(0, 0, gl.canvas.width, gl.canvas.height);
    gl.clearColor(0.32, 0.49, 0.65, 1); gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
    gl.useProgram(this.main);
    gl.uniformMatrix4fv(uniform(this.main, "vp"), false, matrix(frame.view_projection));
    gl.uniformMatrix4fv(uniform(this.main, "light"), false, matrix(frame.light_projection));
    gl.uniform3fv(uniform(this.main, "eye"), eye);
    gl.activeTexture(gl.TEXTURE0); gl.bindTexture(gl.TEXTURE_2D, this.shadow);
    gl.uniform1i(uniform(this.main, "shadow"), 0);
    draw(visible.groups, this.instanceBuffer, true);
    return { draws: visible.groups.length + this.shadowGroups.length, instances: frame.instances.length };
  }
  destroy() {
    const gl = this.gl;
    for (const b of this.buffers) gl.deleteBuffer(b);
    for (const v of this.vaos) gl.deleteVertexArray(v);
    gl.deleteProgram(this.main); gl.deleteProgram(this.depth); gl.deleteTexture(this.shadow); gl.deleteFramebuffer(this.fbo);
  }
}
