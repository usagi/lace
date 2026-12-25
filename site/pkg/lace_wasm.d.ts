/* tslint:disable */
/* eslint-disable */

/**
 * Stateful WASM lace studio engine holding registered `.ttf` / `.otf` font buffers in memory.
 */
export class LaceEngine {
    free(): void;
    [Symbol.dispose](): void;
    /**
     * Borrows either `"palette"` (thread colors) or `"border"` (outermost trim layer) from `preset_id`.
     *
     * # Errors
     * Returns a JS error if `doc_json` or `preset_id` is invalid.
     */
    static borrowPresetJson(doc_json: string, preset_id: string, mode: string): string;
    /**
     * Builds a `.unitypackage` (`.tar.gz`) directly in WebAssembly from rasterized RGBA lace pixels.
     *
     * # Errors
     * Returns a JS error if JSON parsing or package generation fails.
     */
    static buildUnityPackage(doc_json: string, opts_json: string, rgba: Uint8Array | number[], width: number, height: number): Uint8Array;
    /**
     * Builds a `VRoid` Studio `.vroidcustomitem` (ZIP + `v1customitem` protobuf + 2048×2048 PNG)
     * directly in WebAssembly from rasterized RGBA lace pixels.
     *
     * # Errors
     * Returns a JS error if JSON parsing or package generation fails.
     */
    static buildVroidCustomItem(doc_json: string, opts_json: string, rgba: Uint8Array | number[], width: number, height: number): Uint8Array;
    /**
     * Builds a ready-to-copy HTML/CSS snippet for Web embedding.
     *
     * # Errors
     * Returns a JS error if `doc_json` or `color_mode` is invalid.
     */
    static buildWebSnippet(doc_json: string, filename: string, color_mode_json: string): string;
    /**
     * Parses an external `.lace.json` file and normalizes any `local:*` IDs (including legacy `local:user-*`)
     * into awaiting slots so pre-loaded `local:user-*` fonts never silently bind without explicit reassignment.
     *
     * # Errors
     * Returns a JS error if `raw_json` is invalid.
     */
    static decodeRecipeJson(raw_json: string): string;
    /**
     * Decodes a `#v=2&r=...` URL fragment into canonical `LaceDocument` JSON.
     *
     * # Errors
     * Returns a JS error if the hash is unsupported or invalid.
     */
    static decodeUrlHash(fragment: string): string;
    /**
     * Serializes `doc_json` into external `.lace.json` with anonymized `local:awaiting-*` slots.
     *
     * # Errors
     * Returns a JS error if `doc_json` is invalid.
     */
    static encodeRecipeJson(doc_json: string): string;
    /**
     * Encodes `doc_json` into a versioned `#v=2&r=...` URL fragment (stripping local font filenames/bytes).
     *
     * # Errors
     * Returns a JS error if encoding fails.
     */
    static encodeUrlHash(doc_json: string): string;
    constructor();
    /**
     * Returns canonical JSON of a built-in preset [`LaceDocument`].
     *
     * # Errors
     * Returns a JS error if `id` is unknown.
     */
    static presetDocJson(id: string): string;
    /**
     * Returns JSON array of built-in preset metadata summaries.
     */
    static presetListJson(): string;
    /**
     * Deterministically randomizes unlocked layers using `seed` while keeping locked layers untouched.
     *
     * # Errors
     * Returns a JS error if `doc_json` cannot be parsed.
     */
    static randomizeDocJson(doc_json: string, seed: number): string;
    /**
     * Registers a bundled SIL OFL `.ttf` or user-dropped local `.ttf` / `.otf` byte buffer.
     *
     * # Errors
     * Returns a JS string error if the font buffer is invalid.
     */
    registerFont(id: string, display_name: string, is_local: boolean, bytes: Uint8Array | number[]): string;
    /**
     * Renders a standalone, self-contained `<svg>` directly from the committed `LaceDocument` model.
     *
     * # Errors
     * Returns a JS error if `doc_json` or `opts_json` is invalid.
     */
    renderExportSvg(doc_json: string, opts_json: string): string;
    /**
     * Renders a miniature actual-shape swatch SVG for a single layer (fast path during live scrub).
     *
     * # Errors
     * Returns a JS error if `layer_json` cannot be parsed.
     */
    renderSingleSwatch(layer_json: string): string;
    /**
     * Renders the interactive stage (`artwork_inner_svg`, `overlay_inner_svg`, `view_box`, `missing_assets`).
     *
     * # Errors
     * Returns a JS error if `doc_json` cannot be parsed.
     */
    renderStageJson(doc_json: string, selected_layer_id: number, show_unit_guide: boolean, ribbon_three_periods: boolean): string;
    /**
     * Renders a map `{ "<layer_id>": "<svg ...>" }` of miniature actual-shape swatches for the layer list.
     *
     * # Errors
     * Returns a JS error if `doc_json` cannot be parsed.
     */
    renderSwatchesJson(doc_json: string): string;
    /**
     * Renders a `preview_size × preview_size` RGBA `N00_Body_Skin` UV placement preview and coordinate summary in Rust.
     *
     * # Errors
     * Returns a JS error if JSON parsing or preview compositing fails.
     */
    static renderVroidUvPreview(opts_json: string, src_rgba: Uint8Array | number[], src_w: number, src_h: number, preview_size: number): VroidUvPreview;
    /**
     * Resolves daily theme appearance via `lace-core` + `unuit::theme::Surface`.
     *
     * # Errors
     * Returns a JS error if JSON serialization fails.
     */
    static resolveAppearanceJson(stored_pref?: string | null, os_scheme?: string | null, previous_daily?: string | null): string;
    /**
     * Validates and normalizes an external SVG `<path d="...">` string without allowing DOM injection.
     *
     * # Errors
     * Returns a readable validation error if the SVG path syntax is invalid.
     */
    static validateCustomPath(raw: string): string;
}

