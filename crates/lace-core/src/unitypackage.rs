//! Pure-safe-Rust `.unitypackage` (`.tar.gz`) builder with pure-Rust PNG encoding,
//! seamless-aware $O(W \cdot H)$ Euclidean distance transform relief maps (Height + Tangent-space Normal),
//! and zero-pink Unity `TextureImporter` / `Material` YAML generation.

use std::io::Write;

use flate2::Compression;
use flate2::write::GzEncoder;
use flate2::write::ZlibEncoder;
use serde::{Deserialize, Serialize};

const INF_DIST_SQ: f32 = 1.0e20;
const PNG_SIGNATURE: &[u8; 8] = b"\x89PNG\r\n\x1a\n";
const UNITY_STANDARD_SHADER_GUID: &str = "0000000000000000f000000000000000";

/// Material preset included in the generated `.unitypackage`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum UnityMaterialPreset {
	#[default]
	StandardCutout,
	StandardFade,
	LilToonCutout,
	LilToonTransparent,
}

impl UnityMaterialPreset {
	/// Human-readable preset name.
	#[must_use]
	pub const fn label(self) -> &'static str {
		match self {
			Self::StandardCutout => "Standard Cutout",
			Self::StandardFade => "Standard Fade",
			Self::LilToonCutout => "lilToon Cutout (Standard fallback)",
			Self::LilToonTransparent => "lilToon Transparent (Standard fallback)",
		}
	}

	const fn is_cutout(self) -> bool {
		matches!(self, Self::StandardCutout | Self::LilToonCutout)
	}

	const fn is_liltoon_ready(self) -> bool {
		matches!(self, Self::LilToonCutout | Self::LilToonTransparent)
	}
}

/// Options controlling `.unitypackage` contents and texture importer settings.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct UnityPackageOptions {
	pub slug: String,
	pub title: String,
	pub wrap_u_repeat: bool,
	#[serde(default)]
	pub material_preset: UnityMaterialPreset,
	#[serde(default = "default_true")]
	pub include_normal_map: bool,
	#[serde(default = "default_normal_strength")]
	pub normal_strength: f32,
}

const fn default_true() -> bool {
	true
}

const fn default_normal_strength() -> f32 {
	1.8
}

/// Generates a deterministic 32-lowercase-hex Unity GUID from a domain-separated key.
fn deterministic_guid(key: &str) -> String {
	let hi = fnv1a_64("unlace:guid:hi:", key);
	let lo = fnv1a_64("unlace:guid:lo:", key);
	format!("{hi:016x}{lo:016x}")
}

fn fnv1a_64_bytes(prefix: &str, data: &[u8]) -> u64 {
	let mut h: u64 = 0xcbf2_9ce4_8422_2325;
	for b in prefix.bytes().chain(data.iter().copied()) {
		h ^= u64::from(b);
		h = h.wrapping_mul(0x0100_0000_01b3);
	}
	h
}

fn fnv1a_64(prefix: &str, key: &str) -> u64 {
	fnv1a_64_bytes(prefix, key.as_bytes())
}

fn content_variant_hex(rgba: &[u8], width: u32, height: u32, opts: &UnityPackageOptions) -> String {
	let mut h: u64 = 0xcbf2_9ce4_8422_2325;
	let mut mix = |bytes: &[u8]| {
		for &b in bytes {
			h ^= u64::from(b);
			h = h.wrapping_mul(0x0100_0000_01b3);
		}
	};
	mix(b"unlace:pkg-variant:");
	mix(&width.to_le_bytes());
	mix(&height.to_le_bytes());
	mix(&[
		u8::from(opts.wrap_u_repeat),
		u8::from(opts.include_normal_map),
		match opts.material_preset {
			UnityMaterialPreset::StandardCutout => 0,
			UnityMaterialPreset::StandardFade => 1,
			UnityMaterialPreset::LilToonCutout => 2,
			UnityMaterialPreset::LilToonTransparent => 3,
		},
	]);
	mix(rgba);
	format!("{:08x}", h as u32)
}

fn sanitize_slug(raw: &str) -> String {
	let mut out = String::new();
	let mut prev_dash = false;
	for ch in raw.chars() {
		let lower = ch.to_ascii_lowercase();
		if lower.is_ascii_alphanumeric() {
			out.push(lower);
			prev_dash = false;
		} else if !prev_dash && !out.is_empty() {
			out.push('-');
			prev_dash = true;
		}
	}
	let trimmed = out.trim_end_matches('-');
	if trimmed.is_empty() {
		"lace-design".to_string()
	} else {
		trimmed.chars().take(48).collect()
	}
}

pub(crate) fn crc32_ieee(data: &[u8]) -> u32 {
	let mut crc: u32 = 0xffff_ffff;
	for &b in data {
		crc ^= u32::from(b);
		for _ in 0..8 {
			if (crc & 1) != 0 {
				crc = (crc >> 1) ^ 0xedb8_8320;
			} else {
				crc >>= 1;
			}
		}
	}
	!crc
}

fn push_png_chunk(out: &mut Vec<u8>, chunk_type: [u8; 4], data: &[u8]) {
	let len = data.len() as u32;
	out.extend_from_slice(&len.to_be_bytes());
	let crc_start = out.len();
	out.extend_from_slice(&chunk_type);
	out.extend_from_slice(data);
	let crc = crc32_ieee(&out[crc_start..]);
	out.extend_from_slice(&crc.to_be_bytes());
}

