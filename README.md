# Lysbord

Bladr i filmlooks på dit eget foto, og hent dem som LUT (`.cube`) og som preset til [LightCraft](https://github.com/storytold/lightcraft).

- **Farvelooks:** Grøn, blå, rød, brun og teal/orange i tre udgaver. De fire første er farvet med kopimaskinens lys, teal/orange er en digital farvekorrektion oven på filmen.
- **Justering:** Eksponering, hvidbalance og mætning til forhåndsvisningen af alle looks. Presets og LUT-filer er uden, for det hører til det enkelte foto. RAW-filer fremkaldes igen med justeringen.
- **Cineon-LUT'er:** LUT'er til Cineon-log, som film-looks i DaVinci Resolve, bliver oversat til færdige fotos, når du tilføjer dem.
- **Ægte hudfarve:** Et valg, der gælder både LUT og preset. Hudtoner beholder fotoets egen farve, mens looket styrer lys og resten af billedet. Valget går efter farven, så træ, sand og andre hudlignende farver kan følge med.
- **Hent højlys frem:** Et tilvalg til RAW-filer. Presettet får LightCrafts Highlights på −75, så skyer og andet lyst får mere tegning, før looket lægges på. Mellemtoner og eksponering røres ikke. LUT'en får i stedet en kurve, der er målt til at ligne og også virker på færdige fotos. Brug kun højlys-presettet på RAW: på en JPEG gør det himlen grå.
- **Klassikere:** Biograflooks fra 1930'erne til 2000'erne: filmen på den kopi, den blev vist på, bleach bypass og Technicolor. Technicolor er en rekonstruktion, se `library/classics.py`.
- **Bibliotek:** 380 looks: 82 film og 5 farvelooks, simuleret med [Spectral Film LUT](https://github.com/JanLohse/spectral_film_lut). Data til 40 af filmene kommer fra [Fotufilm](https://github.com/DhaliwalX/fotufilm-engine), [Negs](https://github.com/noahhaasis/negs) og [spektrafilm](https://github.com/andreavolpato/spektrafilm).
- **Mine LUT'er:** læg egne `.cube`-filer eller HaldCLUT-billeder ind. De regnes om til presets med almindelige indstillinger.
- **Kameralag:** vælg dit kamera, så følger en neutral DCP-profil med presettene. Kæden bliver kamera → neutral → film.
- **RAW:** åbn en RAW-fil direkte. Den fremkaldes med LightCrafts egen RAW-motor.
- **Alt sker på brugerens enhed.** Serveren udleverer kun filer. Browseren har kun lov til at kontakte Lysbords egen adresse (Content Security Policy).

## Kom i gang

```sh
docker compose up -d --build
```

Åbn <http://localhost:8080>. Vælg en anden port med `LYSBORD_PORT=9000 docker compose up -d`.

### WebGPU kræver HTTPS

Browsere slår kun WebGPU til på `localhost` og på HTTPS. Over almindelig HTTP på dit netværk bruger Lysbord WebGL, og farverne er de samme. HTTPS får du på en af to måder:

- Bag din egen reverse proxy: peg den på port 8080.
- Med Caddys eget certifikat, når domænet peger på serveren, og port 80 og 443 er åbne:

  ```sh
  LYSBORD_SITE=lysbord.example.dk docker compose -f compose.yaml -f compose.https.yaml up -d --build
  ```

## Sådan virker det

| Del | Hvad den gør |
|---|---|
| `engine/` | Rust → WebAssembly. LightCrafts farvetrin (v0.24.0) og den søgning, der finder indstillinger, som ligner en LUT. |
| `camera/` | Rust → WebAssembly. LightCrafts RAW-dekoder, kameraprofiler og grundtone. Hentes først, når du åbner en RAW-fil. |
| `web/js/gpu.js` | Tegner fotoet med WebGPU, ellers WebGL 2, ellers processoren. |
| `web/library/` | De færdige LUT'er og presets. |
| `web/profiles/` | Frit licenserede DCP-profiler til 91 kameraer: 53 fra RawTherapee og 38 fra `library/cameras.py`. |
| `library/cameras.py` | Laver neutrale kameraprofiler af laboratoriemålinger af kameraernes farvefølsomhed. |
| `library/soft_curve.py` | Giver alle kameraprofiler en blød, filmisk grundkurve i stedet for LightCrafts, som klipper hårdt i hvid og sort. |
| `library/generate.py` | Laver biblioteket forfra. |

**Preview:** LightCrafts motor regner presettet ud for et gitter af farver (49 × 49 × 49), og GPU'en lægger resultatet på alle billedpunkter. LightCrafts egne GPU-programmer bruger compute shaders, som WebGL ikke har. Derfor er det gitteret, GPU'en får.

**Match:** andelen af farver, hvor preset og LUT højst er ΔE 2 fra hinanden (CIEDE2000). Tallet vises for hvert look. Ligger det under 99 % på dit eget foto, kan du trykke "Tilpas til mit foto".

**Filmene** forventer scenelys, men et foto er allerede fremkaldt. LUT'erne regner derfor først LightCrafts standardkurve baglæns. De er lavet til færdige sRGB-fotos, ikke til LOG-video.

## Begrænsninger

- Presettene er lavet til LightCrafts farveberegning nummer 28 (v0.24.0) og sætter fotoet til den.
- En JPEG har allerede kameraets eget look. Kameralaget virker kun på RAW.
- Korn, halation og skarphed er ikke med. De findes ikke i en LUT.
- Meget mættede farver rammes dårligere end almindelige fotofarver.

## Korn til LightCraft
[Lysbord Korn](grain/README.md) er et lille program, der lægger filmkorn på et foto fra LightCraft, med 39 films eget korn eller korn fra dine egne scanninger.

## Udvikling

Appen er almindelige HTML-, CSS- og JavaScript-moduler uden byggetrin. Kør `caddy run` eller en anden filserver på `web/`. Tilføj `?gpu=webgl`, `?gpu=webgpu` eller `?gpu=cpu` til adressen for at vælge tegnemetode.

De byggede WebAssembly-filer ligger i repoet. Efter ændringer i `engine/` eller `camera/`:

```sh
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.129
./build-wasm.sh
```

Biblioteket laves forfra sådan (`~/film` skal indeholde kilderne, der står i [CLAUDE.md](CLAUDE.md); kun nye looks regnes om til presets):

```sh
pip install spectral_film_lut==0.20.1
python library/generate.py ~/film
(cd engine && cargo run --release --example fit_library -- ../web/library)
```

## Licens

Copyright (C) 2026 thyholm1234.

| Del | Licens | Kort fortalt |
|---|---|---|
| Koden | [AGPL-3.0-or-later](LICENSE) | Alle må bruge, ændre og sælge den. Den, der deler en ændret udgave eller kører den som hjemmeside for andre, skal give brugerne koden på samme vilkår. |
| LUT'er og presets til 41 film | [CC BY-NC-SA 4.0](LICENSE-LIBRARY) med [en ekstra tilladelse](LICENSE-LIBRARY-EXCEPTION) | Brug dem frit på dine fotos og videoer, også betalte. Filerne må deles, når Lysbord nævnes, men ikke sælges. |
| LUT'er og presets til 40 film med `source` i `web/library/looks.json` | [CC BY-SA 4.0](LICENSE-LIBRARY-BY-SA) | Brug dem frit på dine fotos og videoer, også betalte. Deler du filerne, skal du nævne Lysbord og kilden (Fotufilm, Negs eller spektrafilm) og beholde licensen. |
| Dele fra andre | [THIRD_PARTY.md](THIRD_PARTY.md) | Beholder deres egne licenser. |

Presets, du laver af dine egne LUT'er, hører ikke til biblioteket, og Lysbord stiller ingen krav til dem. Kører du en ændret Lysbord for andre, så ret linket til kildekoden nederst på siden. Alle licenstekster står i [web/licenser.txt](web/licenser.txt). Film- og kameranavne tilhører deres ejere og bruges kun til at beskrive, hvad der er simuleret. Lysbord er ikke forbundet med dem.
