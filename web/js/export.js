const enc = new TextEncoder();
export const fileName = s => s.replace(/[^\p{L}\p{N} ._-]+/gu, ' ').replace(/\s+/g, ' ').trim() || 'look';
const slug = s => s.normalize('NFKD').toLowerCase().replace(/[^a-z0-9]+/g, '-').replace(/^-|-$/g, '') || 'look';

/** LightCraft's own preset file. With a camera, the presets also choose its neutral colour profile. */
export function lcpreset(items, camera, notice) {
  return JSON.stringify({ format: 'lightcraft.preset', version: 1, notice: notice || undefined, presets: items.map(({ id, name, group, settings }) => ({
    id: `user.lysbord-${slug(id)}${camera ? '-' + slug(camera.model) : ''}`, name, group: camera ? `${group} · ${camera.name.replace(/ \(.*/, '')}` : group, favorite: false, builtin: false,
    settings: camera ? { ...settings, profile: { id: camera.profile, amount: 100 } } : settings })) });
}

const TABLE = Uint32Array.from({ length: 256 }, (_, c) => { for (let k = 0; k < 8; k++) c = c & 1 ? 0xEDB88320 ^ c >>> 1 : c >>> 1; return c >>> 0; });
const crc = d => { let c = ~0; for (const b of d) c = TABLE[(c ^ b) & 255] ^ c >>> 8; return ~c >>> 0; };
const deflate = async d => new Uint8Array(await new Response(new Blob([d]).stream().pipeThrough(new CompressionStream('deflate-raw'))).arrayBuffer());

/** `files`: [{name, data: string | Uint8Array}] → a ZIP Blob. */
export async function zip(files) {
  const parts = [], dir = []; let at = 0;
  const now = new Date(), time = now.getHours() << 11 | now.getMinutes() << 5 | now.getSeconds() >> 1, date = now.getFullYear() - 1980 << 9 | now.getMonth() + 1 << 5 | now.getDate();
  for (const f of files) {
    const name = enc.encode(f.name), raw = typeof f.data === 'string' ? enc.encode(f.data) : f.data, body = await deflate(raw), sum = crc(raw);
    const h = new DataView(new ArrayBuffer(30)), c = new DataView(new ArrayBuffer(46));
    h.setUint32(0, 0x04034b50, true); c.setUint32(0, 0x02014b50, true); c.setUint16(4, 20, true);
    for (const [v, o] of [[h, 4], [c, 6]]) {
      v.setUint16(o, 20, true); v.setUint16(o + 2, 0x800, true); v.setUint16(o + 4, 8, true); v.setUint16(o + 6, time, true); v.setUint16(o + 8, date, true);
      v.setUint32(o + 10, sum, true); v.setUint32(o + 14, body.length, true); v.setUint32(o + 18, raw.length, true); v.setUint16(o + 22, name.length, true);
    }
    c.setUint32(42, at, true);
    parts.push(h.buffer, name, body); dir.push(c.buffer, name); at += 30 + name.length + body.length;
  }
  const size = dir.reduce((n, d) => n + (d.byteLength ?? d.length), 0), e = new DataView(new ArrayBuffer(22));
  e.setUint32(0, 0x06054b50, true); e.setUint16(8, files.length, true); e.setUint16(10, files.length, true); e.setUint32(12, size, true); e.setUint32(16, at, true);
  return new Blob([...parts, ...dir, e.buffer], { type: 'application/zip' });
}

export function save(name, data) {
  const a = document.createElement('a'), url = URL.createObjectURL(data instanceof Blob ? data : new Blob([data], { type: 'application/octet-stream' }));
  a.href = url; a.download = name; a.click(); setTimeout(() => URL.revokeObjectURL(url), 10_000);
}