fn encode_png_raw(pixels: &[u8], width: u32, height: u32, color_type: u8, bpp: usize) -> Result<Vec<u8>, String> {
	let w = width as usize;
	let h = height as usize;
	let stride = w.checked_mul(bpp).ok_or("PNG stride overflow")?;
	let expected = stride.checked_mul(h).ok_or("PNG buffer overflow")?;
	if pixels.len() != expected {
		return Err(format!(
			"PNG pixel buffer mismatch: expected {expected} bytes, got {}",
			pixels.len()
		));
	}

	let mut filtered = Vec::with_capacity(h.saturating_mul(stride + 1));
	for y in 0..h {
		let row = &pixels[y * stride..(y + 1) * stride];
		// Filter type 1 (Sub): fast, lossless, and compresses lace edges effectively.
		filtered.push(1);
		for x in 0..stride {
			let left = if x >= bpp { row[x - bpp] } else { 0 };
			filtered.push(row[x].wrapping_sub(left));
		}
	}

	let mut encoder = ZlibEncoder::new(Vec::new(), Compression::fast());
	encoder.write_all(&filtered).map_err(|e| format!("PNG deflate error: {e}"))?;
	let idat = encoder.finish().map_err(|e| format!("PNG finalize error: {e}"))?;

	let mut png = Vec::with_capacity(idat.len() + 64);
	png.extend_from_slice(PNG_SIGNATURE);

	let mut ihdr = [0u8; 13];
	ihdr[0..4].copy_from_slice(&width.to_be_bytes());
	ihdr[4..8].copy_from_slice(&height.to_be_bytes());
	ihdr[8] = 8; // bit depth
	ihdr[9] = color_type;
	ihdr[10] = 0; // compression
	ihdr[11] = 0; // filter
	ihdr[12] = 0; // interlace
	push_png_chunk(&mut png, *b"IHDR", &ihdr);
	push_png_chunk(&mut png, *b"IDAT", &idat);
	push_png_chunk(&mut png, *b"IEND", &[]);
	Ok(png)
}

/// Encodes an RGBA8 image into a lossless PNG byte vector.
///
/// # Errors
/// Returns an error if buffer dimensions overflow or do not match `rgba.len()`.
pub fn encode_png_rgba(rgba: &[u8], width: u32, height: u32) -> Result<Vec<u8>, String> {
	encode_png_raw(rgba, width, height, 6, 4)
}

/// Encodes an RGB8 image into a lossless PNG byte vector.
///
/// # Errors
/// Returns an error if buffer dimensions overflow or do not match `rgb.len()`.
pub fn encode_png_rgb(rgb: &[u8], width: u32, height: u32) -> Result<Vec<u8>, String> {
	encode_png_raw(rgb, width, height, 2, 3)
}

/// Encodes an 8-bit grayscale image into a lossless PNG byte vector.
///
/// # Errors
/// Returns an error if buffer dimensions overflow or do not match `gray.len()`.
pub fn encode_png_gray(gray: &[u8], width: u32, height: u32) -> Result<Vec<u8>, String> {
	encode_png_raw(gray, width, height, 0, 1)
}

/// 1D squared Euclidean Distance Transform (Felzenszwalb & Huttenlocher lower envelope).
fn edt_1d(values: &[f32], dist_out: &mut [f32], sites: &mut [usize], bounds: &mut [f32]) {
	let len = values.len();
	if len == 0 {
		return;
	}
	let mut hull_top = 0usize;
	sites[0] = 0;
	bounds[0] = f32::NEG_INFINITY;
	bounds[1] = f32::INFINITY;

	for (idx, &val) in values.iter().enumerate().skip(1) {
		let idx_f = idx as f32;
		let mut intersect = loop {
			let ref_idx = sites[hull_top];
			let ref_f = ref_idx as f32;
			let num = (val + idx_f * idx_f) - (values[ref_idx] + ref_f * ref_f);
			let den = 2.0 * (idx_f - ref_f);
			let cur = num / den;
			if cur > bounds[hull_top] || hull_top == 0 {
				break cur;
			}
			hull_top -= 1;
		};
		// Guard against rare equal-value NaN when two samples are both INF_DIST_SQ
		if !intersect.is_finite() {
			intersect = bounds[hull_top].max(0.0);
		}
		hull_top += 1;
		sites[hull_top] = idx;
		bounds[hull_top] = intersect;
		bounds[hull_top + 1] = f32::INFINITY;
	}

	hull_top = 0;
	for (idx, out_val) in dist_out.iter_mut().enumerate().take(len) {
		let idx_f = idx as f32;
		while bounds[hull_top + 1] < idx_f {
			hull_top += 1;
		}
		let ref_idx = sites[hull_top];
		let dx = idx_f - ref_idx as f32;
		*out_val = dx * dx + values[ref_idx];
	}
}

