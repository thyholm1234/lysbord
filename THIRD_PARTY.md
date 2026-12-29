# Dele fra andre

| Hvad | Hvor | Licens |
|---|---|---|
| [LightCraft](https://github.com/storytold/lightcraft) v0.24.0 og [craft-libs](https://github.com/storytold/craft-libs) | `web/wasm/`, brugt af `engine/` og `camera/` | MIT eller Apache-2.0 (`LICENSE-LIGHTCRAFT-*`) |
| [Spectral Film LUT](https://github.com/JanLohse/spectral_film_lut) 0.20.1 af Jan Lohse | `web/library/luts/` er lavet med det | MIT (`LICENSE-SPECTRAL-FILM-LUT`) |
| Kameraprofiler fra [RawTherapee](https://github.com/RawTherapee/RawTherapee/tree/dev/rtdata/dcpprofiles) | `web/profiles/*.dcp` | Kun dem, der selv er mærket "public domain" eller "RawTherapee CC0". Mærket står for hver fil i `web/profiles/index.json`. |
| Fyrtårnet, billede 21 i Kodaks testbilleder (Kodak Lossless True Color Image Suite) | `web/img/fyr.webp` | Udgivet af Eastman Kodak til fri brug |
| Farvestatistik fra halvdelen af de samme testbilleder | `engine/src/photocolors.bin` | Som ovenfor |

WebAssembly-filerne indeholder desuden de Rust-biblioteker, LightCraft bruger. Se dem med `cargo tree` i `engine/` og `camera/`.

Brugerfladen følger Chromes [Modern Web Guidance](https://developer.chrome.com/docs/modern-web-guidance).
