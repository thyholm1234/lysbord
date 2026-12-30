import { createGpu, exposure } from './gpu.js';
import { spawn } from './worker.js';
import { fileName, lcpreset, save, zip } from './export.js';
import * as store from './store.js';

const $ = id => document.getElementById(id);
const here = p => new URL(p, import.meta.url);
const el = (tag, props = {}, ...kids) => { const e = Object.assign(document.createElement(tag), props); e.append(...kids); return e; };
const pct = v => `${(Math.floor(v * 10) / 10).toLocaleString('da-DK', { maximumFractionDigits: 1 })} %`;
const RAW = /\.(arw|cr2|cr3|nef|nrw|raf|rw2|orf|dng|pef|srw|sr2|3fr|iiq|rwl)$/i;
const THUMB = 25, FULL = 49;                       // points per axis of the colour tables

const engine = spawn(here('engine-worker.js'));    // previews and exports
let fitter = null, cameraWorker = null, gpu;       // started when first needed

/* A look: {id, name, group, src, settings, match}; a film: {key, title, sub, kind, looks: [look]}. */
let library = [], every = [], classics = [], mine = [], cameras = [], camera = null;
let photo = null;                                  // {name, big, small, rgb, own, raw}
let tab = 'library', current = null, skin = false, skinPresets = null;
const picked = new Map(), cards = new Map(), tables = new Map();

/* ---------- colour tables ---------- */
const table = (key, make, n) => {
  if (!tables.has(key)) tables.set(key, make().then(d => gpu.lut(d, n)).catch(e => { tables.delete(key); throw e; }));
  return tables.get(key);
};
const presetTable = (l, n) => table(`${l.id}|p${n}`, () => engine.ask('bakePreset', { settings: l.settings, n }), n);
const lutTable = (l, n) => { const { src } = recovered(l); return table(`${l.id}|l${n}${src.light ? '|h' : ''}`, () => engine.ask('bakeLut', { src, n }), n); };
/** The preset, or the LUT while there is no preset yet and where only the LUT can hold the highlights. */
const asLut = l => !l.settings || recover && !photo?.raw;
const lookTable = (l, n) => asLut(l) ? lutTable(l, n) : presetTable(l, n);
function forget(l) { for (const [k, t] of tables) if (k.startsWith(l.id + '|')) { t.then(x => gpu.free(x), () => {}); tables.delete(k); } }

/* ---------- true skin ---------- */
/* Every colour look has a twin that keeps skin: its own id, name and settings, and the same LUT file with `skin` set. */
const twin = l => l.kind === 'bw' ? l : l.twin ??= Object.assign({ ...l, id: `${l.id}-hud`, name: `${l.name}, ægte hud`, src: { ...l.src, skin: true }, settings: null, match: null, busy: null, failed: false, fitted: null, twin: l }, skinPresets?.[l.id]);
async function setSkin(on) {
  const boxes = document.querySelectorAll('.skin'); for (const b of boxes) { b.checked = on; b.disabled = true; }
  try {
    if (on && !skinPresets) skinPresets = await json('../library/presets-skin.json');
    skin = on;
    for (const f of new Set([...library, ...every, ...classics, ...mine, ...(current ? [current] : [])])) f.looks = (f.plain ??= f.looks).map(l => on ? twin(l) : l);
    for (const c of cards.values()) { c.dirty = true; c.failed = false; c.label(); }
    paintVisible(); if (current) { fill(); drawBig(); } fitNext();
  } catch (e) { console.warn(e); for (const b of boxes) b.checked = skin; $('status').textContent = 'Udgaverne med ægte hudfarve kunne ikke hentes. Prøv igen.'; }
  for (const b of boxes) b.disabled = false;
}

/* ---------- highlight recovery ---------- */
/* LightCraft's Highlights, before the look: detail in the brightest tones of a RAW, midtones left alone. It follows the surroundings in the
   photo, which a LUT cannot, so the LUT gets a tone curve set to match it (engine/src/highlights.rs). No look uses the Light controls itself.
   On a finished photo Highlights only turns the sky grey, so there the LUT is shown. */
const LIGHT = { highlights: -75 }; let recover = false;
const recovered = l => recover ? { ...l, id: `${l.id}-hoejlys`, name: `${l.name}, højlys`, settings: { ...l.settings, light: LIGHT }, src: { ...l.src, light: true } } : l;
function recoverNote(text) { $('recoverNote').textContent = text ?? `Mere tegning i skyer og andet lyst, både i preset og LUT.${photo?.raw ? '' : ' Presettets højlys er kun til RAW, så her vises LUT\'en.'}`; }
async function setRecover(on) {
  const boxes = document.querySelectorAll('.recover'), mark = (v, wait) => { for (const b of boxes) { b.checked = v; b.parentElement.classList.toggle('working', wait); } };
  recover = on; if (current) fill(); mark(on, on && !!photo?.raw); recoverNote(on && photo?.raw ? 'Henter lyset frem …' : undefined); redraw();
  let bad; try { await redevelop(); } catch (e) { console.warn(e); bad = 'Det kunne ikke vises på dette foto. Prøv igen.'; }
  if (recover !== on) return;                      // (switched again meanwhile)
  if (bad) { recover = false; redraw(); }
  mark(recover, false); recoverNote(bad);
}