/**
 * Pure-safe-Rust `wgpu 31` + WGSL WebGPU 3D try-on preview binding (no WebGL fallback).
 */
export class LacePreview3d {
    private constructor();
    free(): void;
    [Symbol.dispose](): void;
    /**
     * Initializes WebGPU directly on an HTML `<canvas>` element.
     *
     * # Errors
     * Returns a JS error if WebGPU is unavailable or adapter creation fails.
     */
    static create(canvas: HTMLCanvasElement): Promise<LacePreview3d>;
    dragBy(dx: number, dy: number): void;
    /**
     * Returns the first device-lost or uncaptured WebGPU error message, if any.
     */
    faultMessage(): string | undefined;
    panBy(dx: number, dy: number): void;
    /**
     * Renders a single WebGPU frame.
     *
     * # Errors
     * Returns a JS error if surface rendering fails.
     */
    render(): void;
    resetPan(): void;
    resetView(): void;
    resize(width: number, height: number): void;
    setBackingHex(hex: string): void;
    setLightDeg(deg: number): void;
    setMannequinOpacity(opacity: number): void;
    setMannequinTone(tone: string): void;
    setShape(shape: string): void;
    /**
     * Uploads RGBA lace pixels and generates real 2D-EDT relief normal maps inside Rust/WASM.
     *
     * # Errors
     * Returns a JS error if pixel buffer dimensions mismatch.
     */
    updateTexture(rgba: Uint8Array | number[], width: number, height: number, wrap_u_repeat: boolean, normal_strength: number): void;
    zoomBy(delta_y: number): void;
    zoomScale(factor: number): void;
}

/**
 * Output of Rust-rendered `VRoid` Studio UV placement preview.
 */
export class VroidUvPreview {
    private constructor();
    free(): void;
    [Symbol.dispose](): void;
    readonly rgba: Uint8Array;
    readonly summary: string;
}

export type InitInput = RequestInfo | URL | Response | BufferSource | WebAssembly.Module;

