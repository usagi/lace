# U.N. Lace Design Studio 取扱説明書

[English Manual](manual.en.md) ｜ [アプリを開く](https://usagi.github.io/lace/) ｜ [README](../README.ja.md)

---

## 3 ステップではじめる

1. **2D でレース柄を組む** — 上部のトポロジー（**円 Doily** / **帯 Ribbon** / **枠 Frame**）と作例を選び、4種の生成器（文字輪郭・タティング・ギョーシェ・兎紋）を調整します。気に入った層は 📌 ピン固定したまま「振直す」「部分借用」が使えます。
2. **3D 試着で立体感と見え方を確認** — ステージ下部の **「3D 試着」** へ切り替えると、トポロジーに応じた最適形状（平布・円筒）で WebGPU 3D プレビューが開きます。マネキン不透明度（`0%〜100%`）・色（トルソー／素肌）・光源角度（`°`）を切り替えて確認できます。
3. **用途に合わせて書き出す** — 右タブの **「保存・出力・共有」** から、**SVG**・**PNG / WebP**・**VRoid Studio `.vroidcustomitem`**・**Unity / VRChat `.unitypackage`**・**型紙印刷**・**共有 URL** を選べます（パッケージ生成は Web Worker で非同期実行）。

---

## 画面の見かた

| 3D 試着（円筒・トルソー 55%） | 3D 試着（素肌マネキン 100%） |
|---|---|
| ![リボン円筒と半透明トルソーマネキン](images/ja-01-3d-cylinder-torso.webp) | ![リボン円筒と不透明素肌マネキン](images/ja-02-3d-skin.webp) |
| **3D 試着（フリル裾・裏地 75%）** | **VRoid Studio UV 合成ライブプレビュー** |
| ![フリル裾とアンダースカート裏地](images/ja-03-3d-frill.webp) | ![VRoid N00_Body_Skin UV合成ライブプレビュー](images/ja-04-vroid-uv.webp) |

---

## よくある質問（FAQ）

### Q1. 3D 試着が表示されない／WebGPU が必須ですか？
**はい、3D 試着は WebGPU 専用です**（WebGL フォールバックなし）。Chrome や Edge などの WebGPU 対応ブラウザーで開いてください。非対応環境では 3D 領域に案内が表示され、**2D 設計および全形式の書き出し（SVG / PNG / WebP / `.vroidcustomitem` / `.unitypackage`）はそのまま利用できます。** GPU コンテキストが失われた場合は **「WebGPU 再接続」** ボタンで再初期化できます。

### Q2. VRoid Studio へ衣装として取り込むには？
右タブ「保存・出力・共有」の **VRoid Studio 衣装アイテム (`.vroidcustomitem`)** で配置部位（`socks-knee` ひざ上帯を含む `Socks` / `InnerTop` / `InnerBottom`）を選び、`N00_Body_Skin` 2048×2048 UV 合成ライブプレビューを見ながら帯の太さ・上下／左右オフセットを調整して保存してください。VRoid Studio 2.18.0（N00 素体）の「カスタムアイテムをインポート」からそのまま重ね着できます。

### Q3. Unity / VRChat での使い方と商用・配布ライセンスは？
`.unitypackage` はピンク化防止のため Built-in Standard シェーダー既定で生成し、`_MainTex` / `_BumpMap` / `_AlphaMask` と `mipMapsPreserveCoverage: 1` を事前割り当てしています（必要に応じて Unity 側で lilToon や URP/Lit へ切替可能）。アプリ本体は MIT ライセンスで、内蔵モチーフおよび同梱 SIL OFL 1.1 書体から生成した衣装テクスチャーは商用を含め自由にアバターへ同梱・配布できます。ローカル読込した `.ttf` / `.otf` フォントはブラウザー外へ送信されません。

---

<details>
<summary>3D 試着のカメラ操作・マネキン仕様（USAGI.NETWORK 共通操作）</summary>

| 操作 | 動作 |
|---|---|
| **左ドラッグ / 右ドラッグ** | オービット回転（`0.009 rad/px`, 仰角 `±1.4 rad`） |
| **マウスホイール** | 指数ズーム（上＝接近 / 下＝後退、ページはスクロールしません） |
| **中ドラッグ / `Shift`＋左ドラッグ** | スクリーン空間パン（水平・垂直移動） |
| **2 本指タッチ** | ピンチズーム＆パン |
| **ダブルクリック / 「視点リセット」** | 形状別の初期ヒーロー画角＋光源角度 `42°` へ復帰 |
| **中ダブルクリック** | パン位置のみリセット |

- **マネキン不透明度 `0%`**: レース単体を浮遊表示します。
- **マネキン不透明度 `1%〜99%`（既定 `55%`）**: レース不透明芯 → 半透明マネキン → レース半透明フリンジの順で描画し、手前レースを保ったまま裏側を自然に減光します。
- **マネキン不透明度 `100%`**: 不透明マネキンを先に深度書込して描画し、裏側のレースを完全に遮蔽します。

</details>

<details>
<summary>書き出し形式と仕様一覧</summary>

| 形式 | 内容・用途 |
|---|---|
| **SVG (`.svg`)** | フォント非依存の純粋 2D ベジェ `<path>`。固定色 / `currentColor` / CSS `mask-image` シルエット対応 |
| **PNG / WebP** | カラー RGBA・白糸固定 RGB(`#FFF`)＋被覆率 α（縁の色にじみ防止）・白黒不透明マスク |
| **VRoid Studio (`.vroidcustomitem`)** | N00 素体 2048×2048 透過重ね着 PNG＋`v1customitem` protobuf＋256×256 サムネイル（Rust/Worker 生成） |
| **Unity / VRChat (`.unitypackage`)** | Albedo・Height・シームレス対応 Tangent Normal マップ・Standard `.mat`・ハッシュ化 GUID 分離（Rust/Worker 生成） |
| **型紙印刷 / 共有 URL / レシピ JSON** | 純白紙・純黒インクの `@media print` 印刷、サーバー送信なしの `#v=2&r=...` URL 共有、`.lace.json` 保存 |

</details>

<details>
<summary>ライセンス・同梱フォント・サードパーティ通知</summary>

- **アプリ本体・内蔵ジェネレーター**: [MIT ライセンス](../LICENSE) — Copyright (c) 2014–2026 [USAGI.NETWORK](https://usagi.network/) / Usagi Ito
- **無改変同梱フォント（SIL Open Font License 1.1）**: *Elsie Swash Caps* / *Parisienne* / *Cinzel Decorative*
- **サードパーティ通知全文**: [`site/THIRD_PARTY_NOTICES.txt`](../site/THIRD_PARTY_NOTICES.txt) および公開アプリの `licenses.html`
- **ローカル読込フォント**: ブラウザー内のみで解析し、URL・`.lace.json`・サーバーへは一切送信しません。

</details>
