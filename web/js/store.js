// The user's own LUTs, in this browser only (IndexedDB).
const open = () => new Promise((ok, no) => {
  const r = indexedDB.open('lysbord', 1);
  r.onupgradeneeded = () => r.result.createObjectStore('luts', { keyPath: 'id' });
  r.onsuccess = () => ok(r.result); r.onerror = () => no(r.error);
});
const run = async (mode, f) => {
  const db = await open();
  try { return await new Promise((ok, no) => { const t = db.transaction('luts', mode), r = f(t.objectStore('luts')); t.oncomplete = () => ok(r.result); t.onerror = t.onabort = () => no(t.error); }); }
  finally { db.close(); }
};
export const all = () => run('readonly', s => s.getAll()).catch(() => []);
export const put = v => run('readwrite', s => s.put(v)).catch(() => {});
export const remove = id => run('readwrite', s => s.delete(id)).catch(() => {});
