# Dele fra andre

| Hvad | Hvor | Licens |
|---|---|---|
| [LightCraft](https://github.com/storytold/lightcraft) v0.24.0 og [craft-libs](https://github.com/storytold/craft-libs) | `web/wasm/`, brugt af `engine/` og `camera/`; RAW-kurven i `web/js/gpu.js` | MIT eller Apache-2.0 (`LICENSE-LIGHTCRAFT-*`) |
| [Spectral Film LUT](https://github.com/JanLohse/spectral_film_lut) 0.20.1 af Jan Lohse | `web/library/luts/` er lavet med det. `grain/src/films.json` er regnet ud fra dets korndata, og kornets form i `grain/src/film.rs` følger dets model | MIT (`LICENSE-SPECTRAL-FILM-LUT`) |
| Filmdata fra [Fotufilm](https://fotufilm.com) ([kilde](https://github.com/DhaliwalX/fotufilm-engine)), copyright 2026 MUAStudio Inc. | 19 film i `web/library/`. Dataene er regnet om til LUT'er og presets. Navnene står i `library/more_films.py`. | [CC BY-SA 4.0](LICENSE-LIBRARY-BY-SA) |
| Filmdata fra [spektrafilm](https://github.com/andreavolpato/spektrafilm) af Andrea Volpato, copyright 2026 | Fuji Velvia 100 i `web/library/`. Dataene er regnet om til LUT og preset. | [CC BY-SA 4.0](LICENSE-SPEKTRAFILM.txt) |
| Filmdata fra [Negs](https://github.com/noahhaasis/negs) af Noah Haasis, copyright 2026, lavet af producenternes datablade med metode og generiske farvestofkurver fra spektrafilm af Andrea Volpato | 20 film i `web/library/`. Dataene er regnet om til LUT'er og presets. Navnene står i `library/more_films.py`. | [CC BY-SA 4.0](LICENSE-SPEKTRAFILM.txt) |
| Kameraprofiler fra [RawTherapee](https://github.com/RawTherapee/RawTherapee/tree/dev/rtdata/dcpprofiles) | 53 profiler i `web/profiles/` | Kun dem, der selv er mærket "public domain" eller "RawTherapee CC0". Mærket står for hver fil i `web/profiles/index.json`. Lysbord har givet dem en ny grundkurve og nyt profilnavn med `library/soft_curve.py`. |
| Målinger af 34 kameraers farvefølsomhed og af 190 materialer fra [rawtoaces-data](https://github.com/AcademySoftwareFoundation/rawtoaces-data) v1.1.0 og CIE 1931 fra CIE | 38 profiler i `web/profiles/`, mærket "Apache-2.0" i `index.json`. Målingerne er regnet om til DCP-profiler med `library/cameras.py`. | Apache-2.0 (teksten er den samme som i `LICENSE-LIGHTCRAFT-APACHE`) og [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/) |
| Eksempelfotoet, "china.jpg" af [Daniel Büchele](https://www.flickr.com/photos/danielbuechele/6061409035/), hentet fra scikit-learn og gemt som WebP | `web/img/eksempel.webp` | [CC BY 2.0](https://creativecommons.org/licenses/by/2.0/). Fotografen skal nævnes. |
| Farvestatistik: hvor ofte farver optræder i halvdelen af Kodaks testbilleder | `engine/src/photocolors.bin` | Kun optællinger, ingen billeder. Kodak-billederne følger ikke med. |
| Kameramatricer i LightCraft, afledt af [rawtoaces-data](https://github.com/AcademySoftwareFoundation/rawtoaces-data) og CIE 1931 | `web/wasm/` | Apache-2.0 og CC BY 4.0 |
| Rusts standardbibliotek og Rust-biblioteker fra crates.io | `web/wasm/` | MIT, Apache-2.0, BSD, Zlib, Unicode-3.0 m.fl. Alle tekster står i `web/licenser.txt`. |
| Rust-biblioteker til Lysbord Korn, bl.a. [egui](https://github.com/emilk/egui) med dets skrifttyper | Hentes af Cargo, når `grain/` bygges. De ligger ikke i repoet. | MIT, Apache-2.0, BSD, ISC, Zlib, Unicode-3.0 m.fl.; skrifttyperne OFL-1.1 og Ubuntu Font Licence 1.0. Deler du et færdigbygget program, skal deres licenstekster følge med. |

`web/licenser.txt` følger med appen og vises under "Licenser" nederst på siden. Den laves med `python3 tools/licenses.py`, som stopper med en fejl, hvis et bibliotek har en licens uden for listen, eller hvis teksten mangler. Ingen af programdelene er GPL, LGPL, MPL eller andet copyleft. Filmdata under CC BY-SA giver kun de looks, der er lavet af dem, samme licens.

Docker-filen bygger oven på det officielle [Caddy](https://github.com/caddyserver/caddy)-image (Apache-2.0). Det hentes fra Docker Hub og ligger ikke i repoet.

Brugerfladen følger Chromes [Modern Web Guidance](https://developer.chrome.com/docs/modern-web-guidance).