/// Generates rounded-thread tangent-space Normal Map (`RGB8`) and Height Map (`Gray8`)
/// from an alpha mask using an $O(W \cdot H)$ 2D Euclidean distance transform.
///
/// When `wrap_u_repeat` is `true`, both distance transform and smoothing/gradients wrap periodically across X.
#[must_use]
pub fn generate_relief_maps(alpha: &[u8], width: usize, height: usize, wrap_u_repeat: bool, normal_strength: f32) -> (Vec<u8>, Vec<u8>) {
	let total = width * height;
	let radius = ((width.max(height) as f32) / 256.0).clamp(2.5, 14.0);
	let pad = if wrap_u_repeat {
		width.min((radius.ceil() as usize) + 8)
	} else {
		0
	};

	let mut dist_sq = vec![INF_DIST_SQ; total];
	let row_len = width + 2 * pad;
	let mut row_in = vec![INF_DIST_SQ; row_len];
	let mut row_out = vec![INF_DIST_SQ; row_len];
	let mut sites = vec![0usize; row_len.max(height)];
	let mut bounds = vec![0.0f32; row_len.max(height) + 1];

	// Pass 1: horizontal 1D EDT (periodic padding when wrap_u_repeat == true)
	for y in 0..height {
		let base = y * width;
		for (x, slot) in row_in.iter_mut().enumerate().take(row_len) {
			let sx = if wrap_u_repeat { (x + width - (pad % width)) % width } else { x };
			*slot = if alpha[base + sx] < 128 { 0.0 } else { INF_DIST_SQ };
		}
		edt_1d(&row_in, &mut row_out, &mut sites[..row_len], &mut bounds[..=row_len]);
		dist_sq[base..base + width].copy_from_slice(&row_out[pad..pad + width]);
	}

	// Pass 2: vertical 1D EDT (clamped top/bottom)
	let mut col_in = vec![0.0f32; height];
	let mut col_out = vec![0.0f32; height];
	for x in 0..width {
		for y in 0..height {
			col_in[y] = dist_sq[y * width + x];
		}
		edt_1d(&col_in, &mut col_out, &mut sites[..height], &mut bounds[..=height]);
		for y in 0..height {
			dist_sq[y * width + x] = col_out[y];
		}
	}

	// Map distance to smooth hemispherical embroidery thread profile
	let mut height_raw = vec![0.0f32; total];
	for i in 0..total {
		let alpha_norm = f32::from(alpha[i]) / 255.0;
		if alpha_norm <= 0.0 {
			continue;
		}
		let dist_px = dist_sq[i].max(0.0).sqrt();
		let ratio = (dist_px / radius).min(1.0);
		let inv = 1.0 - ratio;
		let profile = (1.0 - inv * inv).max(0.0).sqrt();
		let cov = alpha_norm.powf(0.7);
		height_raw[i] = (profile * cov).clamp(0.0, 1.0);
	}

	// Separable [0.25, 0.5, 0.25] smoothing to eliminate stepping on soft edges
	let mut height_tmp = vec![0.0f32; total];
	for y in 0..height {
		let base = y * width;
		for x in 0..width {
			let xl = if x == 0 { if wrap_u_repeat { width - 1 } else { 0 } } else { x - 1 };
			let xr = if x + 1 == width {
				if wrap_u_repeat { 0 } else { width - 1 }
			} else {
				x + 1
			};
			height_tmp[base + x] = 0.25 * height_raw[base + xl] + 0.5 * height_raw[base + x] + 0.25 * height_raw[base + xr];
		}
	}
	let mut h_smooth = vec![0.0f32; total];
	for y in 0..height {
		let yt = y.saturating_sub(1) * width;
		let yc = y * width;
		let yb = (y + 1).min(height - 1) * width;
		for x in 0..width {
			h_smooth[yc + x] = 0.25 * height_tmp[yt + x] + 0.5 * height_tmp[yc + x] + 0.25 * height_tmp[yb + x];
		}
	}

	let strength = normal_strength.clamp(0.2, 6.0);
	let mut normal_rgb = vec![0u8; total * 3];
	let mut height_gray = vec![0u8; total];

	let sample_h = |x: usize, y: usize| -> f32 { h_smooth[y * width + x] };
	for y in 0..height {
		let yu = y.saturating_sub(1);
		let yd = (y + 1).min(height - 1);
		for x in 0..width {
			let xl = if x == 0 { if wrap_u_repeat { width - 1 } else { 0 } } else { x - 1 };
			let xr = if x + 1 == width {
				if wrap_u_repeat { 0 } else { width - 1 }
			} else {
				x + 1
			};

			// 3x3 Sobel gradients (normalized by 4.0)
			let tl = sample_h(xl, yu);
			let tc = sample_h(x, yu);
			let tr = sample_h(xr, yu);
			let ml = sample_h(xl, y);
			let mr = sample_h(xr, y);
			let bl = sample_h(xl, yd);
			let bc = sample_h(x, yd);
			let br = sample_h(xr, yd);

			let gx = ((tr + 2.0 * mr + br) - (tl + 2.0 * ml + bl)) * 0.25;
			let gy = ((bl + 2.0 * bc + br) - (tl + 2.0 * tc + tr)) * 0.25;

			// Unity / OpenGL tangent-space convention: +X right, +Y up (screen-down gy is positive toward top bump)
			let nx = -gx * strength;
			let ny = gy * strength;
			let nz = 1.0_f32;
			let inv_len = (nx * nx + ny * ny + nz * nz).sqrt().recip();

			let idx = y * width + x;
			let o = idx * 3;
			normal_rgb[o] = ((nx * inv_len * 0.5 + 0.5) * 255.0).round().clamp(0.0, 255.0) as u8;
			normal_rgb[o + 1] = ((ny * inv_len * 0.5 + 0.5) * 255.0).round().clamp(0.0, 255.0) as u8;
			normal_rgb[o + 2] = ((nz * inv_len * 0.5 + 0.5) * 255.0).round().clamp(0.0, 255.0) as u8;
			height_gray[idx] = (h_smooth[idx] * 255.0).round().clamp(0.0, 255.0) as u8;
		}
	}

	(normal_rgb, height_gray)
}

#[derive(Clone, Copy)]
enum TextureKind {
	Albedo,
	Normal,
	LinearMask,
}

fn folder_meta_yaml(guid: &str) -> String {
	format!(
		"fileFormatVersion: 2\nguid: {guid}\nfolderAsset: yes\nDefaultImporter:\n  externalObjects: {{}}\n  userData: \n  assetBundleName: \n  assetBundleVariant: \n"
	)
}

fn native_meta_yaml(guid: &str) -> String {
	format!(
		"fileFormatVersion: 2\nguid: {guid}\nNativeFormatImporter:\n  externalObjects: {{}}\n  mainObjectFileID: 2100000\n  userData: \n  assetBundleName: \n  assetBundleVariant: \n"
	)
}

