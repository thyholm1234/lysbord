"""Smoke test of the page in Chrome, with every drawing method, on desktop and phone.
   pip install playwright; serve web/ (python3 -m http.server -d web 8078); python3 tools/check/app.py [url] [chrome] [raw file]"""
import asyncio, json, sys
from playwright.async_api import async_playwright
URL = sys.argv[1] if len(sys.argv) > 1 else 'http://localhost:8078/'
CHROME = sys.argv[2] if len(sys.argv) > 2 else '/usr/bin/google-chrome'
RAW = sys.argv[3] if len(sys.argv) > 3 else None
SOFT = ['--enable-unsafe-webgpu', '--enable-features=Vulkan', '--use-vulkan=swiftshader', '--use-webgpu-adapter=swiftshader', '--use-angle=swiftshader', '--enable-unsafe-swiftshader']   # no graphics card needed
PIX = "()=>{const c=document.getElementById('big'),x=document.createElement('canvas');x.width=200;x.height=130;const k=x.getContext('2d');k.drawImage(c,0,0,200,130);return [...k.getImageData(0,0,200,130).data]}"
SET = "([n,v,done])=>{const i=document.querySelector(`#adjust input[name=${n}]`);i.value=v;i.dispatchEvent(new Event('input'));if(done)i.dispatchEvent(new Event('change'))}"
OPEN = "async n=>{const t=new DataTransfer();t.items.add(new File([await (await fetch('test-raw')).blob()],n));const i=document.getElementById('photoFile');i.files=t.files;i.dispatchEvent(new Event('change'))}"
async def main():
    bad = 0
    def check(ok, what):
        nonlocal bad; bad += not ok; print('ok  ' if ok else 'FEJL', what)
    async with async_playwright() as p:
        b = await p.chromium.launch(executable_path=CHROME, args=SOFT)
        for gpu in ('webgpu', 'webgl', 'cpu'):
            for name, w, h in (('computer', 1300, 900), ('mobil', 390, 844)):
                g = await b.new_page(viewport={'width': w, 'height': h}); errors = []; g.on('pageerror', lambda e: errors.append(str(e)))
                await g.goto(f'{URL}?gpu={gpu}'); await g.wait_for_timeout(6000); t = f'{gpu} {name}:'
                check(await g.locator('#grid li').count() > 50, f'{t} biblioteket vises')
                check(await g.evaluate('document.documentElement.scrollWidth <= innerWidth'), f'{t} siden er ikke for bred')
                await g.click('#grid li:nth-child(1) .card'); await g.wait_for_timeout(2500); was = await g.evaluate(PIX)
                check(max(was[:-1:4]) > 40, f'{t} fotoet tegnes')
                for n, v in (('ev', 1), ('temp', 40), ('tint', 40), ('sat', -100)):
                    await g.evaluate(SET, [n, v, False]); await g.wait_for_timeout(900 if gpu != 'cpu' else 2500); check(await g.evaluate(PIX) != was, f'{t} {n} ændrer visningen'); await g.evaluate(SET, [n, 0, False])
                base = await g.evaluate(PIX); await g.check('#recoverRow input')
                await g.wait_for_timeout(1500 if gpu != 'cpu' else 3500); on = await g.evaluate(PIX); lit = [y - x for x, y in zip(base, on) if 190 < x < 255]; dark = [abs(y - x) for x, y in zip(base, on) if x < 90]
                check(-25 < sum(lit) / len(lit) < -1 and sum(dark) / len(dark) < 2.5, f'{t} højlys i LUT: lyst {sum(lit) / len(lit):.1f}, mørkt {sum(dark) / len(dark):.1f} af 255')
                await g.evaluate("()=>{const f=URL.createObjectURL;URL.createObjectURL=b=>{window.saved=b.text();return f.call(URL,b)}}"); await g.click('#getLut'); await g.wait_for_timeout(1500); cube = await g.evaluate('window.saved'); check('LUT_3D_SIZE 49' in cube and 'højlys' in cube, f'{t} højlys er i LUT-filen')
                await g.click('#getPreset'); await g.wait_for_timeout(500)   # (a sandboxed Chrome saves where this script cannot read)
                s = json.loads(await g.evaluate('window.saved'))['presets'][0]; check(s['settings'].get('light') == {'highlights': -75} and 'højlys' in s['name'], f'{t} højlys er i presettet')
                await g.uncheck('#recoverRow input'); await g.click('#getPreset'); await g.wait_for_timeout(500); check('"light"' not in await g.evaluate('window.saved'), f'{t} højlys kan slås fra')
                await g.keyboard.press('Escape')
                await g.locator('#size').focus(); a = await g.evaluate("document.getElementById('grid').style.getPropertyValue('--cols')"); await g.keyboard.press('End'); check(await g.evaluate("document.getElementById('grid').style.getPropertyValue('--cols')") == '1' != a, f'{t} størrelsen kan ændres')
                check(not errors, f'{t} ingen fejl {errors}'); await g.close()
        if RAW:
            g = await b.new_page(viewport={'width': 1300, 'height': 900}); await g.goto(f'{URL}?gpu=webgl'); await g.wait_for_timeout(4000)
            await g.route('**/test-raw', lambda r: r.fulfill(path=RAW, content_type='application/octet-stream'))   # (a sandboxed Chrome cannot read the path itself)
            await g.evaluate(OPEN, RAW.rsplit('/', 1)[-1])
            for _ in range(60):                       # (wait_for_function needs eval, which the page's own policy blocks)
                await g.wait_for_timeout(1000); said = await g.inner_text('#photoMsg')
                if any(x in said for x in ('lagt under', 'ingen profil', 'kunne ikke')): break
            opened = 'lagt under' in said or 'ingen profil' in said; check(opened, f'RAW åbnes: {said}')
        if RAW and opened:
            await g.keyboard.press('Escape'); await g.click('#grid li:nth-child(1) .card'); await g.wait_for_timeout(1500)
            for ev in (1, -1):
                await g.evaluate(SET, ['ev', ev, False]); await g.wait_for_timeout(700); q = await g.evaluate(PIX)
                await g.evaluate(SET, ['ev', ev, True]); await g.wait_for_timeout(15000); d = [abs(x - y) for x, y in zip(q, await g.evaluate(PIX))]
                check(sum(d) / len(d) < 3, f'RAW {ev:+} EV: hurtigvisning mod LightCraft {sum(d) / len(d):.2f} af 255')
            await g.evaluate(SET, ['ev', 0, True]); await g.wait_for_timeout(1500); base = await g.evaluate(PIX); await g.check('#recoverRow input')
            for _ in range(60):
                await g.wait_for_timeout(500)
                if not await g.locator('#recoverRow.working').count(): break
            await g.wait_for_timeout(900); d = [y - x for x, y in zip(base, await g.evaluate(PIX)) if 200 < x < 255]; check(sum(d) / max(1, len(d)) < -2, f'RAW højlys dæmpes {sum(d) / max(1, len(d)):.1f} af 255')
            right = await g.evaluate(PIX); await g.check('#vsLut'); await g.evaluate("()=>{const i=document.getElementById('split');i.value=100;i.dispatchEvent(new Event('input'))}"); await g.wait_for_timeout(2500); d = [abs(x - y) for x, y in zip(await g.evaluate(PIX), right)]; await g.uncheck('#vsLut')
            await g.evaluate("()=>{const i=document.getElementById('split');i.value=50;i.dispatchEvent(new Event('input'))}"); print('     RAW højlys: LUT mod preset, hele billedet', round(sum(d) / len(d), 1))
            await g.uncheck('#recoverRow input'); await g.wait_for_timeout(1500); check(await g.evaluate(PIX) == base, 'RAW højlys kan slås fra')
        await b.close()
    print('Alt i orden' if not bad else f'{bad} fejl'); sys.exit(bool(bad))
asyncio.run(main())