/* ---------- corrections, the same for every look ---------- */
/* Exposure, white balance and saturation work on the photo before the look, in the preview only: presets and LUT files are the
   look alone. The formulas are LightCraft's Exposure and gains on linear Rec.2020. */
const adj = { ev: 0, temp: 0, tint: 0, sat: 0 };
const satur = () => 1 + adj.sat * (adj.sat > 0 ? .008 : .01), LUMA = [.2627, .678, .0593];
const signed = (v, d) => `${v > 0 ? '+' : v < 0 ? '−' : ''}${Math.abs(v).toLocaleString('da-DK', { minimumFractionDigits: v ? d : 0 })}`;
const gains = () => { const g = [2 ** (adj.temp * .004), 2 ** (-adj.tint * .003), 2 ** (-adj.temp * .007)], y = .2627 * g[0] + .678 * g[1] + .0593 * g[2]; return g.map(v => v / y); };
const preKey = () => `${adj.ev}|${adj.temp}|${adj.tint}|${adj.sat}`;
function redraw() { for (const c of cards.values()) c.dirty = true; paintVisible(); if (current) drawBig(); }
function setAdjust(name, v, done) {
  if (name) adj[name] = v; else for (const k in adj) adj[k] = 0;
  for (const i of document.querySelectorAll('#adjust input')) { const n = i.name, t = n === 'ev' ? `${signed(adj.ev, 1)} EV` : signed(adj[n], 0); i.value = adj[n]; i.setAttribute('aria-valuetext', t); i.nextElementSibling.textContent = t; }
  const on = Object.values(adj).some(Boolean); $('adjReset').hidden = !on; $('adjOpen').firstElementChild.textContent = on ? 'Justeret' : 'Justér'; $('adjOpen').classList.toggle('on', on);
  redraw();
  if (done) {
    try { localStorage.adjust = JSON.stringify(adj); } catch { /* private mode */ }
    redevelop().catch(e => console.warn(e));
  }
}
const lightKey = () => `${adj.ev}|${recover}`;
/** The photo to put looks on, and what the GPU still has to do to it. */
const corrected = (p, size, developed = true) => { const x = developed && p.exp?.key === lightKey(); return [(x ? p.exp : p)[size], { scale: exposure(x ? 0 : adj.ev, p.raw, camera), wb: gains(), on: preKey() === '0|0|0|0' ? 0 : 1 + satur() }]; };
/** A RAW holds more light than the picture shows, so LightCraft develops it again with the exposure and the highlights. The GPU does the rest. */
async function redevelop() {
  const p = photo, key = lightKey(); if (!p?.raw || !(recover || adj.ev) || p.exp?.key === key) return;
  const src = await developed({ light: { exposure: adj.ev, ...recover && LIGHT } }); if (photo !== p || lightKey() !== key) return;
  const [big, small] = await Promise.all([scaled(src, Math.min(gpu.slow ? 1200 : 2400, gpu.max)), scaled(src, 640)]); if (photo !== p || lightKey() !== key) return;
  if (p.exp) { gpu.free(p.exp.tBig); gpu.free(p.exp.tSmall); }
  p.exp = { key, tBig: gpu.photo(big), tSmall: gpu.photo(small) }; redraw();
}
/* ---------- photo ---------- */
async function scaled(src, edge) {
  const w = src.width, h = src.height, k = Math.min(1, edge / Math.max(w, h));
  return createImageBitmap(src, { resizeWidth: Math.max(1, Math.round(w * k)), resizeHeight: Math.max(1, Math.round(h * k)), resizeQuality: 'high' });
}
function pixels(bitmap) {
  const c = new OffscreenCanvas(bitmap.width, bitmap.height), x = c.getContext('2d', { willReadFrequently: true });
  x.drawImage(bitmap, 0, 0);
  const d = x.getImageData(0, 0, c.width, c.height).data, o = new Uint8Array(d.length / 4 * 3);
  for (let i = 0, k = 0; i < d.length; i += 4) { o[k++] = d[i]; o[k++] = d[i + 1]; o[k++] = d[i + 2]; }
  return o;
}
async function usePhoto(source, name, own, raw = false) {
  const [big, small, tiny] = await Promise.all([scaled(source, Math.min(gpu.slow ? 1200 : 2400, gpu.max)), scaled(source, 640), scaled(source, 360)]);
  if (photo) { gpu.free(photo.tBig); gpu.free(photo.tSmall); if (photo.exp) { gpu.free(photo.exp.tBig); gpu.free(photo.exp.tSmall); } }
  photo = { name, own, raw, w: big.width, h: big.height, big, small, tBig: gpu.photo(big), tSmall: gpu.photo(small), rgb: pixels(tiny) }; recoverNote();
  const c = $('photoThumb'), k = Math.max(c.width / small.width, c.height / small.height);
  c.getContext('2d').drawImage(small, (c.width - small.width * k) / 2, (c.height - small.height * k) / 2, small.width * k, small.height * k);
  for (const card of cards.values()) card.dirty = true;
  paintVisible(); if (current) { drawBig(); showMatch(); }
}
async function openPhoto(file) {
  const say = t => { $('photoMsg').textContent = t; };
  try {
    if (RAW.test(file.name)) {
      say('Åbner RAW-filen …');
      cameraWorker ??= spawn(here('camera-worker.js'));
      const bytes = await file.arrayBuffer(), model = await cameraWorker.ask('open', { bytes }, { transfer: [bytes] });
      const norm = s => s.toLowerCase().replace(/[^a-z0-9]/g, ''), hit = cameras.find(c => [c.model, ...c.also ?? []].some(m => norm(m) === norm(model))) ?? cameras.find(c => norm(model).endsWith(norm(c.model.replace(/^\S+ /, ''))) && norm(model).startsWith(norm(c.model.split(' ')[0])));
      setCamera(hit, false);                       // (none for a camera without a profile here: another camera's would be wrong)
      photoRaw = file.name; await develop();
      const shown = model.replace(/ CORPORATION/i, '').replace(/^(\S+) \1/i, '$1');
      say(hit ? `Kameraet er en ${hit.name}. Den neutrale profil er lagt under looket.` : `${shown || 'Kameraet'} har ingen profil her, så LightCrafts standardfarver bruges.`);
    } else {
      say('Åbner fotoet …'); const b = await createImageBitmap(file);
      photoRaw = null; await usePhoto(b, file.name, true); b.close(); say('');
      $('photo').close();
    }
  } catch (e) { console.warn(e); say(RAW.test(file.name) ? 'RAW-filen kunne ikke læses. Prøv en JPEG fra LightCraft.' : 'Filen kunne ikke læses som et billede.'); }
}
let photoRaw = null;
async function developed(settings) {
  const dcp = camera ? await (await fetch(here(`../profiles/${encodeURIComponent(camera.file)}`))).arrayBuffer() : null;
  const d = await cameraWorker.ask('develop', { dcp, edge: gpu.slow ? 1200 : 2000, settings });
  return createImageBitmap(new ImageData(d.rgba, d.width, d.height));
}
async function develop() { await usePhoto(await developed({}), photoRaw, true, true); await redevelop(); }
async function setCamera(c, redo = true) {
  camera = c ?? null; $('camera').value = c?.model ?? ''; $('getCam').hidden = !c;
  $('camNote').textContent = c ? 'Profilen følger med, når du henter presets. Den giver neutrale farver og bløde overgange mod hvid og sort på RAW-filer, før filmlooket lægges på. LUT-filer kan ikke indeholde den.' : 'Vælg dit kamera, så følger en neutral profil med bløde overgange mod hvid og sort med dine presets. Den bruges på RAW-filer, før filmlooket lægges på.';
  try { localStorage.camera = c?.model ?? ''; } catch { /* private mode */ }
  if (redo && photoRaw) { $('photoMsg').textContent = 'Fremkalder igen …'; await develop(); $('photoMsg').textContent = ''; }
}

