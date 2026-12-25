# U.N. Lace Design Studio (`usagi/lace` 2.2.0)

[日本語版 README (README.ja.md)](./README.ja.md)

**U.N. Lace Design Studio** is a zero-server, pure-safe-Rust + WebAssembly 2D Bézier generative lace design atelier for the web, print, CAD/CAM, and 3D avatar costume textures.

Originally created in 2014 as `lace.js` (a character-based HTML5/SVG lace generator), version `2.0` rebuilt it into a multi-layer vector geometry studio that converts font glyphs (`ttf-parser`), tatting & bobbin needlework, mathematical guilloché curves, and rabbit/botanical emblems into **100% font-independent `<path>` Bézier outlines** across **Doily**, **Seamless Ribbon**, and **Frame** topologies. Version `2.1.0` adds direct client-side **`.unitypackage`** and **`.vroidcustomitem`** exports, `unuit 2.0.0` theme tokens, and the `unpm-build 2.0.0` release gate.

- **Live Studio**: <https://usagi.github.io/lace/>
- **User Manual**: [English Manual (docs/manual.en.md)](./docs/manual.en.md) · [日本語取扱説明書 (docs/manual.ja.md)](./docs/manual.ja.md)
- **Website**: [USAGI.NETWORK](https://usagi.network/)

<p align="center">
  <img src="./docs/images/showcase-doily.svg" alt="Royal Swash White Doily" width="31%">
  <img src="./docs/images/showcase-ribbon.svg" alt="Rabbit & Moon Cuff Seamless Ribbon" width="36%">
  <img src="./docs/images/showcase-frame.svg" alt="Acanthus Bookplate Frame" width="28%">
</p>

## Studio Preview (2D Design → WebGPU 3D Try-On → VRoid / Unity)

| 3D Try-On (Cylinder · Torso Form 55%) | 3D Try-On (Frill Hem · Inner Lining 75%) |
|---|---|
| ![Ribbon cylinder on translucent torso form](./docs/images/en-01-3d-cylinder-torso.webp) | ![Pleated frill hem with inner skirt lining](./docs/images/en-02-3d-frill.webp) |
| **VRoid Studio UV Composite Preview** | **3D Try-On (Doily · Flat Cloth 55%)** |
| ![VRoid N00_Body_Skin UV composite preview](./docs/images/en-03-vroid-uv.webp) | ![White doily on matte dark cloth backing](./docs/images/en-04-doily-plane.webp) |

## Highlights

- **Pure 2D Bézier `<path>` Geometry (Zero `<text>` Dependency)**:
  - Outlines glyphs from 3 bundled unmodified **SIL Open Font License 1.1** typefaces (*Elsie Swash Caps*, *Parisienne*, *Cinzel Decorative*) or any local `.ttf` / `.otf` file dropped into the browser (processed 100% locally on-device).
  - Imports cleanly into Inkscape, Illustrator, Web `mask-image`, KiCad silkscreen, OpenSCAD `import("lace.svg")`, and laser cutters.
- **4 Motif Engines + Safe Custom `<path d>`**:
  1. **Typography Lace**: Outlined single characters or monogram clusters (`fill-rule="evenodd"` preserving inner loops).
  2. **Tatting & Bobbin Craft**: Double-stitch tatting rings with picot pearls, continuous scalloped arches, Point d'Esprit tulle netting (`réseau`), and Broderie Anglaise eyelet blossoms.
  3. **Guilloché & Rose Filigree**: Smooth $C^1$ cubic-spline Rhodonea roses, hypotrochoid spirographs, and harmonic wave braids.
  4. **Emblems & Rabbit Crests**: 5 rabbit silhouettes (*upright*, *lop*, *round*, *leaping*, *rear cotton-tail*) + moon phases, acanthus scrolls, fleur petals, and camellia rosettes — with optional alternating pairs and **chirality preservation** so asymmetric rabbits and letters never mirror backwards.
- **Deploy One Design Across 3 Topologies**:
  - **Doily / Mandala**: Concentric circular rings with optional kaleidoscope mirror symmetry.
  - **Ribbon / Frieze**: True **1-Period Seamless Tile** (wrapping `[-P, 0, +P]` neighbor geometry across boundaries for zero-seam `repeat-x` & 3D UV strips, plus live 3-period tiling verification) and **Capped Section Divider**, with 5 repeating rhythm patterns.
  - **Frame**: Fixed 4-corner medallions + integer-repeated straight borders with inner content margin guides (`4:3`, `16:9`, `1:1`, `1:1.414` bookplate).
- **Atelier UX & Production Exports**:
  - Strict separation between **App Appearance** (`System` / `Nocturne` / `Porcelain` / `Amethyst`), **Preview Backing** (*Navy*, *Ecru*, *Obsidian*, *White*, *Plum*, *Transparency Checker*), and **Export Background** (transparent by default).
  - **Layer Pinning (`📌`) & Partial Preset Borrowing**: Lock favorite layers while re-rolling or borrowing thread palettes / outer borders from presets.
  - **Web & 3D Texture Channels**: Fixed-color SVG, `currentColor` inline SVG, CSS `mask-image` silhouette (+ copyable HTML/CSS snippets), and `PNG` / `WebP` in full RGBA, white-thread alpha (`#FFFFFF` RGB + coverage $\alpha$ to prevent dark-fringe bleeding), or opaque grayscale cutout masks.
  - **Direct `.unitypackage` Export (Unity / VRChat)**: Pure-Rust `.tar.gz` bundle containing Albedo RGBA, rounded-thread Height map, seamless-aware Tangent-space Normal map, `mipMapsPreserveCoverage: 1`, content-hashed GUID/folder isolation, and Built-in Standard shader `.mat` presets (Built-in RP / VRChat; switch to lilToon or URP/Lit in Unity as needed).
  - **Direct `.vroidcustomitem` Export (VRoid Studio)**: Pure-Rust protobuf + ZIP generator with live 2048×2048 UV placement preview, band thickness scaling, horizontal/vertical offsets, verified `Socks` (incl. `socks-knee`), `InnerTop`, and `InnerBottom` presets, and a 256×256 thumbnail (verified on VRoid Studio 2.18.0).
  - **WebGPU 3D Try-On (`wgpu 31` + WGSL), Procedural Mannequin & Worker Export**: Pure-safe-Rust 3D preview (`crates/lace-preview3d`, shared with future native desktop; **WebGPU-only — no WebGL fallback**, while 2D design & all exports work everywhere). Features two-pass lace rendering, 1024×1024 `lace-core` 2D-EDT relief normal maps, studio embroidery shading, **USAGI.NETWORK 3D camera controls** (wheel zoom, orbit drag, middle-drag pan, pinch, double-click reset), `°` light-angle readout, validation scope + `device.lost` recovery, and a lightweight **procedural mannequin** (`+5.1 KiB` WASM, `0%–100%` opacity, Torso / Skin tones: tapered limb, underskirt lining, flat cloth backing). Includes Rust-rendered VRoid UV preview, modular ES UI (`site/js/`), single-layer scrub swatches, persisted export settings, and background Web Worker package generation.
  - **Design Tokens & Release Gate**: UI appearance tokens generated from `unuit 2.0.0` (`site/unuit-theme.css`) and supply-chain/notice gating powered by `unpm-build 2.0.0` (`lace-cli gate --check` / `next-version`).
  - **Pattern Print (`@media print`)**: Crisp pure-white paper + solid black ink 1-page pattern sheet.

## Workspace Layout & Local Development

Requires Rust `1.100.1+` (`edition = "2024"`, `#![forbid(unsafe_code)]`) and [`wasm-pack`](https://rustwasm.github.io/wasm-pack/).

```sh
# Format, test, and run pedantic Clippy
cargo fmt --all -- --check
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings

# Build the WebAssembly module into site/pkg
wasm-pack build crates/lace-wasm --target web --release --out-dir ../../site/pkg

# Regenerate showcase SVGs, verify notices/links, and run the release gate
cargo run -p lace-cli -- showcase
cargo run -p lace-cli -- verify
cargo run -p lace-cli -- gate --check

# Serve locally
python -m http.server 8790 --bind 127.0.0.1 --directory site
```

## License & Credits

- **Source Code & Built-in Generators**: [MIT License](./LICENSE) — Copyright (c) 2014–2026 [USAGI.NETWORK](https://usagi.network/) / Usagi Ito.
- **Bundled Unmodified Fonts (`site/fonts/`)**: Distributed under the **SIL Open Font License, Version 1.1** (*Elsie Swash Caps* by Alejandro Inler, *Parisienne* by Brian J. Bonislawsky / Astigmatic, *Cinzel Decorative* by Natanael Gama). Full notices are available in [`site/THIRD_PARTY_NOTICES.txt`](./site/THIRD_PARTY_NOTICES.txt) and `site/licenses.html`.
- **2014 Origin**: Inspired by calligraphic character-rotation lacework (`lace.js`, Wonder Rabbit Project, 2014).
