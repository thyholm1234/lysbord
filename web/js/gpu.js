// Draws a photo through one or two 3D colour tables: WebGPU, else WebGL 2, else the CPU.
// The tables come from LightCraft's colour engine (WebAssembly); the GPU applies them to every pixel.
// Interpolation is tetrahedral, as LightCraft applies a .cube, so greys stay on the grey axis.

/* LightCraft's standard RAW curve: scene light (2^-10 to 2^3 of the sensor's white, quarter stops) to picture. */
const RAW_CURVE = [.00111,.00132,.00157,.00186,.00221,.00263,.00313,.00372,.00442,.00526,.00625,.00743,.00882,.01049,.01246,.0148,.01758,.02088,.02478,.02941,.0349,.04138,.04905,.0581,.06878,.08136,.09616,.11353,.1339,.15772,.18553,.21792,.25556,.29922,.34974,.40812,.47548,.55315,.64268,.74592,.82693,.87451,.90543,.92686,.94238,.954,.96289,.96983,.97532,.97971,.98325,.98613,.98848];
/* The same with a camera profile from here, which has the soft curve of library/soft_curve.py. */
const SOFT_CURVE = [.00224,.00246,.00269,.00294,.00322,.00351,.00384,.00415,.00452,.00496,.0055,.0062,.00711,.00823,.00961,.01134,.01382,.01706,.02149,.02751,.03528,.04605,.05945,.07591,.09815,.12511,.15777,.19963,.24958,.30888,.37117,.43983,.5116,.5822,.65472,.71444,.76459,.80944,.83974,.86545,.88675,.90745,.92398,.93729,.9481,.95693,.96418,.97015,.97509,.97919,.98259,.98543,.98779];
/** What Exposure multiplies a pixel by, at 32 levels of its largest channel (sRGB code 0 to 1), as LightCraft does it:
    on a RAW the light changes before the RAW curve; on a finished picture it is a plain gain up to 0.5, then a shoulder
    that keeps white on white. */
export function exposure(ev, raw, profile) {
  const curve = profile ? SOFT_CURVE : RAW_CURVE, gain = 2 ** ev, last = curve.length - 1, at = x => { const c = Math.max(0, Math.min(last - 1e-6, x)), i = c | 0; return curve[i] + (curve[i + 1] - curve[i]) * (c - i); };
  return Float32Array.from({ length: 32 }, (_, k) => {
    if (!ev) return 1;
    const e = Math.max(k, .5) / 31, m = e <= .04045 ? e / 12.92 : ((e + .055) / 1.055) ** 2.4, y = m * gain;
    if (raw) {
      if (m < curve[0] * 1.3) return gain;
      let i = 0; while (i < last - 1 && curve[i + 1] < m) i++;
      const x = Math.min(last, i + (m - curve[i]) / (curve[i + 1] - curve[i])), to = x + ev * 4;
      return to < 0 ? gain : at(to) / at(x);
    }
    if (gain <= 1 || y <= .5) return gain;
    const w = 2 * gain - 1, z = 2 * y - 1; return (.5 + .5 * z * (1 + z / (w * w)) / (1 + z)) / m;
  });
}
/** What happens to the photo before the look: `scale` from exposure(), white balance gains and saturation (`on` is 0 or saturation + 1). */
const NONE = { scale: new Float32Array(32).fill(1), wb: [1, 1, 1], on: 0 };