/* ---------- cards ---------- */
const seen = new IntersectionObserver(es => { for (const e of es) { const c = cards.get(e.target.dataset.key); if (c) { c.visible = e.isIntersecting; } } paintVisible(); }, { rootMargin: '300px' });
let painting = false;
async function paintVisible() {
  if (painting || !photo) return; painting = true;
  try {
    for (;;) {
      const c = [...cards.values()].find(c => c.visible && c.dirty && !c.failed); if (!c) break;
      c.dirty = false; const l = c.film.looks[c.film.at ?? 0];
      try {
        const t = await lookTable(l, THUMB), cv = c.canvas, r = Math.min(2, devicePixelRatio), w = Math.round((cv.clientWidth || 290) * r), h = Math.round(w * 2 / 3);
        const a = photo.w / photo.h, k = 1.5 / a, uv = k < 1 ? [(1 - k) / 2, 0, k, 1] : [0, (1 - 1 / k) * .35, 1, 1 / k];
        const [pic, e] = corrected(photo, w > 760 ? 'tBig' : 'tSmall'); gpu.draw(w, h, pic, null, t, 0, uv, e);
        if (cv.width !== w || cv.height !== h) { cv.width = w; cv.height = h; }
        cv.getContext('2d').drawImage(gpu.canvas, 0, 0);
      } catch (e) { console.warn(e); c.failed = true; }
    }
  } finally { painting = false; }
}
/* The slider counts in columns, so every step does something on every screen. The size is kept in pixels, for screens of another width. */
const wide = () => $('grid').clientWidth, most = () => Math.max(2, Math.min(12, Math.floor(wide() / 112)));
let cardWidth = 0;
function sizeGrid(cols, by) {
  const max = most(); cols = Math.max(1, Math.min(max, cols ?? Math.round(wide() / (cardWidth || (wide() < 540 ? 180 : 308)))));
  const s = $('size'); s.max = max; s.value = max + 1 - cols; s.setAttribute('aria-valuetext', cols === 1 ? '1 pr. række' : `${cols} pr. række`);
  if ($('grid').style.getPropertyValue('--cols') === String(cols)) return;
  const at = by && [...$('grid').children].find(l => l.getBoundingClientRect().bottom > 120), top = at?.getBoundingClientRect().top;
  $('grid').style.setProperty('--cols', cols); $('grid').style.setProperty('--high', `${Math.round(wide() / cols * .67 + 45)}px`);
  if (at && top < 120) scrollBy(0, at.getBoundingClientRect().top - Math.max(top, 80));      // stay by the same film
  if (by) { cardWidth = wide() / cols; try { localStorage.cardWidth = cardWidth; } catch { /* private mode */ } }
  clearTimeout(sizeGrid.t); sizeGrid.t = setTimeout(() => { for (const c of cards.values()) c.dirty = true; paintVisible(); }, 120);
}
function card(film) {
  const canvas = el('canvas', { width: 480, height: 320 }), name = el('b', { textContent: film.title }), sub = el('small');
  const open = el('button', { type: 'button', className: 'card' }, canvas, name, sub);
  const tick = el('button', { type: 'button', className: 'tick' });
  const li = el('li', {}, open, tick); li.dataset.key = film.key;
  const c = { film, li, canvas, tick, visible: false, dirty: true };
  c.label = () => {
    const l = film.looks[film.at ?? 0], on = picked.has(l.id);
    sub.textContent = l.busy != null ? 'Regner preset …' : l.failed ? 'Kunne ikke omregnes' : film.sub(l);
    tick.setAttribute('aria-pressed', on); tick.setAttribute('aria-label', `Vælg ${l.name}`); tick.hidden = !l.settings;
    let p = open.querySelector('progress');
    if (l.busy != null) { p ??= open.appendChild(el('progress', { max: 1 })); p.value = l.busy; } else p?.remove();
  };
  open.addEventListener('click', () => show(film));
  tick.addEventListener('click', () => pick(film.looks[film.at ?? 0]));
  c.label(); return c;
}
function list() {
  const q = $('q').value.trim().toLowerCase(), kind = new FormData($('filter')).get('kind');
  const classic = kind === 'classic', films = tab === 'mine' ? mine : (classic ? classics : $('every').checked ? every : library).filter(f => (!kind || classic || f.kind === kind) && (!q || q.split(/\s+/).every(w => f.search.includes(w))));
  const looks = classic || $('every').checked ? films.length : films.reduce((n, f) => n + f.looks.length, 0);
  $('total').textContent = tab === 'mine' ? '' : kind === 'colour' ? `${looks} looks` : `${new Set(films.filter(f => f.kind !== 'colour').map(f => f.title)).size} film, ${looks} looks`;
  const old = new Set(cards.keys());
  const nodes = films.map(f => { old.delete(f.key); if (!cards.has(f.key)) { const c = card(f); cards.set(f.key, c); seen.observe(c.li); } return cards.get(f.key).li; });
  for (const k of old) cards.get(k).visible = false;
  $('grid').replaceChildren(...nodes);
  $('none').hidden = films.length > 0;
  $('none').textContent = tab === 'mine' ? 'Du har ikke tilføjet nogen LUT\'er endnu.' : 'Ingen film passer til søgningen.';
}
function pick(l) {
  picked.has(l.id) ? picked.delete(l.id) : picked.set(l.id, l);
  $('tray').hidden = !picked.size; $('count').textContent = `${picked.size} valgt`;
  for (const c of cards.values()) c.label();
  if (current) $('pick').setAttribute('aria-pressed', picked.has(look().id)), $('pick').textContent = picked.has(look().id) ? 'Valgt til samlet hentning' : 'Vælg til samlet hentning';
}