fn text_meta_yaml(guid: &str) -> String {
	format!(
		"fileFormatVersion: 2\nguid: {guid}\nTextScriptImporter:\n  externalObjects: {{}}\n  userData: \n  assetBundleName: \n  assetBundleVariant: \n"
	)
}

fn texture_meta_yaml(guid: &str, kind: TextureKind, wrap_u_repeat: bool, max_size: u32) -> String {
	let wrap_u = i32::from(!wrap_u_repeat); // 0 = Repeat, 1 = Clamp
	let (texture_type, srgb, alpha_usage, alpha_is_trans, preserve_cov) = match kind {
		TextureKind::Albedo => (0, 1, 1, 1, 1),
		TextureKind::Normal => (1, 0, 0, 0, 0),
		TextureKind::LinearMask => (0, 0, 0, 0, 0),
	};
	let linear_tex = i32::from(srgb == 0);
	let clamped_max = max_size.clamp(256, 8192);
	format!(
		"fileFormatVersion: 2
guid: {guid}
TextureImporter:
  internalIDToNameTable: []
  externalObjects: {{}}
  serializedVersion: 12
  mipmaps:
    mipMapMode: 0
    enableMipMap: 1
    sRGBTexture: {srgb}
    linearTexture: {linear_tex}
    fadeOut: 0
    borderMipMap: 0
    mipMapsPreserveCoverage: {preserve_cov}
    alphaTestReferenceValue: 0.5
    mipMapFadeDistanceStart: 1
    mipMapFadeDistanceEnd: 3
  bumpmap:
    convertToNormalMap: 0
    externalNormalMap: 0
    heightScale: 0.25
    normalMapFilter: 0
  isReadable: 0
  streamingMipmaps: 0
  streamingMipmapsPriority: 0
  grayScaleToAlpha: 0
  generateCubemap: 6
  cubemapConvolution: 0
  seamlessCubemap: 0
  textureFormat: 1
  maxTextureSize: {clamped_max}
  textureSettings:
    serializedVersion: 2
    filterMode: 1
    aniso: 4
    mipBias: 0
    wrapU: {wrap_u}
    wrapV: 1
    wrapW: 1
  nPOTScale: 0
  lightmap: 0
  compressionQuality: 50
  spriteMode: 0
  spriteExtrude: 1
  spriteMeshType: 1
  alignment: 0
  spritePivot: {{x: 0.5, y: 0.5}}
  spritePixelsToUnits: 100
  spriteBorder: {{x: 0, y: 0, z: 0, w: 0}}
  spriteGenerateFallbackPhysicsShape: 1
  alphaUsage: {alpha_usage}
  alphaIsTransparency: {alpha_is_trans}
  spriteTessellationDetail: -1
  textureType: {texture_type}
  textureShape: 1
  singleChannelComponent: 0
  flipbookRows: 1
  flipbookColumns: 1
  maxTextureSizeSet: 0
  compressionQualitySet: 0
  textureFormatSet: 0
  ignorePngGamma: 0
  applyGammaDecoding: 0
  platformSettings:
  - serializedVersion: 3
    buildTarget: DefaultTexturePlatform
    maxTextureSize: {clamped_max}
    resizeAlgorithm: 0
    textureFormat: -1
    textureCompression: 1
    compressionQuality: 50
    crunchedCompression: 0
    allowsAlphaSplitting: 0
    overridden: 0
    androidETC2FallbackOverride: 0
    forceMaximumCompressionQualityCompression: 0
  userData: 
  assetBundleName: 
  assetBundleVariant: 
"
	)
}

fn tex_ref(guid: Option<&str>) -> String {
	match guid {
		Some(g) => format!("{{fileID: 2800000, guid: {g}, type: 3}}"),
		None => "{fileID: 0}".to_string(),
	}
}

