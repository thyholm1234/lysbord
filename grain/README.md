# Lysbord Korn

Filmkorn til [LightCraft](https://github.com/storytold/lightcraft), med 39 films eget korn eller korn fra dine egne scanninger. LightCraft har ikke plugins, så Lysbord Korn er et lille program, som LightCraft åbner fotoet i og henter det tilbage fra.

## Installer
Kræver Rust 1.95+.
```sh
cargo build --release
install -Dm755 target/release/lysbord-korn ~/.local/bin/lysbord-korn
```
Skriv derefter programmets fulde sti i LightCraft under **Settings ▸ General ▸ External Editing ▸ Other editor**, for eksempel `/home/navn/.local/bin/lysbord-korn`. Behold formatet TIFF (16 bit er bedst).

## Brug
1. Gør fotoet færdigt i LightCraft, og vælg **Photo ▸ Edit In ▸ Edit in Other Editor** (Ctrl+Alt+E). LightCraft laver en kopi ved siden af originalen.
2. Vælg et korn, eller tilføj dit eget. Klik på fotoet for at se det i fuld størrelse, og hold mellemrum nede for at se det uden korn.
3. Tryk **Gem til LightCraft**, og gå tilbage. Kopien opdateres af sig selv.

Vil du ændre kornet, så lad vinduet stå åbent og gem igen. Senere: højreklik på kopien i LightCraft, vælg **Edit In ▸ Open Original in Other Editor**, og bagefter **Reload from Disk**, hvis den ikke opdateres selv. Kornet lægges på det rene billede, aldrig oven på det gamle korn. De rene billeder til de 10 seneste fotos ligger i `~/.cache/lysbord-korn`.

## Filmens eget korn
Vælg en film øverst, for eksempel Portra 400 eller Tri-X 400. Styrke, farve og fordeling mellem skygger og højlys kommer fra producenternes datablade (RMS-kornethed for hvert farvelag) og er fulgt gennem papirkopien. Data og model er fra [Spectral Film LUT](https://github.com/JanLohse/spectral_film_lut) af Jan Lohse (MIT, se [licensen](../LICENSE-SPECTRAL-FILM-LUT)). Flere films kurver er skøn efter en lignende film, tilpasset filmens egen kornethed.

100 % og 1,0 × er som en skarp scanning af filmen i dens eget format: 36 mm bredt for fotofilm, 24,9 mm for biograffilm. Større korn svarer til et mindre format. Se det ved 100 %, for på et helt foto på skærmen bliver kornet udjævnet.

## Eget korn
Et billede (PNG, JPEG, TIFF eller WebP) på mindst 500 × 500 punkter, gerne 2000 eller mere. Bedst er en skarp scanning af et jævnt, mellemgråt stykke film uden støv. Ujævnt lys bliver fjernet. Billedet regnes til gråt; farve i kornet styres med skyderen. Kornbillederne ligger i `~/.local/share/lysbord-korn` og kan slettes der.

## Uden vindue
```sh
lysbord-korn --film                       # viser filmene
lysbord-korn --brug --film "Kodak Portra 400" foto-Edit.tif     # styrke 50 er som filmen
lysbord-korn --brug --korn mitkorn.png --styrke 30 --størrelse 1 foto1-Edit.tif foto2-Edit.tif
```
Filerne overskrives. Udeladte valg er de sidst brugte.

Skrevet i Rust; `src/grain.rs` er kornet, `src/tif.rs` filen, `src/app.rs` vinduet. Prøv med `cargo test`.

## Licens
Copyright (C) 2026 thyholm1234. Koden er under [AGPL-3.0-or-later](../LICENSE). Korndataene er regnet ud fra Spectral Film LUT af Jan Lohse ([MIT](../LICENSE-SPECTRAL-FILM-LUT)). Resten står i [THIRD_PARTY.md](../THIRD_PARTY.md). Dine fotos er dine.

Filmnavne er varemærker, der tilhører deres ejere, og bruges kun til at beskrive, hvad der er simuleret. Lysbord er ikke forbundet med dem.