const WGSL = /* wgsl */`
struct U { uv: vec4f, split: f32, n: f32, two: f32, pad: f32, wb: vec4f, scale: array<vec4f, 8> }
@group(0) @binding(0) var<uniform> u: U;
@group(0) @binding(1) var img: texture_2d<f32>;
@group(0) @binding(2) var smp: sampler;
@group(0) @binding(3) var ta: texture_3d<f32>;
@group(0) @binding(4) var tb: texture_3d<f32>;
struct V { @builtin(position) p: vec4f, @location(0) t: vec2f }
@vertex fn vs(@builtin(vertex_index) i: u32) -> V {
  let q = vec2f(f32((i << 1u) & 2u), f32(i & 2u));
  return V(vec4f(q * 2.0 - 1.0, 0.0, 1.0), vec2f(q.x, 1.0 - q.y));
}
fn look(t: texture_3d<f32>, c: vec3f) -> vec3f {
  let p = clamp(c, vec3f(0.0), vec3f(1.0)) * (u.n - 1.0);
  let i = min(vec3i(p), vec3i(i32(u.n) - 2));
  let f = p - vec3f(i);
  var a = vec3i(0); var b = vec3i(0); var w: vec3f;
  if (f.r >= f.g) {
    if (f.g >= f.b) { a = vec3i(1,0,0); b = vec3i(1,1,0); w = f.rgb; }
    else if (f.r >= f.b) { a = vec3i(1,0,0); b = vec3i(1,0,1); w = f.rbg; }
    else { a = vec3i(0,0,1); b = vec3i(1,0,1); w = f.brg; }
  } else {
    if (f.b >= f.g) { a = vec3i(0,0,1); b = vec3i(0,1,1); w = f.bgr; }
    else if (f.b >= f.r) { a = vec3i(0,1,0); b = vec3i(0,1,1); w = f.gbr; }
    else { a = vec3i(0,1,0); b = vec3i(1,1,0); w = f.grb; }
  }
  return textureLoad(t, i, 0).rgb * (1.0 - w.x) + textureLoad(t, i + a, 0).rgb * (w.x - w.y)
       + textureLoad(t, i + b, 0).rgb * (w.y - w.z) + textureLoad(t, i + vec3i(1), 0).rgb * w.z;
}
// Exposure: a factor by the largest channel (see exposure()). Then white balance (gains) and saturation (distance
// from the grey of the same luminance) on linear Rec.2020.
fn factor(i: i32) -> f32 { return u.scale[i / 4][i % 4]; }
fn expose(e: vec3f) -> vec3f {
  if (u.wb.w == 0.0) { return e; }
  let c = select(pow((e + 0.055) / 1.055, vec3f(2.4)), e / 12.92, e <= vec3f(0.04045));
  let q = vec3f(dot(c, vec3f(0.6274, 0.3293, 0.0433)), dot(c, vec3f(0.0691, 0.9195, 0.0114)), dot(c, vec3f(0.0164, 0.0880, 0.8956)));
  let m = max(max(q.r, q.g), q.b); let l = 31.0 * clamp(select(1.055 * pow(m, 1.0 / 2.4) - 0.055, m * 12.92, m <= 0.0031308), 0.0, 1.0);
  let i = min(i32(l), 30); let g = mix(factor(i), factor(i + 1), l - f32(i));
  let b = q * g * u.wb.rgb; let k = mix(vec3f(dot(b, vec3f(0.2627, 0.6780, 0.0593))), b, u.wb.w - 1.0);
  let o = clamp(vec3f(dot(k, vec3f(1.6605, -0.5876, -0.0728)), dot(k, vec3f(-0.1246, 1.1329, -0.0083)), dot(k, vec3f(-0.0182, -0.1006, 1.1187))), vec3f(0.0), vec3f(1.0));
  return select(1.055 * pow(o, vec3f(1.0 / 2.4)) - 0.055, o * 12.92, o <= vec3f(0.0031308));
}
@fragment fn fs(v: V) -> @location(0) vec4f {
  let c = textureSampleLevel(img, smp, v.t * u.uv.zw + u.uv.xy, 0.0).rgb;
  if (v.t.x >= u.split) { return vec4f(look(tb, expose(c)), 1.0); }
  if (u.two > 0.5) { return vec4f(look(ta, expose(c)), 1.0); }
  return vec4f(c, 1.0);
}`;

