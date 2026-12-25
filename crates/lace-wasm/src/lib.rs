//! WebAssembly bindings for **U.N. Lace Design Studio** (`usagi/lace` `2.2.0`).

use std::collections::BTreeMap;

use lace_core::{
	BezierPath, ExportSvgOptions, FontRegistry, LaceDocument, LaceLayer, RibbonMode, SvgColorMode, Topology, UnityMaterialPreset,
	UnityPackageOptions, VroidCustomItemOptions, VroidPlacementPreset, build_unity_package, build_vroid_custom_item, build_web_snippet,
	builtin_preset_summaries, preset_by_id, render_export_svg, render_layer_swatch_svg, render_stage, render_vroid_uv_preview_rgba,
	theme::resolve_daily_appearance,
};
use serde::Deserialize;
use wasm_bindgen::prelude::*;

#[derive(Deserialize)]
struct WasmUnityOptions {
	#[serde(default)]
	slug: Option<String>,
	#[serde(default)]
	material_preset: UnityMaterialPreset,
	#[serde(default = "default_true")]
	include_normal_map: bool,
	#[serde(default = "default_normal_strength")]
	normal_strength: f32,
}

#[derive(Deserialize)]
struct WasmVroidOptions {
	#[serde(default)]
	slug: Option<String>,
	#[serde(default)]
	display_name: Option<String>,
	#[serde(default)]
	placement: VroidPlacementPreset,
	#[serde(default = "default_vroid_repeats")]
	repeat_x: u32,
	#[serde(default)]
	y_offset_px: i32,
	#[serde(default)]
	x_offset_px: i32,
	#[serde(default = "default_band_scale")]
	band_scale: f32,
}

const fn default_true() -> bool {
	true
}

const fn default_normal_strength() -> f32 {
	1.8
}

const fn default_vroid_repeats() -> u32 {
	6
}

const fn default_band_scale() -> f32 {
	1.0
}

/// Output of Rust-rendered `VRoid` Studio UV placement preview.
#[wasm_bindgen]
pub struct VroidUvPreview {
	rgba: Vec<u8>,
	summary: String,
}

#[wasm_bindgen]
impl VroidUvPreview {
	#[wasm_bindgen(getter)]
	#[must_use]
	pub fn rgba(&self) -> Vec<u8> {
		self.rgba.clone()
	}

	#[wasm_bindgen(getter)]
	#[must_use]
	pub fn summary(&self) -> String {
		self.summary.clone()
	}
}

/// Stateful WASM lace studio engine holding registered `.ttf` / `.otf` font buffers in memory.
#[wasm_bindgen]
pub struct LaceEngine {
	fonts: FontRegistry,
}

impl Default for LaceEngine {
	fn default() -> Self {
		Self::new()
	}
}

#[wasm_bindgen]
impl LaceEngine {
	#[wasm_bindgen(constructor)]
	#[must_use]
	pub fn new() -> Self {
		Self {
			fonts: FontRegistry::new(),
		}
	}

	/// Registers a bundled SIL OFL `.ttf` or user-dropped local `.ttf` / `.otf` byte buffer.
	///
	/// # Errors
	/// Returns a JS string error if the font buffer is invalid.
	#[wasm_bindgen(js_name = registerFont)]
	pub fn register_font(&mut self, id: &str, display_name: &str, is_local: bool, bytes: &[u8]) -> Result<String, JsValue> {
		self.fonts
			.register_font(id, display_name, is_local, bytes.to_vec())
			.map_err(|e| JsValue::from_str(&e))
	}

	/// Returns JSON array of built-in preset metadata summaries.
	#[wasm_bindgen(js_name = presetListJson)]
	#[must_use]
	pub fn preset_list_json() -> String {
		serde_json::to_string(&builtin_preset_summaries()).unwrap_or_else(|_| "[]".to_string())
	}

	/// Returns canonical JSON of a built-in preset [`LaceDocument`].
	///
	/// # Errors
	/// Returns a JS error if `id` is unknown.
	#[wasm_bindgen(js_name = presetDocJson)]
	pub fn preset_doc_json(id: &str) -> Result<String, JsValue> {
		let doc = preset_by_id(id).ok_or_else(|| JsValue::from_str(&format!("Unknown preset: {id}")))?;
		serde_json::to_string(&doc).map_err(|e| JsValue::from_str(&e.to_string()))
	}

