# Lysbord: noter til den, der udvikler videre

Webapp med filmlooks (LUT'er og LightCraft-presets), som prøves på eget foto. Al behandling sker på brugerens enhed. README.md forklarer brug og opbygning, THIRD_PARTY.md licenserne.

## Aftaler med ejeren
- Svar og skriv brugerflade på dansk. Kode og kodekommentarer er på engelsk.
- Meget simpelt, lækkert UI, der virker på mobil og computer. Følg <https://developer.chrome.com/docs/modern-web-guidance>.
- Preview bruger LightCrafts egen motor. Presets skal ramme deres LUT så præcist som muligt (mål: 99 %).
- Eksponering, hvidbalance og mætning er kun til visningen. De må aldrig ind i presets eller LUT-filer. Der skal ikke være skydere til afrulning.
- Kun data med klar, fri licens. Hver kilde skrives i THIRD_PARTY.md og `tools/licenser-top.txt`; kør derefter `python3 tools/licenses.py`.
- Repoet er offentligt: ingen private fotos, stier eller nøgler. Ejeren fotograferer med Sony A7 IV.

## Kør
```sh
python3 -m http.server -d web 8078      # hurtig udvikling, ingen byggetrin for web/
docker compose up -d --build            # som i drift, port 8080
python3 tools/check/app.py http://localhost:8078/ /usr/bin/google-chrome [foto.dng]   # røgtest, kræver playwright
./build-wasm.sh engine|camera           # kun efter ændringer i Rust; første gang tager det længe
```
Rust 1.95+ (seneste byg: 1.97), mål `wasm32-unknown-unknown`, `wasm-bindgen-cli` 0.2.129. LightCraft hentes som git-afhængighed, v0.24.0.

## Biblioteket
- `library/generate.py <mappe>` laver LUT'erne. Mappen skal indeholde tre kloner: `fotufilm-engine` (DhaliwalX, ad0eec95), `spektrafilm` (andreavolpato, 3bb2c2d2) og `negs` (noahhaasis, 1eeef541). Kræver `spectral_film_lut==0.20.1`.
- `library/more_films.py` omregner de tre kilder, `classics.py` er Technicolor og sølvprint, `colours.py` er farvelooks.
- `cargo run --release --example fit_library -- ../web/library` (i `engine/`) finder presets. Resultaterne ligger i `engine/fits`, så kun nye looks regnes. Slet et looks fil for at regne det igen. `<id>.skin.json` er udgaven med ægte hudfarve (`engine/src/skin.rs`).
- `library/cameras.py <rawtoaces-data v1.1.0>` laver de 38 kameraprofiler af laboratoriemålinger. `tools/check/profiles.py` kører dem gennem LightCrafts egen kode.

## Værd at vide
- `web/js/gpu.js` har tre tegnemetoder (WebGPU, WebGL 2, processor), der skal give det samme. Ret altid alle tre.
- Eksponering: `exposure()` i gpu.js er hurtigvisningen. For RAW fremkalder `camera.wasm` derefter fotoet igen med eksponeringen. Hvidbalance og mætning klarer GPU'en alene.
- LightCrafts egne RAW-kurver er hårde: standardkurven under en kameraprofil er hvid ved sensorens hvidpunkt (2,5 trin over mellemgrå) og sort 6,5 trin under, og en profil med en ret linje som kurve klipper helt. Derfor har alle profiler kurven fra `library/soft_curve.py`: som standardkurven i mellemtonerne, blød i enderne. Uden profil bruges LightCrafts generelle kurve. De to står som `SOFT_CURVE` og `RAW_CURVE` i gpu.js og skrives ud af `tools/check/tone.rs`.
- Ændres kurven i en profil, skal filnavnet (og dermed `profile` i index.json) også ændres. Ellers kobler LightCraft presettene til den gamle profil.
- LUT'erne regner LightCrafts standardkurve baglæns først (`engine/examples/untone.rs`), fordi filmene forventer scenelys.
- Indstillinger uden `process` regner LightCraft med sin første proces (V1), og så passer farverne ikke med presettet. `web/js/camera-worker.js` sætter derfor altid 28.
- En `.cube` i LightCraft bruger samme profilfelt som kameraprofilen, så på RAW falder den bløde kurve ud, og LightCraft bruger sin egen (til A7 IV en indbygget, ikke `RAW_CURVE`). Målt ΔE 3-4 fra Lysbords LUT-visning. Sammenlign derfor preset + kameraprofil, ikke LUT'en, med Lysbord.
- Tilpasningen vægter toner nær hvid og sort ekstra (`ends` i `engine/src/fit.rs`), ellers rammer afrulningen forbi, selv om matchtallet er højt. `REFIT=1` foran `fit_library` regner alle looks om og beholder den bedste udgave af hver. Den vurderer presettet, som det gemmes: med fire decimaler faldt enkelte looks fra 97 til 53 %.
- Presets er bundet til LightCrafts proces 28. En ny LightCraft-udgave kan kræve nye fits.
- `tools/artifact/build.py <mappe>` laver udgaven til claude.ai (filerne samlet i pakker, hentning via Claude).
- "Hent højlys frem" lægger `light.highlights` −75 i presettet, hvis man vælger det til (ønsket af ejeren; ingen looks bruger selv `light`). Målt på en RAW fra A7 IV: 1,2 gange så meget tegning over L 80 (1,4 over L 88), mellemtoner under 0,2 L mørkere, match med LUT'en højst 1 point lavere (tre looks). `whites` gør hele fotoet mørkere og er fravalgt. På JPEG falder tegningen ved alle styrker, så dér viser siden LUT'en. LUT'en kan ikke følge omgivelserne og har en kurve foran looket (`engine/src/highlights.rs`), valgt så den ligner presettet på samme RAW (tegning over L 80: 1,24 mod 1,23 gange). LightCraft genskaber selv klippede kanaler på RAW.
- `grain/` er Lysbord Korn, et selvstændigt program. LightCraft har ingen plugins; det åbnes som "Other editor" og får én `-Edit.tif`, som skal gemmes samme sted. LightCraft læser den igen, når vinduet får fokus. Stien til programmet skal brugeren selv skrive i LightCraft (værn mod automatik). `library/grain.py` laver `grain/src/films.json`: kornstyrken for hvert farvelag fra Spectral Film LUT, fulgt gennem papirkopien til hver tone. Film med data fra Fotufilm, Negs og spektrafilm har ingen kornmåling her.

## Ikke afprøvet
Presets i selve LightCraft-programmet (kun i dets motor, på en ARW fra A7 IV), ægte hudfarve på mange hudtoner.

## Idéer, der er foreslået, men ikke besluttet
- Højlys-skyder til visningen. En målt profil til A7 IV af samme slags som de 38.
- Sort-hvid: Ilford Delta 100/400, Pan F Plus, XP2 Super, SFX 200, Ortho Plus, Kodak T-Max 400, P3200, Kentmere 100/400. Farve: Ektachrome E100VS.
- Looks: krydsfremkaldt, tonet sort-hvid, falmet print, dag som nat, tofarvet Technicolor, pushet film. Filmkorn.
- Leica: ingen åben licens fundet til Leicas profiler eller Leica Looks.