async function webgpu(lost) {
  const adapter = await navigator.gpu?.requestAdapter({ powerPreference: 'low-power' });
  if (!adapter) return null;
  const device = await adapter.requestDevice();
  const canvas = document.createElement('canvas'), ctx = canvas.getContext('webgpu');
  if (!ctx) return null;
  const format = navigator.gpu.getPreferredCanvasFormat();
  ctx.configure({ device, format, alphaMode: 'opaque' });
  const module = device.createShaderModule({ code: WGSL });
  const pipe = await device.createRenderPipelineAsync({ layout: 'auto', vertex: { module }, fragment: { module, targets: [{ format }] } });
  const ubo = device.createBuffer({ size: 176, usage: GPUBufferUsage.UNIFORM | GPUBufferUsage.COPY_DST });
  const sampler = device.createSampler({ magFilter: 'linear', minFilter: 'linear' });
  device.lost.then(i => i.reason !== 'destroyed' && lost());
  return {
    name: 'WebGPU', canvas, max: device.limits.maxTextureDimension2D,
    photo(src) {
      const t = device.createTexture({ size: [src.width, src.height], format: 'rgba8unorm', usage: GPUTextureUsage.TEXTURE_BINDING | GPUTextureUsage.COPY_DST | GPUTextureUsage.RENDER_ATTACHMENT });
      device.queue.copyExternalImageToTexture({ source: src }, { texture: t }, [src.width, src.height]);
      return { t, w: src.width, h: src.height };
    },
    lut(data, n) {
      const t = device.createTexture({ size: [n, n, n], dimension: '3d', format: 'rgba16float', usage: GPUTextureUsage.TEXTURE_BINDING | GPUTextureUsage.COPY_DST });
      device.queue.writeTexture({ texture: t }, data, { bytesPerRow: n * 8, rowsPerImage: n }, [n, n, n]);
      return { t, n };
    },
    free(x) { x?.t.destroy(); },
    draw(w, h, photo, a, b, split = 0, uv = [0, 0, 1, 1], pre = NONE) {
      if (canvas.width !== w || canvas.height !== h) { canvas.width = w; canvas.height = h; }
      device.queue.writeBuffer(ubo, 0, new Float32Array([...uv, split, b.n, a ? 1 : 0, 0, ...pre.wb, pre.on, ...pre.scale]));
      const group = device.createBindGroup({ layout: pipe.getBindGroupLayout(0), entries: [
        { binding: 0, resource: { buffer: ubo } }, { binding: 1, resource: photo.t.createView() }, { binding: 2, resource: sampler },
        { binding: 3, resource: (a ?? b).t.createView() }, { binding: 4, resource: b.t.createView() }] });
      const enc = device.createCommandEncoder();
      const pass = enc.beginRenderPass({ colorAttachments: [{ view: ctx.getCurrentTexture().createView(), loadOp: 'clear', storeOp: 'store' }] });
      pass.setPipeline(pipe); pass.setBindGroup(0, group); pass.draw(3); pass.end();
      device.queue.submit([enc.finish()]);
    },
  };
}

const VERT = `#version 300 es
out vec2 t; void main(){ vec2 q = vec2((gl_VertexID << 1) & 2, gl_VertexID & 2); t = vec2(q.x, 1.0 - q.y); gl_Position = vec4(q * 2.0 - 1.0, 0.0, 1.0); }`;
const FRAG = `#version 300 es
precision highp float; precision highp int; precision highp sampler3D;
in vec2 t; out vec4 o;
uniform sampler2D img; uniform sampler3D ta, tb; uniform vec4 uv; uniform float split, scale[32]; uniform vec4 wb; uniform bool two;
vec3 look(sampler3D s, vec3 c){
  int n = textureSize(s, 0).x;
  vec3 p = clamp(c, 0.0, 1.0) * float(n - 1); ivec3 i = min(ivec3(p), ivec3(n - 2)); vec3 f = p - vec3(i), w; ivec3 a, b;
  if (f.r >= f.g) {
    if (f.g >= f.b) { a = ivec3(1,0,0); b = ivec3(1,1,0); w = f.rgb; }
    else if (f.r >= f.b) { a = ivec3(1,0,0); b = ivec3(1,0,1); w = f.rbg; }
    else { a = ivec3(0,0,1); b = ivec3(1,0,1); w = f.brg; }
  } else {
    if (f.b >= f.g) { a = ivec3(0,0,1); b = ivec3(0,1,1); w = f.bgr; }
    else if (f.b >= f.r) { a = ivec3(0,1,0); b = ivec3(0,1,1); w = f.gbr; }
    else { a = ivec3(0,1,0); b = ivec3(1,1,0); w = f.grb; }
  }
  return texelFetch(s, i, 0).rgb * (1.0 - w.x) + texelFetch(s, i + a, 0).rgb * (w.x - w.y)
       + texelFetch(s, i + b, 0).rgb * (w.y - w.z) + texelFetch(s, i + ivec3(1), 0).rgb * w.z;
}
vec3 expose(vec3 e){
  if (wb.w == 0.0) return e;
  vec3 c = mix(pow((e + 0.055) / 1.055, vec3(2.4)), e / 12.92, vec3(lessThanEqual(e, vec3(0.04045))));
  vec3 q = vec3(dot(c, vec3(0.6274, 0.3293, 0.0433)), dot(c, vec3(0.0691, 0.9195, 0.0114)), dot(c, vec3(0.0164, 0.0880, 0.8956)));
  float m = max(max(q.r, q.g), q.b), l = 31.0 * clamp(m <= 0.0031308 ? m * 12.92 : 1.055 * pow(m, 1.0 / 2.4) - 0.055, 0.0, 1.0);
  int i = min(int(l), 30); float g = mix(scale[i], scale[i + 1], l - float(i));
  vec3 b = q * g * wb.rgb, k = mix(vec3(dot(b, vec3(0.2627, 0.6780, 0.0593))), b, wb.w - 1.0);
  vec3 o = clamp(vec3(dot(k, vec3(1.6605, -0.5876, -0.0728)), dot(k, vec3(-0.1246, 1.1329, -0.0083)), dot(k, vec3(-0.0182, -0.1006, 1.1187))), 0.0, 1.0);
  return mix(1.055 * pow(o, vec3(1.0 / 2.4)) - 0.055, o * 12.92, vec3(lessThanEqual(o, vec3(0.0031308))));
}
void main(){
  vec3 c = textureLod(img, t * uv.zw + uv.xy, 0.0).rgb;
  o = vec4(t.x >= split ? look(tb, expose(c)) : two ? look(ta, expose(c)) : c, 1.0);
}`;

