# U.N. Lace Design Studio — User Manual

[日本語マニュアル](manual.ja.md) · [Open Web App](https://usagi.github.io/lace/) · [README](../README.md)

---

## Get Started in 3 Steps

1. **Design your lace in 2D** — Choose a topology (**Doily**, **Ribbon**, or **Frame**) and preset, then tune the 4 motif engines (Typography outlines, Tatting & Bobbin, Guilloché, and Rabbit/Botanical emblems). Pin (`📌`) favorite layers before using **Re-roll** or **Borrow**.
2. **Inspect in 3D Try-On** — Switch to **3D Try-On** at the bottom of the stage. It automatically picks a fitting mesh (`Flat Cloth` for Doily/Frame, `Cylinder` for seamless Ribbon) in WebGPU with adjustable **Form** opacity (`0%–100%`), tone (**Torso** / **Skin**), and **Light Angle** (`°`).
3. **Export for Web, Print & 3D Avatars** — Open **Export & Share** to save pure-outline **SVG**, **PNG / WebP**, **VRoid Studio `.vroidcustomitem`**, **Unity / VRChat `.unitypackage`**, print patterns, or shareable recipe URLs (package builds run off-thread in a Web Worker).

---

## Interface Overview

| 3D Try-On (Cylinder · Torso 55%) | 3D Try-On (Frill Hem · Lining 75%) |
|---|---|
| ![Ribbon cylinder on translucent torso form](images/en-01-3d-cylinder-torso.webp) | ![Pleated frill hem with inner skirt lining](images/en-02-3d-frill.webp) |
| **VRoid Studio UV Composite Preview** | **3D Try-On (Doily · Flat Cloth 55%)** |
| ![VRoid N00_Body_Skin UV composite preview](images/en-03-vroid-uv.webp) | ![White doily on matte dark cloth backing](images/en-04-doily-plane.webp) |

---

## FAQ

### Q1. Why is 3D Try-On unavailable? Is WebGPU required?
**Yes — 3D Try-On is WebGPU-only** (no WebGL fallback). Use a WebGPU-enabled browser such as Chrome or Edge. On browsers without WebGPU, a clear notice appears in the 3D viewport while **2D design and every export format (SVG, PNG/WebP, `.vroidcustomitem`, `.unitypackage`) remain fully usable.** If a GPU device is lost, click **Retry WebGPU** to reinitialize.

### Q2. How do I import lace into VRoid Studio?
Under **Export & Share → VRoid Studio Item (`.vroidcustomitem`)**, pick a garment slot (`Socks` including `socks-knee`, `InnerTop`, or `InnerBottom`), dial in band thickness and horizontal/vertical offsets with the live `N00_Body_Skin` 2048×2048 UV composite preview, and download. Verified on VRoid Studio 2.18.0 (`N00` base) via **Import custom item**.

### Q3. How do Unity / VRChat exports and licensing work?
`.unitypackage` exports default to Unity's Built-in Standard shader (preventing pink materials) with `_MainTex`, `_BumpMap`, `_AlphaMask`, and `mipMapsPreserveCoverage: 1` pre-assigned — switch to lilToon or URP/Lit in Unity whenever needed. The studio is MIT-licensed, and textures generated from built-in motifs and bundled SIL OFL 1.1 fonts may be used and distributed freely in avatars (including commercially). Local `.ttf` / `.otf` fonts never leave your browser.

---

<details>
<summary>3D Try-On Camera Controls & Form Behavior (USAGI.NETWORK Convention)</summary>

| Input | Action |
|---|---|
| **Left-drag / Right-drag** | Orbit rotation (`0.009 rad/px`, pitch `±1.4 rad`) |
| **Mouse wheel** | Exponential zoom (up = closer, down = farther; does not scroll the page) |
| **Middle-drag / `Shift` + Left-drag** | Screen-space pan |
| **2-finger touch** | Pinch zoom & pan |
| **Double-click / Reset View** | Return to shape hero camera + `42°` light angle |
| **Middle double-click** | Reset pan only |

- **Form opacity `0%`**: Lace floats alone with no mannequin pass.
- **Form opacity `1%–99%` (default `55%`)**: Draws opaque lace core → translucent form → translucent lace fringe so front lace stays crisp while rear lace attenuates naturally.
- **Form opacity `100%`**: Draws the solid form first with depth write enabled, fully occluding the rear lace.

</details>

<details>
<summary>Export Formats & Technical Notes</summary>

| Format | Contents / Purpose |
|---|---|
| **SVG (`.svg`)** | Pure 2D Bézier `<path>` outlines with zero `<text>` dependency; fixed color, `currentColor`, or CSS `mask-image` silhouette |
| **PNG / WebP** | Full RGBA, white-thread RGB (`#FFF`) + coverage α (anti-halo for shader tinting), or opaque grayscale cutout mask |
| **VRoid Studio (`.vroidcustomitem`)** | N00 2048×2048 transparent overlay PNG + `v1customitem` protobuf + 256×256 thumbnail (Web Worker) |
| **Unity / VRChat (`.unitypackage`)** | Albedo, rounded-thread Height, seamless Tangent Normal map, Standard `.mat`, content-hashed GUID isolation (Web Worker) |
| **Print / Share URL / Recipe JSON** | Pure black-on-white `@media print` sheet, serverless `#v=2&r=...` URL fragment, `.lace.json` recipe file |

</details>

<details>
<summary>Licenses, Bundled Fonts & Third-Party Notices</summary>

- **Application Code & Built-in Generators**: [MIT License](../LICENSE) — Copyright (c) 2014–2026 [USAGI.NETWORK](https://usagi.network/) / Usagi Ito
- **Bundled Unmodified Fonts (SIL OFL 1.1)**: *Elsie Swash Caps*, *Parisienne*, *Cinzel Decorative*
- **Full Third-Party Notices**: [`site/THIRD_PARTY_NOTICES.txt`](../site/THIRD_PARTY_NOTICES.txt) and `licenses.html` on the live site
- **Local User Fonts**: Parsed solely in browser memory; never uploaded or embedded in shared URLs / `.lace.json` files.

</details>