/* ---------- one look ---------- */
const look = () => current.looks[current.at ?? 0];
function show(film) {
  current = film; $('adjSlot').append($('adjust')); fill(); $('look').showModal(); fit(); drawBig();
}
function fill() {
  const l = look();
  $('lookName').textContent = current.title;
  $('lookMeta').textContent = current.meta;
  $('papersName').textContent = current.kind === 'colour' ? 'Udgave' : 'Kopieret på';
  $('papers').hidden = current.looks.length < 2;
  $('papers').lastElementChild.replaceChildren(...current.looks.map((x, i) => {
    const b = el('button', { type: 'button', textContent: x.paper ?? 'Selve filmen' }); b.setAttribute('aria-pressed', i === (current.at ?? 0));
    b.addEventListener('click', () => {
      if (current.single) { current = every.find(f => f.looks[f.at] === x || f.looks[f.at].id === x.id); fill(); drawBig(); return; }   // each paper has its own card
      current.at = i; const c = cards.get(current.key); if (c) { c.dirty = true; c.label(); paintVisible(); } fill(); drawBig();
    });
    return b;
  }));
  $('getPreset').disabled = !l.settings; $('pick').disabled = !l.settings;
  $('del').hidden = !current.own; $('skinRow').hidden = current.kind === 'bw'; $('vsLut').parentElement.hidden = asLut(l);
  $('pick').setAttribute('aria-pressed', picked.has(l.id)); $('pick').textContent = picked.has(l.id) ? 'Valgt til samlet hentning' : 'Vælg til samlet hentning';
  showMatch();
}
async function showMatch() {
  const l = look(), p = photo; $('refit').hidden = true;
  if (l.busy != null) { $('match').textContent = `Regner preset, ${Math.round(l.busy * 100)} %`; return; }
  if (!l.settings) { $('match').textContent = l.failed ? 'LUT\'en kunne ikke regnes om til et preset.' : 'Venter på at blive regnet om.'; return; }
  $('match').textContent = `Presettet matcher ${skin && l.src.skin ? 'LUT\'en med ægte hud' : 'LUT\'en'} ${pct(l.match)} på typiske fotos.`;
  if (!p?.own) return;
  try {
    const s = await engine.ask('score', { src: l.src, settings: l.settings, rgb: p.rgb });
    if (current && look() === l && photo === p) { $('match').textContent = `Presettet matcher LUT'en ${pct(s)} på dit foto.`; $('refit').hidden = s >= 99 || l.fitted === p; }
  } catch (e) { console.warn(e); }
}
function fit() {
  if (!photo || !$('look').open) return;
  const v = $('view'), k = Math.min(v.clientWidth / photo.w, v.clientHeight / photo.h), w = Math.floor(photo.w * k), h = Math.floor(photo.h * k), s = $('split');
  Object.assign($('big').style, { width: `${w}px`, height: `${h}px` });
  Object.assign(s.style, { width: `${w + 44}px`, height: `${h}px`, left: `${(v.clientWidth - w) / 2 - 22}px`, top: `${(v.clientHeight - h) / 2}px` });
}
let frame = 0;
function drawBig() { cancelAnimationFrame(frame); frame = requestAnimationFrame(drawNow); }
async function drawNow() {
  if (!current || !photo) return;
  const l = look(), p = photo, only = asLut(l), vs = $('vsLut').checked && !only, c = $('big');
  $('tagL').textContent = vs ? 'LUT' : 'Før'; document.querySelector('.tag.r').textContent = only ? 'LUT' : 'Preset';
  try {
    const [b, a] = await Promise.all([lookTable(l, FULL), vs ? lutTable(l, FULL) : null]);
    if (!current || look() !== l || photo !== p) return;
    const r = Math.min(devicePixelRatio, 2) * (gpu.slow ? .5 : 1), w = Math.max(1, Math.min(p.w, Math.round((c.clientWidth || p.w) * r))), h = Math.max(1, Math.round(w * p.h / p.w));
    const [pic, e] = corrected(p, 'tBig'), cut = $('split').value / 100, x = c.getContext('2d');
    gpu.draw(w, h, pic, a, b, cut, undefined, e);
    if (c.width !== w || c.height !== h) { c.width = w; c.height = h; }
    x.drawImage(gpu.canvas, 0, 0);
    if (vs && recover && cut > 0) { const s = Math.max(1, Math.round(w * cut)), [q, f] = corrected(p, 'tBig', false); gpu.draw(w, h, q, null, a, 0, undefined, f); x.drawImage(gpu.canvas, 0, 0, s, h, 0, 0, s, h); }   // the LUT has its own highlights
    if (pic !== p.tBig && !a && cut > 0) { const s = Math.max(1, Math.round(w * cut)); gpu.draw(w, h, p.tBig, null, b, 1); x.drawImage(gpu.canvas, 0, 0, s, h, 0, 0, s, h); }   // before: the photo as it was
  } catch (e) { console.warn(e); $('match').textContent = 'Looket kunne ikke vises. Tjek forbindelsen, og prøv igen.'; }
}