function webgl(lost) {
  const canvas = document.createElement('canvas');
  const gl = canvas.getContext('webgl2', { alpha: false, antialias: false, depth: false, preserveDrawingBuffer: true, powerPreference: 'low-power' });
  if (!gl) return null;
  const prog = gl.createProgram();
  for (const [kind, src] of [[gl.VERTEX_SHADER, VERT], [gl.FRAGMENT_SHADER, FRAG]]) {
    const s = gl.createShader(kind); gl.shaderSource(s, src); gl.compileShader(s); gl.attachShader(prog, s);
  }
  gl.linkProgram(prog);
  if (!gl.getProgramParameter(prog, gl.LINK_STATUS)) return null;
  gl.useProgram(prog); gl.bindVertexArray(gl.createVertexArray());
  const at = n => gl.getUniformLocation(prog, n), loc = { uv: at('uv'), split: at('split'), two: at('two'), scale: at('scale'), wb: at('wb') };
  ['img', 'ta', 'tb'].forEach((n, i) => gl.uniform1i(at(n), i));
  canvas.addEventListener('webglcontextlost', e => { e.preventDefault(); lost(); });
  const tex = (target, filter) => {
    const t = gl.createTexture(); gl.activeTexture(gl.TEXTURE0); gl.bindTexture(target, t);
    for (const k of [gl.TEXTURE_MIN_FILTER, gl.TEXTURE_MAG_FILTER]) gl.texParameteri(target, k, filter);
    for (const k of [gl.TEXTURE_WRAP_S, gl.TEXTURE_WRAP_T, gl.TEXTURE_WRAP_R]) gl.texParameteri(target, k, gl.CLAMP_TO_EDGE);
    return t;
  };
  return {
    name: 'WebGL', canvas, max: gl.getParameter(gl.MAX_TEXTURE_SIZE),
    photo(src) {
      const t = tex(gl.TEXTURE_2D, gl.LINEAR);
      gl.pixelStorei(gl.UNPACK_COLORSPACE_CONVERSION_WEBGL, gl.NONE);
      gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA8, gl.RGBA, gl.UNSIGNED_BYTE, src);
      return { t, w: src.width, h: src.height };
    },
    lut(data, n) {
      const t = tex(gl.TEXTURE_3D, gl.NEAREST);
      gl.texImage3D(gl.TEXTURE_3D, 0, gl.RGBA16F, n, n, n, 0, gl.RGBA, gl.HALF_FLOAT, data);
      return { t, n };
    },
    free(x) { if (x) gl.deleteTexture(x.t); },
    draw(w, h, photo, a, b, split = 0, uv = [0, 0, 1, 1], pre = NONE) {
      if (canvas.width !== w || canvas.height !== h) { canvas.width = w; canvas.height = h; }
      gl.viewport(0, 0, w, h);
      gl.activeTexture(gl.TEXTURE0); gl.bindTexture(gl.TEXTURE_2D, photo.t);
      gl.activeTexture(gl.TEXTURE1); gl.bindTexture(gl.TEXTURE_3D, (a ?? b).t);
      gl.activeTexture(gl.TEXTURE2); gl.bindTexture(gl.TEXTURE_3D, b.t);
      gl.uniform4fv(loc.uv, uv); gl.uniform1f(loc.split, split); gl.uniform1i(loc.two, a ? 1 : 0); gl.uniform1fv(loc.scale, pre.scale); gl.uniform4f(loc.wb, ...pre.wb, pre.on);
      gl.drawArrays(gl.TRIANGLES, 0, 3);
    },
  };
}