	/// Renders the interactive stage (`artwork_inner_svg`, `overlay_inner_svg`, `view_box`, `missing_assets`).
	///
	/// # Errors
	/// Returns a JS error if `doc_json` cannot be parsed.
	#[wasm_bindgen(js_name = renderStageJson)]
	pub fn render_stage_json(
		&self,
		doc_json: &str,
		selected_layer_id: i32,
		show_unit_guide: bool,
		ribbon_three_periods: bool,
	) -> Result<String, JsValue> {
		let mut doc: LaceDocument = serde_json::from_str(doc_json).map_err(|e| JsValue::from_str(&e.to_string()))?;
		doc.clamp_valid();
		let sel = u32::try_from(selected_layer_id).ok();
		let stage = render_stage(&doc, &self.fonts, sel, show_unit_guide, ribbon_three_periods);
		serde_json::to_string(&stage).map_err(|e| JsValue::from_str(&e.to_string()))
	}

	/// Renders a map `{ "<layer_id>": "<svg ...>" }` of miniature actual-shape swatches for the layer list.
	///
	/// # Errors
	/// Returns a JS error if `doc_json` cannot be parsed.
	#[wasm_bindgen(js_name = renderSwatchesJson)]
	pub fn render_swatches_json(&self, doc_json: &str) -> Result<String, JsValue> {
		let mut doc: LaceDocument = serde_json::from_str(doc_json).map_err(|e| JsValue::from_str(&e.to_string()))?;
		doc.clamp_valid();
		let mut map = BTreeMap::new();
		for layer in &doc.layers {
			map.insert(layer.id.to_string(), render_layer_swatch_svg(layer, &self.fonts));
		}
		serde_json::to_string(&map).map_err(|e| JsValue::from_str(&e.to_string()))
	}

	/// Renders a miniature actual-shape swatch SVG for a single layer (fast path during live scrub).
	///
	/// # Errors
	/// Returns a JS error if `layer_json` cannot be parsed.
	#[wasm_bindgen(js_name = renderSingleSwatch)]
	pub fn render_single_swatch(&self, layer_json: &str) -> Result<String, JsValue> {
		let mut layer: LaceLayer = serde_json::from_str(layer_json).map_err(|e| JsValue::from_str(&e.to_string()))?;
		layer.clamp_valid();
		Ok(render_layer_swatch_svg(&layer, &self.fonts))
	}

	/// Renders a standalone, self-contained `<svg>` directly from the committed `LaceDocument` model.
	///
	/// # Errors
	/// Returns a JS error if `doc_json` or `opts_json` is invalid.
	#[wasm_bindgen(js_name = renderExportSvg)]
	pub fn render_export_svg_js(&self, doc_json: &str, opts_json: &str) -> Result<String, JsValue> {
		let mut doc: LaceDocument = serde_json::from_str(doc_json).map_err(|e| JsValue::from_str(&e.to_string()))?;
		doc.clamp_valid();
		let opts: ExportSvgOptions = serde_json::from_str(opts_json).map_err(|e| JsValue::from_str(&e.to_string()))?;
		Ok(render_export_svg(&doc, &self.fonts, &opts))
	}

	/// Builds a ready-to-copy HTML/CSS snippet for Web embedding.
	///
	/// # Errors
	/// Returns a JS error if `doc_json` or `color_mode` is invalid.
	#[wasm_bindgen(js_name = buildWebSnippet)]
	pub fn build_web_snippet_js(doc_json: &str, filename: &str, color_mode_json: &str) -> Result<String, JsValue> {
		let doc: LaceDocument = serde_json::from_str(doc_json).map_err(|e| JsValue::from_str(&e.to_string()))?;
		let mode: SvgColorMode = serde_json::from_str(color_mode_json).unwrap_or_default();
		Ok(build_web_snippet(&doc, filename, mode))
	}

	/// Deterministically randomizes unlocked layers using `seed` while keeping locked layers untouched.
	///
	/// # Errors
	/// Returns a JS error if `doc_json` cannot be parsed.
	#[wasm_bindgen(js_name = randomizeDocJson)]
	pub fn randomize_doc_json(doc_json: &str, seed: f64) -> Result<String, JsValue> {
		let mut doc: LaceDocument = serde_json::from_str(doc_json).map_err(|e| JsValue::from_str(&e.to_string()))?;
		let seed_u64 = (seed.abs() as u64).max(1);
		doc.randomize_unlocked(seed_u64);
		doc.clamp_valid();
		serde_json::to_string(&doc).map_err(|e| JsValue::from_str(&e.to_string()))
	}