/* ---------- own LUTs ---------- */
function ownFilm(r) {
  const l = { id: r.id, own: true, name: r.name, group: 'Mine LUT\'er', src: r.src, settings: r.settings, match: r.match, log: r.log };
  const t = twin(l); Object.assign(t, { settings: r.skin?.settings ?? null, match: r.skin?.match });
  return { plain: [l], key: r.id, own: true, title: r.name, kind: 'own', looks: [skin ? t : l], record: r, meta: r.src.cineon ? 'Din egen LUT. Lavet til Cineon-log og oversat, så den passer til færdige fotos.' : r.log ? 'Ligner en LUT til LOG-video og passer næppe til almindelige fotos.' : 'Din egen LUT', sub: x => x.settings ? `Match ${pct(x.match)}` : 'Venter' };
}
const ERR = { nosize: 'der mangler en LUT-størrelse', hald: 'billedet er ikke en HaldCLUT', combined: 'filen blander 1D og 3D', size: 'LUT-størrelsen understøttes ikke', domain: 'værdiområdet er ugyldigt', row: 'der er en ugyldig linje' };
async function addLuts(files) {
  setTab('mine'); const bad = [];
  for (const f of files) try {
    let src;
    if (/\.png$/i.test(f.name)) {
      const b = await createImageBitmap(f, { colorSpaceConversion: 'none' }); if (b.width !== b.height) throw new Error('hald');
      const x = new OffscreenCanvas(b.width, b.height).getContext('2d'); x.drawImage(b, 0, 0); src = { rgba: new Uint8Array(x.getImageData(0, 0, b.width, b.height).data.buffer), side: b.width };
    } else { const text = await f.text(); src = { text, cineon: /^\s*#.*Input:\s*Cineon/im.test(text) }; }
    const { log } = await engine.ask('check', { src });
    const r = { id: `own-${crypto.randomUUID?.() ?? Date.now() + '-' + Math.random().toString(36).slice(2)}`, name: f.name.replace(/\.[^.]+$/, '').replaceAll('_', ' '), src, log, at: Date.now() };
    mine.unshift(ownFilm(r)); store.put(r);
  } catch (e) { bad.push(`${f.name}: ${ERR[e.message] ?? (e.message.startsWith('count') ? 'antallet af værdier passer ikke med størrelsen' : 'filen kunne ikke læses')}.`); }
  $('status').textContent = bad.join(' '); list(); fitNext();
}
let fitting = null;
async function refit(film, l, rgb, p) {
  fitting = film; l.busy = 0; const c = () => cards.get(film.key)?.label(), detail = () => current === film && look() === l && showMatch(); c(); detail();
  fitter ??= spawn(here('engine-worker.js'));
  try {
    const r = await fitter.ask('fit', { src: l.src, photo: rgb }, { progress: v => { l.busy = v; c(); detail(); } });
    forget(l); l.settings = r.settings; l.match = r.match; l.fitted = p;
    if (film.own) { const got = { settings: r.settings, match: r.match }; Object.assign(film.record, l.src.skin ? { skin: got } : got); store.put(film.record); }
  } catch (e) { if (e.message !== 'stop') { console.warn(e); l.failed = !l.settings; } }
  l.busy = null; fitting = null; c();
  const k = cards.get(film.key); if (k) k.dirty = true; paintVisible();
  if (current === film) { fill(); drawBig(); }
}
async function fitNext() {
  if (fitting) return;
  for (;;) { const f = mine.find(f => !f.looks[0].settings && !f.looks[0].failed); if (!f) break; await refit(f, f.looks[0], photo?.own ? photo.rgb : new Uint8Array(), photo?.own ? photo : null); }
}

/* ---------- downloads ---------- */
const NOTICE = {
  own: 'Lysbord, https://github.com/thyholm1234/lysbord\nCC BY-NC-SA 4.0, https://creativecommons.org/licenses/by-nc-sa/4.0/\nMay also be used on photos and video in paid work. The file itself may not be sold.',
  Fotufilm: 'Derived from Fotufilm film data, https://fotufilm.com, https://github.com/DhaliwalX/fotufilm-engine\nCopyright 2026 MUAStudio Inc. CC BY-SA 4.0, https://creativecommons.org/licenses/by-sa/4.0/\nModified by Lysbord, https://github.com/thyholm1234/lysbord',
  Negs: 'Derived from film data in Negs by Noah Haasis, https://github.com/noahhaasis/negs\nMade with the method and generic dyes of spektrafilm by Andrea Volpato, https://github.com/andreavolpato/spektrafilm\nCC BY-SA 4.0, https://creativecommons.org/licenses/by-sa/4.0/\nModified by Lysbord, https://github.com/thyholm1234/lysbord',
  spektrafilm: 'Derived from spektrafilm by Andrea Volpato, https://github.com/andreavolpato/spektrafilm\nCC BY-SA 4.0, https://creativecommons.org/licenses/by-sa/4.0/\nModified by Lysbord, https://github.com/thyholm1234/lysbord',
};
const notice = l => l.own ? '' : NOTICE[l.source ?? 'own'];
/** One block per licence, with the looks it covers. */
const notices = looks => [...Map.groupBy(looks.filter(notice), notice)].map(([n, ls]) => `${n}\n${ls.map(l => `- ${l.name}`).join('\n')}\n`).join('\n');
const cube = async l => (notice(l) && notice(l).replace(/^/gm, '# ') + '\n') + await engine.ask('text', { src: l.src, title: l.name });
const files = async (looks, { presets = true, luts = true }) => {
  const out = [];
  if (presets) out.push({ name: 'Lysbord.lcpreset', data: lcpreset(looks.map(recovered), camera, notices(looks)) });
  if (presets && camera) out.push({ name: camera.file, data: new Uint8Array(await (await fetch(here(`../profiles/${encodeURIComponent(camera.file)}`))).arrayBuffer()) });
  if (luts) for (const l of looks.map(recovered)) out.push({ name: `LUT/${fileName(l.name)}.cube`, data: await cube(l) });
  if (notices(looks)) out.push({ name: 'LICENS.txt', data: notices(looks) });
  return out;
};
async function busy(button, text, f) {
  const old = button.textContent; button.disabled = true; button.textContent = text;
  try { await f(); } catch (e) { console.warn(e); button.textContent = 'Kunne ikke hentes'; await new Promise(r => setTimeout(r, 1800)); }
  button.disabled = false; button.textContent = old;
}
$('getPreset').addEventListener('click', e => busy(e.currentTarget, 'Henter …', async () => {
  const l = look(), r = recovered(l);
  camera ? save(`${fileName(r.name)}.zip`, await zip(await files([l], { luts: false }))) : save(`${fileName(r.name)}.lcpreset`, lcpreset([r], null, notices([l])));
}));
$('getLut').addEventListener('click', e => busy(e.currentTarget, 'Henter …', async () => { const l = recovered(look()); save(`${fileName(l.name)}.cube`, await cube(l)); }));
$('getAll').addEventListener('click', e => busy(e.currentTarget, 'Pakker …', async () => save('Lysbord.zip', await zip(await files([...picked.values()], {})))));
$('getCam').addEventListener('click', async () => save(camera.file, await (await fetch(here(`../profiles/${encodeURIComponent(camera.file)}`))).blob()));

/* ---------- wiring ---------- */
function setTab(t) {
  tab = t; for (const b of document.querySelectorAll('nav button')) b.setAttribute('aria-pressed', b.dataset.tab === t);
  $('filter').hidden = t === 'mine'; $('mineTop').hidden = t !== 'mine'; (t === 'mine' ? $('mineTop') : document.querySelector('#filter .opts')).append($('adjOpen'), $('size').parentElement); $('status').textContent = '';
  list();
}
document.querySelector('nav').addEventListener('click', e => { const t = e.target.closest('button')?.dataset.tab; if (t) setTab(t); });
$('filter').addEventListener('input', e => { if (!e.target.matches('.skin, .recover, #size, #adjust input')) list(); }); $('filter').addEventListener('submit', e => e.preventDefault());
$('clear').addEventListener('click', () => { for (const l of [...picked.values()]) pick(l); });
$('photoBtn').addEventListener('click', () => { $('photoMsg').textContent = ''; $('photo').showModal(); });
$('addPhoto').addEventListener('click', () => $('photoFile').click());
$('photoFile').addEventListener('change', e => { const f = e.target.files[0]; e.target.value = ''; if (f) openPhoto(f); });
$('addLut').addEventListener('click', () => $('lutFile').click());
$('lutFile').addEventListener('change', e => { const f = [...e.target.files]; e.target.value = ''; addLuts(f); });
$('camera').addEventListener('change', e => setCamera(cameras.find(c => c.model === e.target.value)).catch(x => { console.warn(x); $('photoMsg').textContent = 'Fotoet kunne ikke fremkaldes med profilen.'; }));
$('split').addEventListener('input', drawBig); $('vsLut').addEventListener('change', drawBig);
$('pick').addEventListener('click', () => pick(look()));
for (const i of document.querySelectorAll('#adjust input')) {
  i.addEventListener('input', () => setAdjust(i.name, +i.value)); i.addEventListener('change', () => setAdjust(i.name, +i.value, true)); i.addEventListener('dblclick', () => setAdjust(i.name, 0, true));
}
$('size').addEventListener('input', () => sizeGrid(+$('size').max + 1 - $('size').value, true)); addEventListener('resize', () => sizeGrid());
$('adjReset').addEventListener('click', () => setAdjust(null, 0, true));
$('adjOpen').addEventListener('click', () => { const open = $('adjHome').hidden; $('adjHome').hidden = !open; $('adjOpen').setAttribute('aria-expanded', open); });
for (const b of document.querySelectorAll('.skin')) b.addEventListener('change', e => { e.stopPropagation(); setSkin(b.checked); });
for (const b of document.querySelectorAll('.recover')) b.addEventListener('change', e => { e.stopPropagation(); setRecover(b.checked); });
$('refit').addEventListener('click', () => { if (fitting) { $('match').textContent = 'En anden LUT er ved at blive regnet om. Prøv igen om lidt.'; return; } refit(current, look(), photo.rgb, photo).then(fitNext); });
$('del').addEventListener('click', () => {
  const f = current; $('look').close(); mine = mine.filter(x => x !== f); for (const l of [f.plain[0], f.plain[0].twin]) { if (picked.has(l.id)) pick(l); forget(l); }
  if (fitting === f) { fitter.stop(); fitter = null; } store.remove(f.key); cards.get(f.key)?.li.remove(); cards.delete(f.key); list();
});
$('look').addEventListener('close', () => { current = null; $('adjHome').append($('adjust')); });
for (const d of document.querySelectorAll('dialog')) {
  d.querySelector('[data-close]').addEventListener('click', () => d.close());
  if (!('closedBy' in HTMLDialogElement.prototype)) d.addEventListener('click', e => { if (e.target !== d) return; const r = d.getBoundingClientRect(); if (e.clientX < r.left || e.clientX > r.right || e.clientY < r.top || e.clientY > r.bottom) d.close(); });
}
new ResizeObserver(() => { fit(); if (current) drawBig(); }).observe($('view'));
let depth = 0;
addEventListener('dragenter', e => { if (e.dataTransfer?.types.includes('Files')) { depth++; document.body.classList.add('drop'); } });
addEventListener('dragleave', () => { if (--depth <= 0) { depth = 0; document.body.classList.remove('drop'); } });
addEventListener('dragover', e => e.preventDefault());
addEventListener('drop', async e => {
  e.preventDefault(); depth = 0; document.body.classList.remove('drop');
  const luts = [], photos = [], hald = new Set([64, 125, 216, 343, 512, 729, 1000, 1331, 1728, 2197, 2744, 3375, 4096]);
  for (const f of e.dataTransfer.files) {
    if (/\.cube$/i.test(f.name)) luts.push(f);
    else if (/\.png$/i.test(f.name)) { const b = await createImageBitmap(f).catch(() => null); (b && b.width === b.height && hald.has(b.width) ? luts : photos).push(f); b?.close(); } else photos.push(f);
  }
  if (photos.length) { if (RAW.test(photos[0].name) && !$('photo').open) $('photo').showModal(); await openPhoto(photos[0]); }
  if (luts.length) addLuts(luts);
});

/* ---------- start ---------- */
async function startGpu() {
  gpu = await createGpu(new URLSearchParams(location.search).get('gpu'), async () => {
    tables.clear(); await startGpu(); photo.tBig = gpu.photo(photo.big); photo.tSmall = gpu.photo(photo.small); photo.exp = null; redevelop().catch(e => console.warn(e));
    for (const c of cards.values()) c.dirty = true; paintVisible(); if (current) drawBig();
  });
  $('gpuName').textContent = gpu.name;
}
const json = async p => { const r = await fetch(here(p)); if (!r.ok) throw new Error(p); return r.json(); };
try {
  const [looks, presets, cams, own] = await Promise.all([json('../library/looks.json'), json('../library/presets.json'), json('../profiles/index.json'), store.all(), startGpu()]);
  const KIND = { negative: 'Farvenegativ', slide: 'Diasfilm', cine: 'Biograffilm', bw: 'Sort-hvid', colour: 'Farvelook' }, films = new Map();
  for (const l of looks) {
    if (!presets[l.id]) continue;
    const tint = l.kind === 'colour', sub = tint ? 'Vision3 500T på 2383' : [KIND[l.kind], l.iso && `ISO ${l.iso}`, l.year, l.note, l.source && `Data fra ${l.source}`].filter(Boolean).join(' · ');
    if (!films.has(l.film)) films.set(l.film, { key: l.film, title: l.film, kind: l.kind, maker: l.maker, looks: [], meta: sub, search: '', sub: x => { const n = films.get(l.film).looks.length - 1, on = tint ? x.paper : x.paper ? `På ${x.paper}` : sub.replace(/ · Data fra .*/, ''); return n ? `${on} + ${n} ${n > 1 ? 'andre' : 'anden'}` : on; } });
    const f = films.get(l.film); f.looks.push({ id: l.id, name: tint ? `${l.film}, ${l.print.toLowerCase()}` : l.print ? `${l.film} på ${l.print}` : l.film, paper: l.print, group: `Film · ${KIND[l.kind]}`, source: l.source, era: l.era, kind: l.kind, src: { lib: l.id }, ...presets[l.id] });
    f.search = `${f.title} ${f.meta} ${f.looks.map(x => x.paper).join(' ')}`.toLowerCase();
  }
  for (const f of films.values()) f.at = Math.max(0, f.looks.findIndex(l => l.paper === 'Polymax Grade 2'));   // the normal grade
  for (const f of films.values()) if (f.kind === 'colour') f.at = 1;
  const first = ['Kodak Portra 400', 'Kodak Vision3 250D 5207', 'Kodachrome 64', 'Technicolor Process 4', 'Teal og orange', 'Fuji Superia X-Tra 400', 'Kodak Tri-X 400', 'Fuji Velvia 50', 'Kodak Gold 200', 'Kodak Ektar 100', 'Fuji Pro 400H', 'CineStill 800T', 'Ilford HP5 Plus 400', 'Fuji Velvia 100', 'Kodachrome 25', 'Kodak Vision3 500T 5219'];
  const rank = f => { const i = first.indexOf(f.key); return i < 0 ? 99 : i; };
  library = [...films.values()].sort((a, b) => rank(a) - rank(b) || a.title.localeCompare(b.title, 'da', { numeric: true }));
  every = library.flatMap(f => f.looks.map((l, at) => ({ ...f, key: `alle:${l.id}`, single: true, at, search: `${f.title} ${f.meta} ${l.paper ?? ''}`.toLowerCase(), sub: x => f.kind === 'colour' ? x.paper : x.paper ? `På ${x.paper}` : 'Selve filmen' })));
  // one card for each decade's film on the print it was shown on, oldest first
  classics = every.filter(f => f.looks[f.at].era).map(f => ({ ...f, search: `${f.search} ${f.looks[f.at].era}`, sub: x => [x.era, x.paper && `På ${x.paper}`].filter(Boolean).join(' · ') }))
    .sort((a, b) => a.looks[a.at].era.localeCompare(b.looks[b.at].era) || a.title.localeCompare(b.title, 'da', { numeric: true }));
  cameras = cams; $('camera').append(...cams.map(c => el('option', { value: c.model, textContent: c.name })));
  mine = own.sort((a, b) => b.at - a.at).map(ownFilm);
  let saved = ''; try { saved = localStorage.camera ?? ''; } catch { /* private mode */ }
  try { const a = JSON.parse(localStorage.adjust ?? '{}'); for (const k in adj) adj[k] = Math.max(k === 'ev' ? -2 : -100, Math.min(k === 'ev' ? 2 : 100, +a[k] || 0)); } catch { /* private mode */ }
  try { cardWidth = +localStorage.cardWidth || 0; } catch { /* private mode */ }
  sizeGrid(); setAdjust('ev', adj.ev);
  if (saved) setCamera(cameras.find(c => c.model === saved), false);
  list();
  const img = await createImageBitmap(await (await fetch(here('../img/eksempel.webp'))).blob());
  await usePhoto(img, 'Eksempelfoto', false); fitNext();
} catch (e) { console.error(e); $('none').hidden = false; $('none').textContent = 'Lysbord kunne ikke starte. Genindlæs siden, eller prøv en nyere browser.'; }

$('licences').addEventListener('toggle', async e => {
  const box = $('licenceText');
  if (!e.target.open || box.textContent) return;
  try { const r = await fetch(here('../licenser.txt')); if (!r.ok) throw new Error('fetch'); box.textContent = await r.text(); }
  catch { e.target.open = false; }
});