fn material_yaml(
	mat_name: &str,
	preset: UnityMaterialPreset,
	albedo_guid: &str,
	mask_guid: &str,
	normal_guid: Option<&str>,
	height_guid: Option<&str>,
	normal_strength: f32,
) -> String {
	let is_cutout = preset.is_cutout();
	let (mode, src_blend, dst_blend, zwrite, render_queue, base_keyword, render_type) = if is_cutout {
		(1, 1, 0, 1, 2450, "_ALPHATEST_ON", "TransparentCutout")
	} else {
		(2, 5, 10, 0, 3000, "_ALPHABLEND_ON", "Transparent")
	};
	let use_bump = i32::from(normal_guid.is_some());
	let keyword_items = if normal_guid.is_some() {
		format!("  - {base_keyword}\n  - _NORMALMAP\n")
	} else {
		format!("  - {base_keyword}\n")
	};
	let bump_scale = (normal_strength / 1.8).clamp(0.1, 3.0);
	let alpha_mask_block = if preset.is_liltoon_ready() {
		let mask_ref = tex_ref(Some(mask_guid));
		format!(
			"    - _AlphaMask:
        m_Texture: {mask_ref}
        m_Scale: {{x: 1, y: 1}}
        m_Offset: {{x: 0, y: 0}}
"
		)
	} else {
		String::new()
	};
	let liltoon_floats = if preset.is_liltoon_ready() {
		let trans_mode = i32::from(!is_cutout);
		format!(
			"    - _AlphaMaskMode: 1
    - _Cull: 0
    - _TransparentMode: {trans_mode}
    - _UseBumpMap: {use_bump}
"
		)
	} else {
		String::new()
	};
	let normal_ref = tex_ref(normal_guid);
	let albedo_ref = tex_ref(Some(albedo_guid));
	let height_ref = tex_ref(height_guid);
	let shader_guid = UNITY_STANDARD_SHADER_GUID;

	format!(
		"%YAML 1.1
%TAG !u! tag:unity3d.com,2011:
--- !u!21 &2100000
Material:
  serializedVersion: 8
  m_ObjectHideFlags: 0
  m_CorrespondingSourceObject: {{fileID: 0}}
  m_PrefabInstance: {{fileID: 0}}
  m_PrefabAsset: {{fileID: 0}}
  m_Name: {mat_name}
  m_Shader: {{fileID: 46, guid: {shader_guid}, type: 0}}
  m_ValidKeywords:
{keyword_items}  m_InvalidKeywords: []
  m_LightmapFlags: 4
  m_EnableInstancingVariants: 0
  m_DoubleSidedGI: 0
  m_CustomRenderQueue: {render_queue}
  stringTagMap:
    RenderType: {render_type}
  disabledShaderPasses: []
  m_SavedProperties:
    serializedVersion: 3
    m_TexEnvs:
    - _BumpMap:
        m_Texture: {normal_ref}
        m_Scale: {{x: 1, y: 1}}
        m_Offset: {{x: 0, y: 0}}
    - _MainTex:
        m_Texture: {albedo_ref}
        m_Scale: {{x: 1, y: 1}}
        m_Offset: {{x: 0, y: 0}}
    - _ParallaxMap:
        m_Texture: {height_ref}
        m_Scale: {{x: 1, y: 1}}
        m_Offset: {{x: 0, y: 0}}
{alpha_mask_block}    m_Floats:
    - _BumpScale: {bump_scale:.2}
    - _Cutoff: 0.45
    - _DstBlend: {dst_blend}
    - _Glossiness: 0.12
    - _Metallic: 0
    - _Mode: {mode}
    - _Parallax: 0.015
    - _SrcBlend: {src_blend}
    - _ZWrite: {zwrite}
{liltoon_floats}    m_Colors:
    - _Color: {{r: 1, g: 1, b: 1, a: 1}}
    - _EmissionColor: {{r: 0, g: 0, b: 0, a: 1}}
"
	)
}

fn readme_text(opts: &UnityPackageOptions, pkg_dir: &str, width: u32, height: u32, files: &[String]) -> String {
	let wrap_desc = if opts.wrap_u_repeat {
		"wrapU: Repeat (0) / wrapV: Clamp (1)  [Seamless Ribbon]"
	} else {
		"wrapU: Clamp (1) / wrapV: Clamp (1)  [Doily / Frame]"
	};
	let shader_note = if opts.material_preset.is_liltoon_ready() {
		"Material uses Unity's built-in Standard shader (Built-in Render Pipeline / VRChat)\n\
		 as a safe fallback so it never imports pink when lilToon is absent.\n\
		 When your project has lilToon installed, switch the Material's Shader dropdown to\n\
		 `lilToon` (Cutout or Transparent): _MainTex, _BumpMap, _AlphaMask, _Cutoff, and _Cull=0\n\
		 are already pre-assigned. In URP projects, convert or switch the shader to URP/Lit.\n"
	} else {
		"Material uses Unity's built-in Standard shader (Built-in Render Pipeline / VRChat).\n\
		 In URP projects, convert the material or switch its shader to URP/Lit.\n"
	};
	let mut file_lines = String::new();
	for f in files {
		file_lines.push_str("  - ");
		file_lines.push_str(f);
		file_lines.push('\n');
	}
	format!(
		"U.N. Lace Design Studio — Avatar Costume Package\n\
		 =================================================\n\n\
		 Title:       {}\n\
		 Asset Root:  {pkg_dir}/\n\
		 Resolution:  {width} x {height} px\n\
		 Wrap Mode:   {wrap_desc}\n\
		 Material:    {}\n\n\
		 Included Files:\n\
		 {file_lines}\n\
		 Shader Note:\n\
		 {shader_note}\n\
		 Texture & Artwork Usage:\n\
		 Exported lace textures generated with built-in motifs and bundled SIL OFL 1.1 fonts\n\
		 may be used freely inside your avatar/costume packages without embedding tool notices.\n\
		 If you used your own local .ttf/.otf font or custom SVG path, please follow that asset's license.\n",
		opts.title,
		opts.material_preset.label()
	)
}

/// Deterministic POSIX ustar tar writer (all metadata zeroed for byte reproducibility).
struct TarBuilder {
	buf: Vec<u8>,
}

impl TarBuilder {
	const fn new() -> Self {
		Self { buf: Vec::new() }
	}

	fn append_file(&mut self, path: &str, data: &[u8]) -> Result<(), String> {
		let name_bytes = path.as_bytes();
		if name_bytes.len() > 100 {
			return Err(format!("tar entry path exceeds 100 bytes: {path}"));
		}
		let mut hdr = [0u8; 512];
		hdr[0..name_bytes.len()].copy_from_slice(name_bytes);
		hdr[100..108].copy_from_slice(b"0000644\0");
		hdr[108..116].copy_from_slice(b"0000000\0");
		hdr[116..124].copy_from_slice(b"0000000\0");
		let size_oct = format!("{:011o}\0", data.len());
		hdr[124..136].copy_from_slice(size_oct.as_bytes());
		hdr[136..148].copy_from_slice(b"00000000000\0");
		hdr[148..156].copy_from_slice(b"        ");
		hdr[156] = b'0';
		hdr[257..263].copy_from_slice(b"ustar\0");
		hdr[263..265].copy_from_slice(b"00");

		let checksum: u32 = hdr.iter().map(|&b| u32::from(b)).sum();
		let chk_oct = format!("{checksum:06o}\0 ");
		hdr[148..156].copy_from_slice(chk_oct.as_bytes());

		self.buf.extend_from_slice(&hdr);
		self.buf.extend_from_slice(data);
		let rem = data.len() % 512;
		if rem != 0 {
			self.buf.resize(self.buf.len() + (512 - rem), 0);
		}
		Ok(())
	}