	/// Borrows either `"palette"` (thread colors) or `"border"` (outermost trim layer) from `preset_id`.
	///
	/// # Errors
	/// Returns a JS error if `doc_json` or `preset_id` is invalid.
	#[wasm_bindgen(js_name = borrowPresetJson)]
	pub fn borrow_preset_json(doc_json: &str, preset_id: &str, mode: &str) -> Result<String, JsValue> {
		let mut doc: LaceDocument = serde_json::from_str(doc_json).map_err(|e| JsValue::from_str(&e.to_string()))?;
		let donor = preset_by_id(preset_id).ok_or_else(|| JsValue::from_str(&format!("Unknown preset: {preset_id}")))?;
		match mode {
			"palette" => doc.borrow_palette_from(&donor),
			"border" => doc.borrow_outer_border_from(&donor),
			_ => return Err(JsValue::from_str("Unsupported borrow mode (expected 'palette' or 'border').")),
		}
		doc.clamp_valid();
		serde_json::to_string(&doc).map_err(|e| JsValue::from_str(&e.to_string()))
	}

	/// Encodes `doc_json` into a versioned `#v=2&r=...` URL fragment (stripping local font filenames/bytes).
	///
	/// # Errors
	/// Returns a JS error if encoding fails.
	#[wasm_bindgen(js_name = encodeUrlHash)]
	pub fn encode_url_hash(doc_json: &str) -> Result<String, JsValue> {
		let doc: LaceDocument = serde_json::from_str(doc_json).map_err(|e| JsValue::from_str(&e.to_string()))?;
		doc.encode_url_fragment().map_err(|e| JsValue::from_str(&e))
	}

	/// Decodes a `#v=2&r=...` URL fragment into canonical `LaceDocument` JSON.
	///
	/// # Errors
	/// Returns a JS error if the hash is unsupported or invalid.
	#[wasm_bindgen(js_name = decodeUrlHash)]
	pub fn decode_url_hash(fragment: &str) -> Result<String, JsValue> {
		let doc = LaceDocument::decode_url_fragment(fragment).map_err(|e| JsValue::from_str(&e))?;
		serde_json::to_string(&doc).map_err(|e| JsValue::from_str(&e.to_string()))
	}

	/// Serializes `doc_json` into external `.lace.json` with anonymized `local:awaiting-*` slots.
	///
	/// # Errors
	/// Returns a JS error if `doc_json` is invalid.
	#[wasm_bindgen(js_name = encodeRecipeJson)]
	pub fn encode_recipe_json(doc_json: &str) -> Result<String, JsValue> {
		let doc: LaceDocument = serde_json::from_str(doc_json).map_err(|e| JsValue::from_str(&e.to_string()))?;
		doc.encode_recipe_json().map_err(|e| JsValue::from_str(&e))
	}

	/// Parses an external `.lace.json` file and normalizes any `local:*` IDs (including legacy `local:user-*`)
	/// into awaiting slots so pre-loaded `local:user-*` fonts never silently bind without explicit reassignment.
	///
	/// # Errors
	/// Returns a JS error if `raw_json` is invalid.
	#[wasm_bindgen(js_name = decodeRecipeJson)]
	pub fn decode_recipe_json(raw_json: &str) -> Result<String, JsValue> {
		let doc = LaceDocument::decode_recipe_json(raw_json).map_err(|e| JsValue::from_str(&e))?;
		serde_json::to_string(&doc).map_err(|e| JsValue::from_str(&e.to_string()))
	}

	/// Validates and normalizes an external SVG `<path d="...">` string without allowing DOM injection.
	///
	/// # Errors
	/// Returns a readable validation error if the SVG path syntax is invalid.
	#[wasm_bindgen(js_name = validateCustomPath)]
	pub fn validate_custom_path(raw: &str) -> Result<String, JsValue> {
		let path = BezierPath::parse_svg_d(raw).map_err(|e| JsValue::from_str(&e))?;
		Ok(path.centered_and_fitted(96.0).to_svg_d(2))
	}

