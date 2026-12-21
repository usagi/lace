//! TrueType / OpenType font glyph Bézier outline extraction via `ttf-parser`.
//!
//! Converts character strings into pure mathematical 2D Bézier `<path>` contours so exported SVGs
//! never depend on system fonts and import cleanly into CAD/CAM/DTP tools.

use std::collections::BTreeMap;

use ttf_parser::{Face, OutlineBuilder};

use crate::path::{Affine2, BezierPath};

/// Maximum characters converted in a single typography lace motif unit.
pub const MAX_MOTIF_CHARS: usize = 8;

/// Built-in unmodified SIL OFL 1.1 font identifiers.
pub const FONT_ELSIE_SWASH: &str = "elsie-swash";
pub const FONT_PARISIENNE: &str = "parisienne";
pub const FONT_CINZEL_DECORATIVE: &str = "cinzel-decorative";

/// Outcome of extracting glyph outlines from a registered font.
#[derive(Debug, Clone)]
pub enum GlyphExtract {
	/// Successfully extracted centered & normalized 2D Bézier contours (canonical span ~100 units).
	Outlines(BezierPath),
	/// The requested font ID is not yet loaded (e.g. a shared recipe referencing a recipient's local font).
	MissingFont(String),
	/// The font is loaded, but none of the requested characters have non-empty outlines in it.
	MissingGlyphs(String),
}

/// Registry of loaded `.ttf` / `.otf` byte buffers (bundled SIL OFL fonts + user-dropped local fonts).
#[derive(Debug, Clone, Default)]
pub struct FontRegistry {
	fonts: BTreeMap<String, FontEntry>,
}

#[derive(Debug, Clone)]
pub struct FontEntry {
	pub id: String,
	pub display_name: String,
	pub is_local_user_font: bool,
	pub bytes: Vec<u8>,
}

impl FontRegistry {
	#[must_use]
	pub fn new() -> Self {
		Self::default()
	}

	/// Registers and validates a `.ttf` or `.otf` font buffer.
	///
	/// # Errors
	/// Returns an error if `ttf-parser` cannot parse face index 0.
	pub fn register_font(
		&mut self,
		id: impl Into<String>,
		display_name: impl Into<String>,
		is_local_user_font: bool,
		bytes: Vec<u8>,
	) -> Result<String, String> {
		let face = Face::parse(&bytes, 0).map_err(|e| format!("Invalid OpenType/TrueType font: {e}"))?;
		if face.number_of_glyphs() == 0 {
			return Err("Font contains zero glyphs.".to_string());
		}
		let id_str = id.into();
		let mut name_str = display_name.into();
		if name_str.trim().is_empty() {
			name_str = face
				.names()
				.into_iter()
				.find(|n| n.name_id == ttf_parser::name_id::FULL_NAME)
				.and_then(|n| n.to_string())
				.unwrap_or_else(|| id_str.clone());
		}
		self.fonts.insert(
			id_str.clone(),
			FontEntry {
				id: id_str.clone(),
				display_name: name_str,
				is_local_user_font,
				bytes,
			},
		);
		Ok(id_str)
	}

	#[must_use]
	pub fn contains(&self, id: &str) -> bool {
		self.fonts.contains_key(id)
	}

	#[must_use]
	pub fn get(&self, id: &str) -> Option<&FontEntry> {
		self.fonts.get(id)
	}

	#[must_use]
	pub fn is_local_font(&self, id: &str) -> bool {
		id.starts_with("local:") || self.fonts.get(id).is_some_and(|f| f.is_local_user_font)
	}

	/// Extracts centered, Y-down normalized Bézier contours (canonical size ~100.0 units) for `text`.
	#[must_use]
	pub fn extract_text_outlines(&self, font_id: &str, text: &str) -> GlyphExtract {
		let Some(entry) = self.fonts.get(font_id) else {
			return GlyphExtract::MissingFont(font_id.to_string());
		};
		let Ok(face) = Face::parse(&entry.bytes, 0) else {
			return GlyphExtract::MissingFont(font_id.to_string());
		};

		let chars: Vec<char> = text.chars().filter(|c| !c.is_control()).take(MAX_MOTIF_CHARS).collect();
		if chars.is_empty() {
			return GlyphExtract::MissingGlyphs(String::new());
		}

		let upm = f64::from(face.units_per_em().max(16));
		let scale = 100.0 / upm;
		let mut combined = BezierPath::new();
		let mut pen_x = 0.0_f64;

		for ch in chars {
			let Some(gid) = face.glyph_index(ch) else {
				continue;
			};
			let mut collector = GlyphPathBuilder {
				path: BezierPath::new(),
				offset_x: pen_x,
				scale,
			};
			if face.outline_glyph(gid, &mut collector).is_some() && !collector.path.is_empty() {
				combined.append(&collector.path);
			}
			let adv = face.glyph_hor_advance(gid).map_or(upm * 0.6, f64::from);
			pen_x += adv * scale;
		}

		if combined.is_empty() {
			return GlyphExtract::MissingGlyphs(text.to_string());
		}

		// Center bounding box at (0, 0) while preserving relative glyph proportions against em-height
		if let Some(b) = combined.bounds() {
			let c = b.center();
			combined = combined.transformed(Affine2::translate(-c.x, -c.y));
		}
		GlyphExtract::Outlines(combined)
	}
}

struct GlyphPathBuilder {
	path: BezierPath,
	offset_x: f64,
	scale: f64,
}

impl GlyphPathBuilder {
	fn map_x(&self, x: f32) -> f64 {
		self.offset_x + f64::from(x) * self.scale
	}

	fn map_y(&self, y: f32) -> f64 {
		// Font coordinates are Y-up; SVG coordinates are Y-down.
		-f64::from(y) * self.scale
	}
}

impl OutlineBuilder for GlyphPathBuilder {
	fn move_to(&mut self, x: f32, y: f32) {
		self.path.move_to(self.map_x(x), self.map_y(y));
	}

	fn line_to(&mut self, x: f32, y: f32) {
		self.path.line_to(self.map_x(x), self.map_y(y));
	}

	fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
		self.path.quad_to(self.map_x(x1), self.map_y(y1), self.map_x(x), self.map_y(y));
	}

	fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
		self.path.cubic_to(
			self.map_x(x1),
			self.map_y(y1),
			self.map_x(x2),
			self.map_y(y2),
			self.map_x(x),
			self.map_y(y),
		);
	}

	fn close(&mut self) {
		self.path.close();
	}
}