export interface InitOutput {
    readonly memory: WebAssembly.Memory;
    readonly __wbg_laceengine_free: (a: number, b: number) => void;
    readonly __wbg_lacepreview3d_free: (a: number, b: number) => void;
    readonly __wbg_vroiduvpreview_free: (a: number, b: number) => void;
    readonly laceengine_borrowPresetJson: (a: number, b: number, c: number, d: number, e: number, f: number) => [number, number, number, number];
    readonly laceengine_buildUnityPackage: (a: number, b: number, c: number, d: number, e: number, f: number, g: number, h: number) => [number, number, number, number];
    readonly laceengine_buildVroidCustomItem: (a: number, b: number, c: number, d: number, e: number, f: number, g: number, h: number) => [number, number, number, number];
    readonly laceengine_buildWebSnippet: (a: number, b: number, c: number, d: number, e: number, f: number) => [number, number, number, number];
    readonly laceengine_decodeRecipeJson: (a: number, b: number) => [number, number, number, number];
    readonly laceengine_decodeUrlHash: (a: number, b: number) => [number, number, number, number];
    readonly laceengine_encodeRecipeJson: (a: number, b: number) => [number, number, number, number];
    readonly laceengine_encodeUrlHash: (a: number, b: number) => [number, number, number, number];
    readonly laceengine_new: () => number;
    readonly laceengine_presetDocJson: (a: number, b: number) => [number, number, number, number];
    readonly laceengine_presetListJson: () => [number, number];
    readonly laceengine_randomizeDocJson: (a: number, b: number, c: number) => [number, number, number, number];
    readonly laceengine_registerFont: (a: number, b: number, c: number, d: number, e: number, f: number, g: number, h: number) => [number, number, number, number];
    readonly laceengine_renderExportSvg: (a: number, b: number, c: number, d: number, e: number) => [number, number, number, number];
    readonly laceengine_renderSingleSwatch: (a: number, b: number, c: number) => [number, number, number, number];
    readonly laceengine_renderStageJson: (a: number, b: number, c: number, d: number, e: number, f: number) => [number, number, number, number];
    readonly laceengine_renderSwatchesJson: (a: number, b: number, c: number) => [number, number, number, number];
    readonly laceengine_renderVroidUvPreview: (a: number, b: number, c: number, d: number, e: number, f: number, g: number) => [number, number, number];
    readonly laceengine_resolveAppearanceJson: (a: number, b: number, c: number, d: number, e: number, f: number) => [number, number, number, number];
    readonly laceengine_validateCustomPath: (a: number, b: number) => [number, number, number, number];
    readonly lacepreview3d_create: (a: any) => any;
    readonly lacepreview3d_dragBy: (a: number, b: number, c: number) => void;
    readonly lacepreview3d_faultMessage: (a: number) => [number, number];
    readonly lacepreview3d_panBy: (a: number, b: number, c: number) => void;
    readonly lacepreview3d_render: (a: number) => [number, number];
    readonly lacepreview3d_resetPan: (a: number) => void;
    readonly lacepreview3d_resetView: (a: number) => void;
    readonly lacepreview3d_resize: (a: number, b: number, c: number) => void;
    readonly lacepreview3d_setBackingHex: (a: number, b: number, c: number) => void;
    readonly lacepreview3d_setLightDeg: (a: number, b: number) => void;
    readonly lacepreview3d_setMannequinOpacity: (a: number, b: number) => void;
    readonly lacepreview3d_setMannequinTone: (a: number, b: number, c: number) => void;
    readonly lacepreview3d_setShape: (a: number, b: number, c: number) => void;
    readonly lacepreview3d_updateTexture: (a: number, b: number, c: number, d: number, e: number, f: number, g: number) => [number, number];
    readonly lacepreview3d_zoomBy: (a: number, b: number) => void;
    readonly lacepreview3d_zoomScale: (a: number, b: number) => void;
    readonly vroiduvpreview_rgba: (a: number) => [number, number];
    readonly vroiduvpreview_summary: (a: number) => [number, number];
    readonly wasm_bindgen_2adc78852254b23e___convert__closures_____invoke___js_sys_5426095c616394d1___Function_fn_wasm_bindgen_2adc78852254b23e___JsValue_____wasm_bindgen_2adc78852254b23e___sys__Undefined___js_sys_5426095c616394d1___Function_fn_wasm_bindgen_2adc78852254b23e___JsValue_____wasm_bindgen_2adc78852254b23e___sys__Undefined_______true_: (a: number, b: number, c: any, d: any) => void;
    readonly wasm_bindgen_2adc78852254b23e___convert__closures_____invoke___wasm_bindgen_2adc78852254b23e___JsValue__core_6a51abefd5362b2___result__Result_____wasm_bindgen_2adc78852254b23e___JsError___true_: (a: number, b: number, c: any) => [number, number];
    readonly wasm_bindgen_2adc78852254b23e___convert__closures_____invoke___wasm_bindgen_2adc78852254b23e___sys__JsNullable_wgpu_aadbac15ade141a6___backend__webgpu__webgpu_sys__gen_GpuError__GpuError___core_6a51abefd5362b2___result__Result_____wasm_bindgen_2adc78852254b23e___JsError___true_: (a: number, b: number, c: any) => [number, number];
    readonly wasm_bindgen_2adc78852254b23e___convert__closures_____invoke___wasm_bindgen_2adc78852254b23e___sys__JsNullable_wgpu_aadbac15ade141a6___backend__webgpu__webgpu_sys__gen_GpuError__GpuError___core_6a51abefd5362b2___result__Result_____wasm_bindgen_2adc78852254b23e___JsError___true__44: (a: number, b: number, c: any) => [number, number];
    readonly wasm_bindgen_2adc78852254b23e___convert__closures_____invoke___wgpu_aadbac15ade141a6___backend__webgpu__webgpu_sys__gen_GpuDevice__GpuDevice__core_6a51abefd5362b2___result__Result_____wasm_bindgen_2adc78852254b23e___JsError___true_: (a: number, b: number, c: any) => [number, number];
    readonly wasm_bindgen_2adc78852254b23e___convert__closures_____invoke___wgpu_aadbac15ade141a6___backend__webgpu__webgpu_sys__gen_GpuDeviceLostInfo__GpuDeviceLostInfo______true_: (a: number, b: number, c: any) => void;
    readonly wasm_bindgen_2adc78852254b23e___convert__closures_____invoke___wgpu_aadbac15ade141a6___backend__webgpu__webgpu_sys__gen_GpuDeviceLostInfo__GpuDeviceLostInfo______true__42: (a: number, b: number, c: any) => void;
    readonly __wbindgen_malloc: (a: number, b: number) => number;
    readonly __wbindgen_realloc: (a: number, b: number, c: number, d: number) => number;
    readonly __wbindgen_free: (a: number, b: number, c: number) => void;
    readonly __wbindgen_exn_store: (a: number) => void;
    readonly __externref_table_alloc: () => number;
    readonly __wbindgen_externrefs: WebAssembly.Table;
    readonly __wbindgen_destroy_closure: (a: number, b: number) => void;
    readonly __externref_table_dealloc: (a: number) => void;
    readonly __wbindgen_start: () => void;
}

export type SyncInitInput = BufferSource | WebAssembly.Module;

/**
 * Instantiates the given `module`, which can either be bytes or
 * a precompiled `WebAssembly.Module`.
 *
 * @param {{ module: SyncInitInput }} module - Passing `SyncInitInput` directly is deprecated.
 *
 * @returns {InitOutput}
 */
export function initSync(module: { module: SyncInitInput } | SyncInitInput): InitOutput;

/**
 * If `module_or_path` is {RequestInfo} or {URL}, makes a request and
 * for everything else, calls `WebAssembly.instantiate` directly.
 *
 * @param {{ module_or_path: InitInput | Promise<InitInput> }} module_or_path - Passing `InitInput` directly is deprecated.
 *
 * @returns {Promise<InitOutput>}
 */
export default function __wbg_init (module_or_path?: { module_or_path: InitInput | Promise<InitInput> } | InitInput | Promise<InitInput>): Promise<InitOutput>;