	/// Resolves daily theme appearance via `lace-core` + `unuit::theme::Surface`.
	///
	/// # Errors
	/// Returns a JS error if JSON serialization fails.
	#[allow(clippy::needless_pass_by_value)]
	#[wasm_bindgen(js_name = resolveAppearanceJson)]
	pub fn resolve_appearance_json(
		stored_pref: Option<String>,
		os_scheme: Option<String>,
		previous_daily: Option<String>,
	) -> Result<String, JsValue> {
		let resolved = resolve_daily_appearance(stored_pref.as_deref(), os_scheme.as_deref(), previous_daily.as_deref());
		serde_json::to_string(&resolved).map_err(|e| JsValue::from_str(&e.to_string()))
	}

	/// Builds a `.unitypackage` (`.tar.gz`) directly in WebAssembly from rasterized RGBA lace pixels.
	///
	/// # Errors
	/// Returns a JS error if JSON parsing or package generation fails.
	#[wasm_bindgen(js_name = buildUnityPackage)]
	pub fn build_unity_package_js(doc_json: &str, opts_json: &str, rgba: &[u8], width: u32, height: u32) -> Result<Vec<u8>, JsValue> {
		let doc: LaceDocument = serde_json::from_str(doc_json).map_err(|e| JsValue::from_str(&e.to_string()))?;
		let req: WasmUnityOptions = serde_json::from_str(opts_json).map_err(|e| JsValue::from_str(&e.to_string()))?;
		let wrap_u_repeat = doc.topology == Topology::Ribbon && doc.ribbon_mode == RibbonMode::SeamlessTile;
		let opts = UnityPackageOptions {
			slug: req.slug.unwrap_or_else(|| doc.title.clone()),
			title: doc.title,
			wrap_u_repeat,
			material_preset: req.material_preset,
			include_normal_map: req.include_normal_map,
			normal_strength: req.normal_strength,
		};
		build_unity_package(rgba, width, height, &opts).map_err(|e| JsValue::from_str(&e))
	}

	/// Builds a `VRoid` Studio `.vroidcustomitem` (ZIP + `v1customitem` protobuf + 2048×2048 PNG)
	/// directly in WebAssembly from rasterized RGBA lace pixels.
	///
	/// # Errors
	/// Returns a JS error if JSON parsing or package generation fails.
	#[wasm_bindgen(js_name = buildVroidCustomItem)]
	pub fn build_vroid_custom_item_js(doc_json: &str, opts_json: &str, rgba: &[u8], width: u32, height: u32) -> Result<Vec<u8>, JsValue> {
		let doc: LaceDocument = serde_json::from_str(doc_json).map_err(|e| JsValue::from_str(&e.to_string()))?;
		let req: WasmVroidOptions = serde_json::from_str(opts_json).map_err(|e| JsValue::from_str(&e.to_string()))?;
		let opts = VroidCustomItemOptions {
			slug: req.slug.unwrap_or_else(|| doc.title.clone()),
			display_name: req.display_name.unwrap_or_else(|| doc.title.clone()),
			placement: req.placement,
			repeat_x: req.repeat_x,
			y_offset_px: req.y_offset_px,
			x_offset_px: req.x_offset_px,
			band_scale: req.band_scale,
		};
		build_vroid_custom_item(rgba, width, height, &opts).map_err(|e| JsValue::from_str(&e))
	}

	/// Renders a `preview_size × preview_size` RGBA `N00_Body_Skin` UV placement preview and coordinate summary in Rust.
	///
	/// # Errors
	/// Returns a JS error if JSON parsing or preview compositing fails.
	#[wasm_bindgen(js_name = renderVroidUvPreview)]
	pub fn render_vroid_uv_preview_js(
		opts_json: &str,
		src_rgba: &[u8],
		src_w: u32,
		src_h: u32,
		preview_size: u32,
	) -> Result<VroidUvPreview, JsValue> {
		let req: WasmVroidOptions = serde_json::from_str(opts_json).map_err(|e| JsValue::from_str(&e.to_string()))?;
		let opts = VroidCustomItemOptions {
			slug: req.slug.unwrap_or_else(|| "preview".to_string()),
			display_name: req.display_name.unwrap_or_else(|| "preview".to_string()),
			placement: req.placement,
			repeat_x: req.repeat_x,
			y_offset_px: req.y_offset_px,
			x_offset_px: req.x_offset_px,
			band_scale: req.band_scale,
		};
		let (rgba, summary) =
			render_vroid_uv_preview_rgba(src_rgba, src_w, src_h, &opts, preview_size).map_err(|e| JsValue::from_str(&e))?;
		Ok(VroidUvPreview { rgba, summary })
	}
}