	fn append_unity_entry(&mut self, guid: &str, pathname: &str, meta: &str, asset: Option<&[u8]>) -> Result<(), String> {
		if let Some(bytes) = asset {
			self.append_file(&format!("{guid}/asset"), bytes)?;
		}
		self.append_file(&format!("{guid}/asset.meta"), meta.as_bytes())?;
		let path_with_nl = format!("{pathname}\n");
		self.append_file(&format!("{guid}/pathname"), path_with_nl.as_bytes())?;
		Ok(())
	}

	fn finish_gzip(mut self) -> Result<Vec<u8>, String> {
		self.buf.resize(self.buf.len() + 1024, 0);
		let mut gz = GzEncoder::new(Vec::new(), Compression::default());
		gz.write_all(&self.buf).map_err(|e| format!("gzip write error: {e}"))?;
		gz.finish().map_err(|e| format!("gzip finish error: {e}"))
	}
}

/// Builds a ready-to-import Unity `.unitypackage` (`.tar.gz`) directly from RGBA lace pixels.
///
/// # Errors
/// Returns an error if dimensions are invalid, the pixel buffer length mismatches,
/// or PNG / tar / gzip encoding fails.
pub fn build_unity_package(rgba: &[u8], width: u32, height: u32, opts: &UnityPackageOptions) -> Result<Vec<u8>, String> {
	if width < 16 || height < 16 {
		return Err("Unity package texture dimensions must be at least 16x16.".to_string());
	}
	let w = width as usize;
	let h = height as usize;
	let expected = w
		.checked_mul(h)
		.and_then(|n| n.checked_mul(4))
		.ok_or("Texture dimensions overflow")?;
	if rgba.len() != expected {
		return Err(format!("Expected {expected} RGBA bytes, got {}", rgba.len()));
	}

	let slug = sanitize_slug(&opts.slug);
	let variant = content_variant_hex(rgba, width, height, opts);
	let root_dir = "Assets/UNLace";
	let pkg_dir = format!("{root_dir}/{slug}_{variant}");
	let max_size = width.max(height);

	let albedo_path = format!("{pkg_dir}/Lace_{slug}_AlbedoAlpha.png");
	let mask_path = format!("{pkg_dir}/Lace_{slug}_Mask.png");
	let normal_path = format!("{pkg_dir}/Lace_{slug}_Normal.png");
	let height_path = format!("{pkg_dir}/Lace_{slug}_Height.png");
	let mat_name = format!("Lace_{slug}");
	let mat_path = format!("{pkg_dir}/{mat_name}.mat");
	let readme_path = format!("{pkg_dir}/README_UNLace.txt");

	let root_guid = deterministic_guid(root_dir);
	let pkg_guid = deterministic_guid(&pkg_dir);
	let albedo_guid = deterministic_guid(&albedo_path);
	let mask_guid = deterministic_guid(&mask_path);
	let normal_guid = deterministic_guid(&normal_path);
	let height_guid = deterministic_guid(&height_path);
	let mat_guid = deterministic_guid(&mat_path);
	let readme_guid = deterministic_guid(&readme_path);

	let albedo_png = encode_png_rgba(rgba, width, height)?;
	let alpha: Vec<u8> = rgba.as_chunks::<4>().0.iter().map(|p| p[3]).collect();
	let mask_png = encode_png_gray(&alpha, width, height)?;

	let mut included_files = vec![albedo_path.clone(), mask_path.clone()];
	let relief = if opts.include_normal_map {
		let (normal_rgb, height_gray) = generate_relief_maps(&alpha, w, h, opts.wrap_u_repeat, opts.normal_strength);
		let normal_png = encode_png_rgb(&normal_rgb, width, height)?;
		let height_png = encode_png_gray(&height_gray, width, height)?;
		included_files.push(normal_path.clone());
		included_files.push(height_path.clone());
		Some((normal_png, height_png))
	} else {
		None
	};
	included_files.push(mat_path.clone());
	included_files.push(readme_path.clone());

	let mat_yaml = material_yaml(
		&mat_name,
		opts.material_preset,
		&albedo_guid,
		&mask_guid,
		relief.as_ref().map(|_| normal_guid.as_str()),
		relief.as_ref().map(|_| height_guid.as_str()),
		opts.normal_strength,
	);
	let readme = readme_text(opts, &pkg_dir, width, height, &included_files);

	let mut tar = TarBuilder::new();
	tar.append_unity_entry(&root_guid, root_dir, &folder_meta_yaml(&root_guid), None)?;
	tar.append_unity_entry(&pkg_guid, &pkg_dir, &folder_meta_yaml(&pkg_guid), None)?;
	tar.append_unity_entry(
		&albedo_guid,
		&albedo_path,
		&texture_meta_yaml(&albedo_guid, TextureKind::Albedo, opts.wrap_u_repeat, max_size),
		Some(&albedo_png),
	)?;
	tar.append_unity_entry(
		&mask_guid,
		&mask_path,
		&texture_meta_yaml(&mask_guid, TextureKind::LinearMask, opts.wrap_u_repeat, max_size),
		Some(&mask_png),
	)?;
	if let Some((normal_png, height_png)) = relief {
		tar.append_unity_entry(
			&normal_guid,
			&normal_path,
			&texture_meta_yaml(&normal_guid, TextureKind::Normal, opts.wrap_u_repeat, max_size),
			Some(&normal_png),
		)?;
		tar.append_unity_entry(
			&height_guid,
			&height_path,
			&texture_meta_yaml(&height_guid, TextureKind::LinearMask, opts.wrap_u_repeat, max_size),
			Some(&height_png),
		)?;
	}
	tar.append_unity_entry(&mat_guid, &mat_path, &native_meta_yaml(&mat_guid), Some(mat_yaml.as_bytes()))?;
	tar.append_unity_entry(&readme_guid, &readme_path, &text_meta_yaml(&readme_guid), Some(readme.as_bytes()))?;

	tar.finish_gzip()
}

