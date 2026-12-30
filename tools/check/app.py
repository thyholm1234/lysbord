"""Smoke test of the page in Chrome, with every drawing method, on desktop and phone.
   pip install playwright; serve web/ (python3 -m http.server -d web 8078); python3 tools/check/app.py [url] [chrome] [raw file]"""
import asyncio, sys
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
                await g.keyboard.press('Escape')
                await g.locator('#size').focus(); a = await g.evaluate("document.getElementById('grid').style.getPropertyValue('--cols')"); await g.keyboard.press('End'); check(await g.evaluate("document.getElementById('grid').style.getPropertyValue('--cols')") == '1' != a, f'{t} størrelsen kan ændres')
                check(not errors, f'{t} ingen fejl {errors}'); await g.close()
        if RAW:
            g = await b.new_page(viewport={'width': 1300, 'height': 900}); await g.goto(f'{URL}?gpu=webgl'); await g.wait_for_timeout(4000)
            await g.route('**/test-raw', lambda r: r.fulfill(path=RAW, content_type='application/octet-stream'))   # (a sandboxed Chrome cannot read the path itself)
            await g.evaluate(OPEN, RAW.rsplit('/', 1)[-1])
            try: await g.wait_for_function("/lagt under|ingen profil|kunne ikke/.test(document.getElementById('photoMsg').textContent)", timeout=60000)
            except Exception: pass
            said = await g.inner_text('#photoMsg'); opened = 'lagt under' in said or 'ingen profil' in said; check(opened, f'RAW åbnes: {said}')
        if RAW and opened:
            await g.keyboard.press('Escape'); await g.click('#grid li:nth-child(1) .card'); await g.wait_for_timeout(1500)
            for ev in (1, -1):
                await g.evaluate(SET, ['ev', ev, False]); await g.wait_for_timeout(700); q = await g.evaluate(PIX)
                await g.evaluate(SET, ['ev', ev, True]); await g.wait_for_timeout(15000); d = [abs(x - y) for x, y in zip(q, await g.evaluate(PIX))]
                check(sum(d) / len(d) < 3, f'RAW {ev:+} EV: hurtigvisning mod LightCraft {sum(d) / len(d):.2f} af 255')
        await b.close()
    print('Alt i orden' if not bad else f'{bad} fejl'); sys.exit(bool(bad))
asyncio.run(main())