/// Pure-safe-Rust `wgpu 31` + WGSL WebGPU 3D try-on preview binding (no WebGL fallback).
#[cfg(target_arch = "wasm32")]
#[wasm_bindgen]
pub struct LacePreview3d {
	inner: lace_preview3d::Preview3dRenderer,
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen]
impl LacePreview3d {
	/// Initializes WebGPU directly on an HTML `<canvas>` element.
	///
	/// # Errors
	/// Returns a JS error if WebGPU is unavailable or adapter creation fails.
	#[wasm_bindgen(js_name = create)]
	pub async fn create(canvas: web_sys::HtmlCanvasElement) -> Result<LacePreview3d, JsValue> {
		let inner = lace_preview3d::Preview3dRenderer::from_canvas(canvas)
			.await
			.map_err(|e| JsValue::from_str(&e))?;
		Ok(Self { inner })
	}

	pub fn resize(&mut self, width: u32, height: u32) {
		self.inner.resize(width, height);
	}

	#[wasm_bindgen(js_name = setShape)]
	pub fn set_shape(&mut self, shape: &str) {
		self.inner.set_shape(lace_preview3d::mesh::MeshShape::parse(shape));
	}

	#[wasm_bindgen(js_name = dragBy)]
	pub fn drag_by(&mut self, dx: f32, dy: f32) {
		self.inner.drag_by(dx, dy);
	}

	#[wasm_bindgen(js_name = zoomBy)]
	pub fn zoom_by(&mut self, delta_y: f32) {
		self.inner.zoom_by(delta_y);
	}

	#[wasm_bindgen(js_name = zoomScale)]
	pub fn zoom_scale(&mut self, factor: f32) {
		self.inner.zoom_scale(factor);
	}

	#[wasm_bindgen(js_name = panBy)]
	pub fn pan_by(&mut self, dx: f32, dy: f32) {
		self.inner.pan_by(dx, dy);
	}

	#[wasm_bindgen(js_name = resetPan)]
	pub fn reset_pan(&mut self) {
		self.inner.reset_pan();
	}

	#[wasm_bindgen(js_name = resetView)]
	pub fn reset_view(&mut self) {
		self.inner.reset_view();
	}

	#[wasm_bindgen(js_name = setLightDeg)]
	pub fn set_light_deg(&mut self, deg: f32) {
		self.inner.set_light_deg(deg);
	}

	#[wasm_bindgen(js_name = setMannequinOpacity)]
	pub fn set_mannequin_opacity(&mut self, opacity: f32) {
		self.inner.set_mannequin_opacity(opacity);
	}

	#[wasm_bindgen(js_name = setMannequinTone)]
	pub fn set_mannequin_tone(&mut self, tone: &str) {
		self.inner.set_mannequin_tone(lace_preview3d::mesh::MannequinTone::parse(tone));
	}

	#[wasm_bindgen(js_name = setBackingHex)]
	pub fn set_backing_hex(&mut self, hex: &str) {
		self.inner.set_backing_hex(hex);
	}

	/// Uploads RGBA lace pixels and generates real 2D-EDT relief normal maps inside Rust/WASM.
	///
	/// # Errors
	/// Returns a JS error if pixel buffer dimensions mismatch.
	#[wasm_bindgen(js_name = updateTexture)]
	pub fn update_texture(
		&mut self,
		rgba: &[u8],
		width: u32,
		height: u32,
		wrap_u_repeat: bool,
		normal_strength: f32,
	) -> Result<(), JsValue> {
		self.inner
			.update_texture(rgba, width, height, wrap_u_repeat, normal_strength)
			.map_err(|e| JsValue::from_str(&e))
	}

	/// Returns the first device-lost or uncaptured WebGPU error message, if any.
	#[wasm_bindgen(js_name = faultMessage)]
	#[must_use]
	pub fn fault_message(&self) -> Option<String> {
		self.inner.fault_message()
	}

	/// Renders a single WebGPU frame.
	///
	/// # Errors
	/// Returns a JS error if surface rendering fails.
	pub fn render(&mut self) -> Result<(), JsValue> {
		self.inner.render().map_err(|e| JsValue::from_str(&e))
	}
}