#[cfg(test)]
mod tests {
	use std::collections::BTreeMap;
	use std::io::Read;

	use flate2::read::GzDecoder;

	use super::*;

	fn parse_tar_entries(gz_bytes: &[u8]) -> BTreeMap<String, Vec<u8>> {
		let mut gz = GzDecoder::new(gz_bytes);
		let mut raw = Vec::new();
		gz.read_to_end(&mut raw).expect("decompress gzip");

		let mut map = BTreeMap::new();
		let mut pos = 0usize;
		while pos + 512 <= raw.len() {
			let hdr = &raw[pos..pos + 512];
			if hdr.iter().all(|&b| b == 0) {
				break;
			}
			let name_end = hdr[0..100].iter().position(|&b| b == 0).unwrap_or(100);
			let name = std::str::from_utf8(&hdr[0..name_end]).expect("utf8 tar path").to_string();

			let stored_chk_end = hdr[148..156].iter().position(|&b| b == 0 || b == b' ').unwrap_or(8);
			let stored_chk = u32::from_str_radix(std::str::from_utf8(&hdr[148..148 + stored_chk_end]).unwrap().trim(), 8).unwrap();
			let mut calc_hdr = hdr.to_vec();
			calc_hdr[148..156].copy_from_slice(b"        ");
			let calc_chk: u32 = calc_hdr.iter().map(|&b| u32::from(b)).sum();
			assert_eq!(stored_chk, calc_chk, "tar header checksum mismatch for {name}");

			let size_end = hdr[124..136].iter().position(|&b| b == 0 || b == b' ').unwrap_or(12);
			let size = usize::from_str_radix(std::str::from_utf8(&hdr[124..124 + size_end]).unwrap().trim(), 8).unwrap();
			let data_start = pos + 512;
			let data = raw[data_start..data_start + size].to_vec();
			map.insert(name, data);
			let blocks = size.div_ceil(512);
			pos = data_start + blocks * 512;
		}
		map
	}

	fn find_guid_by_suffix(entries: &BTreeMap<String, Vec<u8>>, suffix: &str) -> String {
		for (k, v) in entries {
			if k.ends_with("/pathname") {
				let p = std::str::from_utf8(v).unwrap().trim();
				if p.ends_with(suffix) {
					return k.strip_suffix("/pathname").unwrap().to_string();
				}
			}
		}
		panic!("missing pathname ending with {suffix}");
	}

	#[test]
	fn normal_map_orientation_and_seamless_u_wrap() {
		let w = 64usize;
		let h = 64usize;
		let mut alpha = vec![0u8; w * h];
		for y in 0..h {
			for x in 0..w {
				let dx = x as f32 - 31.5;
				let dy = y as f32 - 31.5;
				if dx * dx + dy * dy <= 12.0 * 12.0 {
					alpha[y * w + x] = 255;
				}
			}
		}
		let (normal, height) = generate_relief_maps(&alpha, w, h, false, 2.0);
		// Center points straight up (+Z)
		let ci = (32 * w + 32) * 3;
		assert!(normal[ci + 2] > 235, "center Z must face viewer, got {}", normal[ci + 2]);
		assert!(height[32 * w + 32] > 220, "center height must be raised");
		// Left edge tilts left (-X -> R < 128), right edge tilts right (+X -> R > 128)
		assert!(normal[(32 * w + 21) * 3] < 120, "left edge R must tilt -X");
		assert!(normal[(32 * w + 42) * 3] > 136, "right edge R must tilt +X");
		// Top edge tilts up (+Y -> G > 128), bottom edge tilts down (-Y -> G < 128)
		assert!(normal[(21 * w + 32) * 3 + 1] > 136, "top edge G must tilt +Y");
		assert!(normal[(42 * w + 32) * 3 + 1] < 120, "bottom edge G must tilt -Y");

		// Seamless horizontal wrap check: bump straddling x = 0 / x = W - 1
		let mut seam_alpha = vec![0u8; w * h];
		for y in 0..h {
			for x in 0..w {
				let dx = (x as f32).min(w as f32 - x as f32);
				let dy = y as f32 - 31.5;
				if dx * dx + dy * dy <= 8.0 * 8.0 {
					seam_alpha[y * w + x] = 255;
				}
			}
		}
		let (seam_normal, seam_height) = generate_relief_maps(&seam_alpha, w, h, true, 2.0);
		assert_eq!(seam_height[32 * w], seam_height[32 * w + 1].max(seam_height[32 * w]));
		let left_r = i16::from(seam_normal[(32 * w) * 3]);
		let right_r = i16::from(seam_normal[(32 * w + w - 1) * 3]);
		assert!(
			(left_r - 128).abs() <= 20,
			"seam center X normal should stay near neutral: {left_r}"
		);
		assert!(
			(right_r - left_r).abs() <= 30,
			"seam edges must wrap smoothly: {left_r} vs {right_r}"
		);
	}

