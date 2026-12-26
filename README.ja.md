# U.N. Lace Design Studio (`usagi/lace` 2.2.1)

[English README (README.md)](./README.md)

**U.N. Lace Design Studio** は、サーバー不要・純粋 Safe Rust + WebAssembly で動作する 2D ベジェ曲線ジェネラティブ・レースデザイン工房です。

2014年に公開された文字ベースの SVG レース生成ツール `lace.js` を `2.0` で全面刷新し、フォントグリフ輪郭（`ttf-parser`）・タティング＆ボビン手芸技法・ギョーシェ数学曲線・兎紋／草花モチーフをすべて **フォント非依存の純粋な `<path>` ベジェ輪郭** として合成し、**円（Doily）・帯（Ribbon）・枠（Frame）** の3位相へ自在に展開できるようになりました。さらに `2.1.0` では、ブラウザー内完結の **`.unitypackage` / `.vroidcustomitem` 直接書き出し**、`unuit 2.0.0` テーマトークン、`unpm-build 2.0.0` リリースゲートを追加しています。

- **Web スタジオ (GitHub Pages)**: <https://usagi.github.io/lace/>
- **取扱説明書**: [日本語取扱説明書 (docs/manual.ja.md)](./docs/manual.ja.md) ｜ [English Manual (docs/manual.en.md)](./docs/manual.en.md)
- **公式サイト**: [USAGI.NETWORK](https://usagi.network/)

<p align="center">
  <img src="./docs/images/showcase-doily.svg" alt="王宮スワッシュの白糸ドイリー" width="31%">
  <img src="./docs/images/showcase-ribbon.svg" alt="月相と立ち耳兎の袖口リボン" width="36%">
  <img src="./docs/images/showcase-frame.svg" alt="アカンサス唐草の装丁フレーム" width="28%">
</p>

## 画面プレビュー（2D 設計 → WebGPU 3D 試着 → VRoid / Unity）

| 3D 試着（円筒・トルソー 55%） | 3D 試着（素肌マネキン 100%） |
|---|---|
| ![リボン円筒と半透明トルソーマネキン](./docs/images/ja-01-3d-cylinder-torso.webp) | ![リボン円筒と不透明素肌マネキン](./docs/images/ja-02-3d-skin.webp) |
| **3D 試着（フリル裾・裏地 75%）** | **VRoid Studio UV 合成ライブプレビュー** |
| ![フリル裾とアンダースカート裏地](./docs/images/ja-03-3d-frill.webp) | ![VRoid N00_Body_Skin UV合成ライブプレビュー](./docs/images/ja-04-vroid-uv.webp) |

## 主な特徴

- **純粋 2D ベジェ `<path>` 出力（閲覧環境のフォント依存ゼロ）**:
  - 無改変同梱の **SIL Open Font License 1.1** 書体3種（*Elsie Swash Caps* / *Parisienne* / *Cinzel Decorative*）に加え、手元の `.ttf` / `.otf` フォントをブラウザー内だけでローカル解析してベジェ曲線へ変換。
  - Inkscape / Illustrator / Web CSS / KiCad シルク印刷 / OpenSCAD `import("lace.svg")` / レーザー加工にそのまま持ち込めます。
- **4種のモチーフ生成器 ＋ 安全な持込 `<path d>`**:
  1. **文字・記号輪郭 (Typography)**: 文字やモノグラムを `fill-rule="evenodd"` で透かし穴を保ったままレース化。
  2. **タティング＆ボビン (Tatting & Bobbin)**: 外周ピコット付きリング、連続スカラップ・チェイン弧、チュール網目（`réseau`）、アイレット小花刺繍。
  3. **ギョーシェ＆バラ曲線 (Guilloché & Rose)**: 滑らかな3次ベジェスプラインによるバラ曲線・ハイポトロコイド・編み紐ブレイド。
  4. **兎紋・月相・草花モチーフ (Emblem)**: 5種の兎紋（立ち耳・垂れ耳・丸耳・跳び兎・後ろ姿と丸尾）や月相・アカンサス唐草・百合花弁・椿ロゼットを収録。主副の交互配置や **「配置だけ対称・裏返し防止（文字・兎紋の向き保持）」** に対応。
- **同じ一針を「円・帯・枠」の3位相へ即座に展開**:
  - **円 (Doily)**: 回転配置・鏡映折り返し（万華鏡ミラー）の同心円マルチレイヤー。
  - **帯 (Ribbon)**: 隣周期 `[-P, 0, +P]` を境界ラップして継ぎ目ゼロを保証する **「完全1周期シームレス」**（3周期連結プレビュー付き）と、随筆の章区切りにそのまま使える **「両端飾り付き区切り線」**。5種の並び方パターンに対応。
  - **枠 (Frame)**: 四隅固定メダリオン＋辺の整数反復による装丁・カード・16:9 配信枠。
- **工房の使い心地と実戦的な書き出し**:
  - **「アプリ外観」「見本の下地（表示専用）」「書き出し背景（既定：透過）」の3分離設計** により、見比べ用の下地色が誤って出力画像に混入する事故を防止。
  - **層のピン固定（`📌`）＆作例の部分借用**: 気に入った外縁や層を固定したまま他の層だけ振り直したり、別作例から「糸色だけ」「外縁層だけ」を借用可能。
  - **Web・3D衣装テクスチャー出力**: 固定色 SVG / インライン `currentColor` SVG / CSS `mask-image` シルエット（HTML/CSS 利用コードコピー付き）、および `PNG` / `WebP` のカラー RGBA・**白糸固定 RGB(`#FFF`)＋被覆率 α**（透過縁の色にじみ防止・シェーダー染色用）・白黒不透明マスク出力。
  - **`.unitypackage` 直接書き出し（Unity / VRChat）**: 純粋 Safe Rust で `.tar.gz` を生成し、Albedo RGBA・丸みのある糸の Height マップ・シームレス対応 Tangent-space Normal マップ・`mipMapsPreserveCoverage: 1`・作品内容ハッシュ付き GUID／フォルダ分離・Built-in Standard シェーダー `.mat` プリセット（Built-in RP / VRChat 向け。必要に応じて Unity 側で lilToon / URP/Lit へ切替）を同梱。
  - **`.vroidcustomitem` 直接書き出し（VRoid Studio）**: 純粋 Safe Rust の protobuf + ZIP 生成器により、ライブ 2048×2048 UV 合成プレビュー・帯の太さ／左右／上下オフセット調整に対応した検証済み `Socks`（`socks-knee` 追加）・`InnerTop`・`InnerBottom` プリセットと 256×256 サムネイルをパッケージング（VRoid Studio 2.18.0 で実機インポート確認済み）。
  - **WebGPU 3D 試着（Rust `wgpu 31` + WGSL）・軽量マネキン & Worker 書き出し**: 将来のネイティブデスクトップ版と共有できる純 Safe Rust 3D プレビュー（`crates/lace-preview3d`、**WebGPU 専用・WebGL フォールバックなし**。2D 設計・全書き出しは全環境で利用可）。2 パス透過描画、1024×1024 2D-EDT 立体法線マップ、スタジオ刺繍照明、**USAGI.NETWORK 共通 3D 操作**（ホイール拡縮・ドラッグ回転・中ドラッグ移動・ピンチ・ダブルクリックリセット）、光源角度 `°` 表示、検証スコープ＆`device.lost` 再接続、外部アセットゼロの **軽量プロシージャル・マネキン**（`+5.1 KiB` WASM、不透明度 `0%〜100%`、トルソー／素肌2色）を搭載。Rust 描画 VRoid UV プレビュー、`site/js/` ES Modules 分割、単層スクラブ更新、出力設定永続化、Web Worker 非同期書き出しにも対応。
  - **テーマ基盤とリリースゲート**: `unuit 2.0.0` のデザイントークン（`site/unuit-theme.css`）および `unpm-build 2.0.0` による通知同期・脆弱性監査ゲート（`lace-cli gate --check` / `next-version`）を採用。
  - **型紙印刷 (`@media print`)**: `Ctrl+P` や印刷ボタンで純白紙・純黒インクの1枚型紙として出力。

## ビルドと検証

Rust `1.100.1` 以降（`edition = "2024"`, `#![forbid(unsafe_code)]`）および [`wasm-pack`](https://rustwasm.github.io/wasm-pack/) を使用します。

```sh
cargo fmt --all -- --check
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings

wasm-pack build crates/lace-wasm --target web --release --out-dir ../../site/pkg
cargo run -p lace-cli -- showcase
cargo run -p lace-cli -- verify
cargo run -p lace-cli -- gate --check

python -m http.server 8790 --bind 127.0.0.1 --directory site
```

## ライセンス・謝辞

- **アプリ本体・内蔵ジェネレーター**: [MIT License](./LICENSE) — Copyright (c) 2014–2026 [USAGI.NETWORK](https://usagi.network/) / Usagi Ito.
- **同梱フォント (`site/fonts/`)**: **SIL Open Font License, Version 1.1** のもと無改変で収録しています（全文および WASM ランタイム依存通知は [`site/THIRD_PARTY_NOTICES.txt`](./site/THIRD_PARTY_NOTICES.txt) および `site/licenses.html` を参照）。
- **原点**: 2014年公開の `lace.js`（Wonder Rabbit Project）を発展させたものです。
