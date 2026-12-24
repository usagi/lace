# U.N. Lace Design Studio (`usagi/lace` 2.1.1)

[日本語版 README (README.ja.md)](./README.ja.md)

**U.N. Lace Design Studio** is a zero-server, pure-safe-Rust + WebAssembly 2D Bézier generative lace design atelier for the web, print, CAD/CAM, and 3D avatar costume textures.

Originally created in 2014 as `lace.js` (a character-based HTML5/SVG lace generator), version `2.0` rebuilt it into a multi-layer vector geometry studio that converts font glyphs (`ttf-parser`), tatting & bobbin needlework, mathematical guilloché curves, and rabbit/botanical emblems into **100% font-independent `<path>` Bézier outlines** across **Doily**, **Seamless Ribbon**, and **Frame** topologies. Version `2.1.0` adds direct client-side **`.unitypackage`** and **`.vroidcustomitem`** exports, `unuit 2.0.0` theme tokens, and the `unpm-build 2.0.0` release gate.

- **Live Studio**: <https://usagi.github.io/lace/>
- **Website**: [USAGI.NETWORK](https://usagi.network/)

<p align="center">
  <img src="./docs/images/showcase-doily.svg" alt="Royal Swash White Doily" width="31%">
  <img src="./docs/images/showcase-ribbon.svg" alt="Rabbit & Moon Cuff Seamless Ribbon" width="36%">
  <img src="./docs/images/showcase-frame.svg" alt="Acanthus Bookplate Frame" width="28%">
</p>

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
  - **Direct `.vroidcustomitem` Export (VRoid Studio)**: Pure-Rust protobuf + ZIP generator with 2048×2048 UV compositing for verified `Socks`, `InnerTop`, and `InnerBottom` presets plus a 256×256 thumbnail (verified on VRoid Studio 2.18.0).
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