	#[test]
	fn unitypackage_tar_gz_structure_png_and_guid_integrity() {
		let w = 32u32;
		let h = 32u32;
		let mut rgba = vec![0u8; (w * h * 4) as usize];
		for y in 8..24 {
			for x in 8..24 {
				let o = ((y * w + x) * 4) as usize;
				rgba[o] = 255;
				rgba[o + 1] = 255;
				rgba[o + 2] = 255;
				rgba[o + 3] = 255;
			}
		}

		let ribbon_bytes = build_unity_package(
			&rgba,
			w,
			h,
			&UnityPackageOptions {
				slug: "Rabbit Moon Cuff!".to_string(),
				title: "Rabbit Moon Cuff".to_string(),
				wrap_u_repeat: true,
				material_preset: UnityMaterialPreset::LilToonCutout,
				include_normal_map: true,
				normal_strength: 1.8,
			},
		)
		.expect("build ribbon unitypackage");
		let ribbon = parse_tar_entries(&ribbon_bytes);

		let albedo_guid = find_guid_by_suffix(&ribbon, "_AlbedoAlpha.png");
		let mask_guid = find_guid_by_suffix(&ribbon, "_Mask.png");
		let normal_guid = find_guid_by_suffix(&ribbon, "_Normal.png");
		let height_guid = find_guid_by_suffix(&ribbon, "_Height.png");
		let mat_guid = find_guid_by_suffix(&ribbon, ".mat");
		let _readme_guid = find_guid_by_suffix(&ribbon, "README_UNLace.txt");

		for g in [&albedo_guid, &mask_guid, &normal_guid, &height_guid] {
			let png = &ribbon[&format!("{g}/asset")];
			assert!(png.starts_with(PNG_SIGNATURE));
			assert!(png.windows(4).any(|win| win == b"IEND"));
		}

		let albedo_meta = std::str::from_utf8(&ribbon[&format!("{albedo_guid}/asset.meta")]).unwrap();
		assert!(albedo_meta.contains("\n  mipmaps:\n"));
		assert!(albedo_meta.contains("\n    sRGBTexture: 1\n"));
		assert!(albedo_meta.contains("\n    mipMapsPreserveCoverage: 1\n"));
		assert!(albedo_meta.contains("\n  textureSettings:\n"));
		assert!(albedo_meta.contains("\n    wrapU: 0\n"));
		assert!(albedo_meta.contains("\n    wrapV: 1\n"));

		let normal_meta = std::str::from_utf8(&ribbon[&format!("{normal_guid}/asset.meta")]).unwrap();
		assert!(normal_meta.contains("\n  textureType: 1\n") && normal_meta.contains("\n    wrapU: 0\n"));

		let mat = std::str::from_utf8(&ribbon[&format!("{mat_guid}/asset")]).unwrap();
		assert!(mat.contains(&albedo_guid) && mat.contains(&mask_guid) && mat.contains(&normal_guid) && mat.contains(&height_guid));
		assert!(mat.contains(UNITY_STANDARD_SHADER_GUID));
		assert!(mat.contains("\n  m_ValidKeywords:\n  - _ALPHATEST_ON\n  - _NORMALMAP\n"));
		assert!(!mat.contains("- _ALPHATEST_ON _NORMALMAP"));
		assert!(mat.contains("\n  m_SavedProperties:\n    serializedVersion: 3\n    m_TexEnvs:\n    - _BumpMap:\n        m_Texture: "));
		assert!(mat.contains("\n    - _AlphaMask:\n        m_Texture: ") && mat.contains("\n    - _UseBumpMap: 1\n"));

		// Distinct artworks sharing the exact same slug must never collide on Unity GUIDs or folders
		let mut rgba_alt = rgba.clone();
		rgba_alt[0] = 123;
		rgba_alt[3] = 200;
		let alt_bytes = build_unity_package(
			&rgba_alt,
			w,
			h,
			&UnityPackageOptions {
				slug: "Rabbit Moon Cuff!".to_string(),
				title: "Rabbit Moon Cuff".to_string(),
				wrap_u_repeat: true,
				material_preset: UnityMaterialPreset::LilToonCutout,
				include_normal_map: true,
				normal_strength: 1.8,
			},
		)
		.expect("build distinct ribbon unitypackage");
		let alt = parse_tar_entries(&alt_bytes);
		let alt_albedo_guid = find_guid_by_suffix(&alt, "_AlbedoAlpha.png");
		assert_ne!(albedo_guid, alt_albedo_guid, "distinct artworks must produce distinct GUIDs");
		let orig_path = std::str::from_utf8(&ribbon[&format!("{albedo_guid}/pathname")]).unwrap();
		let alt_path = std::str::from_utf8(&alt[&format!("{alt_albedo_guid}/pathname")]).unwrap();
		assert_ne!(orig_path, alt_path, "distinct artworks must use distinct folder variants");

		// Doily without normal map must use Clamp/Clamp and omit Normal/Height textures
		let doily_bytes = build_unity_package(
			&rgba,
			w,
			h,
			&UnityPackageOptions {
				slug: "Royal Swash Doily".to_string(),
				title: "Royal Swash Doily".to_string(),
				wrap_u_repeat: false,
				material_preset: UnityMaterialPreset::StandardCutout,
				include_normal_map: false,
				normal_strength: 1.8,
			},
		)
		.expect("build doily unitypackage");
		let doily = parse_tar_entries(&doily_bytes);
		let d_albedo = find_guid_by_suffix(&doily, "_AlbedoAlpha.png");
		let d_meta = std::str::from_utf8(&doily[&format!("{d_albedo}/asset.meta")]).unwrap();
		assert!(d_meta.contains("\n    wrapU: 1\n") && d_meta.contains("\n    wrapV: 1\n"));
		assert!(
			!doily
				.values()
				.any(|v| std::str::from_utf8(v).is_ok_and(|s| s.ends_with("_Normal.png\n")))
		);
	}
}
