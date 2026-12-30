// LightCraft's colour engine, off the main thread.
import init, { Lut, bake_preset } from '../wasm/engine.js';
const ready = init({ module_or_path: new URL('../wasm/engine.wasm', import.meta.url) });

async function open(src) {
  if (src.lib) {
    const r = await fetch(new URL(`../library/luts/${src.lib}.bin.gz`, import.meta.url));
    if (!r.ok) throw new Error('fetch');
    const raw = await new Response(r.body.pipeThrough(new DecompressionStream('gzip'))).arrayBuffer();
    return Lut.library(new Uint8Array(raw));
  }
  return src.text != null ? Lut.cube(src.text) : Lut.hald(src.rgba, src.side);
}
const jobs = {
  bakePreset: ({ settings, n }) => bake_preset(JSON.stringify(settings), n),
  bakeLut: ({ n }, lut) => lut.bake(n),
  check: (_, lut) => ({ log: lut.log() }),
  text: ({ title }, lut) => lut.text(title),
  score: ({ settings, rgb }, lut) => lut.score(JSON.stringify(settings), rgb),
  fit: ({ id, photo }, lut) => {
    let last = 0;
    return JSON.parse(lut.fit(photo, p => { const t = performance.now(); if (t - last > 200) { last = t; postMessage({ id, progress: p }); } }));
  },
};
addEventListener('message', async ({ data: m }) => {
  let lut;
  try {
    await ready;
    if (m.src) { lut = await open(m.src); if (m.src.cineon) lut.cineon(); if (m.src.skin) lut.keep_skin(); if (m.src.adjust) lut.adjust(JSON.stringify(m.src.adjust)); }
    const result = jobs[m.job](m, lut);
    postMessage({ id: m.id, result }, result?.buffer ? [result.buffer] : []);
  } catch (e) { postMessage({ id: m.id, error: String(e?.message ?? e) }); }
  finally { lut?.free(); }
});
