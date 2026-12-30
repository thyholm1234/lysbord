import pathlib,re
import shutil,sys
# The claude.ai artifact edition of web/: python3 tools/artifact/build.py <empty output folder>
d=pathlib.Path(sys.argv[1]); shutil.copytree(pathlib.Path(__file__).parents[2]/'web',d,dirs_exist_ok=True)
p=d/'index.html'; s=p.read_text()
s=s.replace('<meta name="description"','<meta name="claude:search" content="Et galleri med filmlooks, som man bladrer i på sit eget foto. Hvert look kan hentes som LUT og som preset til LightCraft, og egne LUT\'er kan regnes om til presets. Mørkt, neutralt gråt som et lysbord med dias. Film emulation LUT library and preset converter.">\n<meta name="description"',1)
s=re.sub(r'<link rel="manifest".*?>\n','',s); p.write_text(s)
p=d/'js/export.js'; s=p.read_text(); i=s.index('export function save')
s=s[:i]+'''let downloads = null;
globalThis.claude?.use?.('downloads').then(x => { downloads = x; }, () => {});
/** Here the viewer's Claude app saves the file, and only common types: anything else goes in a ZIP. */
export async function save(name, data) {
  if (!downloads) throw new Error('downloads');
  if (!name.endsWith('.zip')) { data = await zip([{ name, data: data instanceof Blob ? new Uint8Array(await data.arrayBuffer()) : data }]); name = name.replace(/\\.[^.]+$/, '') + '.zip'; }
  await downloads.save({ filename: name, data });
}
'''
p.write_text(s)
p=d/'js/app.js'; s=p.read_text()
s=s.replace("camera ? save(","await (camera ? save(").replace("notices([l])));\n","notices([l]))));\n").replace("save(`${fileName(l.name)}.cube`","await save(`${fileName(l.name)}.cube`").replace("save('Lysbord.zip'","await save('Lysbord.zip'")
s=s.replace("catch (e) { console.warn(e); button.textContent = 'Kunne ikke hentes';","catch (e) { console.warn(e); button.textContent = e?.code === 'declined' ? 'Ikke hentet' : 'Kunne ikke hentes';")
p.write_text(s)
import json
idx={}; packs=[[]]; size=0
for f in sorted((d/'library/luts').glob('*.gz')):
    b=f.read_bytes()
    if size+len(b)>3_400_000: packs.append([]); size=0
    idx['library/luts/'+f.name]=[f'packs/luts-{len(packs)}.gz',size,len(b)]; packs[-1].append(b); size+=len(b)
out=[(f'packs/luts-{i+1}.gz',b''.join(p)) for i,p in enumerate(packs)]
buf=b''
for f in sorted((d/'profiles').glob('*.dcp')):
    b=f.read_bytes(); idx['profiles/'+f.name]=['packs/profiles.gz',len(buf),len(b)]; buf+=b
out.append(('packs/profiles.gz',buf)); (d/'packs').mkdir(exist_ok=True)
for n,b in out: (d/n).write_bytes(b); print(n,len(b))
(d/'packs/index.json').write_text(json.dumps(idx,ensure_ascii=False,separators=(',',':')))
(d/'js/packs.js').write_text('''// The library's many small files, served here as a few packs: fetch() of one of them reads its slice.
const base = new URL('../', import.meta.url), real = globalThis.fetch.bind(globalThis), packs = new Map();
let index = null;
const pack = name => { if (!packs.has(name)) packs.set(name, real(new URL(name, base)).then(r => { if (!r.ok) throw new Error('fetch'); return r.arrayBuffer(); }).catch(e => { packs.delete(name); throw e; })); return packs.get(name); };
globalThis.fetch = async (url, init) => {
  const href = String(url?.href ?? url);
  if (!/\\.(bin\\.gz|dcp)$/.test(href) || !href.startsWith(base.href)) return real(url, init);
  index ??= real(new URL('packs/index.json', base)).then(r => r.json());
  const at = (await index)[decodeURIComponent(href.slice(base.href.length))];
  if (!at) return new Response(null, { status: 404 });
  return new Response((await pack(at[0])).slice(at[1], at[1] + at[2]));
};
''')
for n in ('app','engine-worker'):
    p=d/f'js/{n}.js'; s=p.read_text(); p.write_text(s.replace('import ',"import './packs.js';\nimport ",1))
import shutil; shutil.rmtree(d/'library/luts'); [f.unlink() for f in (d/'profiles').glob('*.dcp')]

p=d/'js/export.js'; s=p.read_text()
a="name = name.replace(/\\.[^.]+$/, '') + '.zip'"; assert a in s
p.write_text(s.replace(a,"name = name.replace(/\\.cube$/, ' LUT').replace(/\\.(lcpreset|dcp)$/, '') + '.zip'"))