const dec = Float32Array.from({ length: 256 }, (_, i) => i <= 10 ? i / 255 / 12.92 : ((i / 255 + .055) / 1.055) ** 2.4);
const enc = v => 255 * (v <= .0031308 ? Math.max(0, v) * 12.92 : 1.055 * Math.min(1, v) ** (1 / 2.4) - .055);
function expose(d, k, { scale, wb, on }) {
  const r = dec[d[k]], g = dec[d[k + 1]], b = dec[d[k + 2]], x = .6274 * r + .3293 * g + .0433 * b, y = .0691 * r + .9195 * g + .0114 * b, z = .0164 * r + .088 * g + .8956 * b, e = enc(Math.max(x, y, z)) / 255 * 31, i = Math.min(e | 0, 30), gain = scale[i] + (scale[i + 1] - scale[i]) * (e - i);
  let R = x * gain * wb[0], G = y * gain * wb[1], B = z * gain * wb[2]; const l = .2627 * R + .678 * G + .0593 * B, s = on - 1;
  R = l + (R - l) * s; G = l + (G - l) * s; B = l + (B - l) * s;
  return [enc(1.6605 * R - .5876 * G - .0728 * B), enc(-.1246 * R + 1.1329 * G - .0083 * B), enc(-.0182 * R - .1006 * G + 1.1187 * B)];
}
function cpu() {
  const canvas = document.createElement('canvas'), ctx = canvas.getContext('2d', { willReadFrequently: true });
  const unhalf = h => { const e = h >> 10, m = h & 1023; return e ? 2 ** (e - 15) * (1 + m / 1024) : m / 16777216; };
  const table = new Float32Array(15361).map((_, i) => unhalf(i) * 255);
  const look = (l, r, g, b, o, k) => {
    const n = l.n, d = l.t, s = (n - 1) / 255, x = r * s, y = g * s, z = b * s;
    const i = Math.min(x | 0, n - 2), j = Math.min(y | 0, n - 2), q = Math.min(z | 0, n - 2), fr = x - i, fg = y - j, fb = z - q;
    const R = 4, G = 4 * n, B = 4 * n * n, p = i * R + j * G + q * B; let a, c, u, v, w;
    if (fr >= fg) { if (fg >= fb) { a = R; c = R + G; u = fr; v = fg; w = fb; } else if (fr >= fb) { a = R; c = R + B; u = fr; v = fb; w = fg; } else { a = B; c = R + B; u = fb; v = fr; w = fg; } }
    else if (fb >= fg) { a = B; c = G + B; u = fb; v = fg; w = fr; } else if (fb >= fr) { a = G; c = G + B; u = fg; v = fb; w = fr; } else { a = G; c = R + G; u = fg; v = fr; w = fb; }
    const e = p + R + G + B;
    for (let m = 0; m < 3; m++) o[k + m] = d[p + m] * (1 - u) + d[p + a + m] * (u - v) + d[p + c + m] * (v - w) + d[e + m] * w;
  };
  return {
    name: 'processoren', canvas, max: 1600, slow: true,
    photo: src => ({ t: src, w: src.width, h: src.height }),
    lut: (data, n) => ({ t: Float32Array.from(data, h => table[h] ?? 255), n }),
    free() {},
    draw(w, h, photo, a, b, split = 0, uv = [0, 0, 1, 1], pre = NONE) {
      canvas.width = w; canvas.height = h;
      ctx.drawImage(photo.t, uv[0] * photo.w, uv[1] * photo.h, uv[2] * photo.w, uv[3] * photo.h, 0, 0, w, h);
      const im = ctx.getImageData(0, 0, w, h), d = im.data, cut = split * w;
      for (let y = 0, k = 0; y < h; y++) for (let x = 0; x < w; x++, k += 4) {
        const l = x + .5 >= cut ? b : a;
        if (l) { const [r, g, b] = pre.on ? expose(d, k, pre) : [d[k], d[k + 1], d[k + 2]]; look(l, r, g, b, d, k); }
      }
      ctx.putImageData(im, 0, 0);
    },
  };
}

/** `want`: 'webgpu', 'webgl' or 'cpu' to force one (for testing). */
export async function createGpu(want, lost = () => {}) {
  if (!want || want === 'webgpu') try { const g = await webgpu(lost); if (g) return g; } catch (e) { console.warn('WebGPU:', e); }
  if (!want || want === 'webgl' || want === 'webgpu') try { const g = webgl(lost); if (g) return g; } catch (e) { console.warn('WebGL:', e); }
  return cpu();
}
