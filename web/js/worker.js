/** A module worker as promises. */
export function spawn(url) {
  let n = 0; const wait = new Map(), w = new Worker(url, { type: 'module' });
  w.addEventListener('message', ({ data: d }) => {
    const p = wait.get(d.id); if (!p) return;
    if (d.progress != null) return p.progress?.(d.progress);
    wait.delete(d.id); d.error != null ? p.reject(new Error(d.error)) : p.resolve(d.result);
  });
  w.addEventListener('error', e => { for (const p of wait.values()) p.reject(new Error(e.message || 'worker')); wait.clear(); });
  return {
    busy: () => wait.size,
    ask(job, args = {}, { transfer = [], progress } = {}) {
      const { promise, resolve, reject } = Promise.withResolvers?.() ?? (() => { let a, b; return { promise: new Promise((r, j) => { a = r; b = j; }), resolve: a, reject: b }; })();
      wait.set(++n, { resolve, reject, progress }); w.postMessage({ id: n, job, ...args }, transfer);
      return promise;
    },
    stop() { w.terminate(); for (const p of wait.values()) p.reject(new Error('stop')); wait.clear(); },
  };
}
