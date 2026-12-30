// RAW files through LightCraft's decoder and camera profiles, off the main thread. Loaded only when a RAW is opened.
import init, { camera, develop } from '../wasm/camera.js';
const ready = init({ module_or_path: new URL('../wasm/camera.wasm', import.meta.url) });
let raw = null;
const PROCESS = 28;       // as in the presets. Settings without one get LightCraft's first process, with other colours
addEventListener('message', async ({ data: m }) => {
  try {
    await ready;
    if (m.job === 'open') { raw = new Uint8Array(m.bytes); postMessage({ id: m.id, result: camera(raw) }); return; }
    const d = develop(raw, m.dcp ? new Uint8Array(m.dcp) : undefined, m.edge, JSON.stringify({ process: PROCESS, ...m.settings }));
    const rgba = new Uint8ClampedArray(d.take().buffer), result = { width: d.width, height: d.height, rgba };
    d.free();
    postMessage({ id: m.id, result }, [rgba.buffer]);
  } catch (e) { postMessage({ id: m.id, error: String(e?.message ?? e) }); }
});
