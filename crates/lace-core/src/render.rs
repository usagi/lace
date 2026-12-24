//! Geometry synthesis and SVG renderer for Doily, Ribbon (1-period seamless & capped), and Frame topologies.
//!
//! Strictly separates committed lace artwork paths from non-destructive editor unit-guide overlays.

use std::f64::consts::{FRAC_PI_2, PI, TAU};
use std::fmt::Write as _;

use serde::{Deserialize, Serialize};

use crate::font::{FontRegistry, GlyphExtract};
use crate::model::{
	DOILY_CANVAS_SIZE, FriezeSymmetry, GuillocheKind, LaceDocument, LaceLayer, LayerStyle, MotifOrientation, MotifSpec, RIBBON_HEIGHT,
	RIBBON_PERIOD_WIDTH, RibbonMode, TattingKind, Topology, sanitize_hex_color,
};
use crate::path::{Affine2, BezierPath, Vec2};

/// Color mode for standalone SVG exports (and rasterized texture map channels).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum SvgColorMode {
	/// Self-contained fixed thread hex colors (`#RRGGBB`) — universal CAD/DTP/Web `<img>` default.
	#[default]
	FixedColors,
	/// Emits `currentColor` for thread fill/stroke so inline HTML `<svg>` inherits CSS `color`.
	CurrentColor,
	/// Opaque black `#000000` thread silhouette on transparent background (for CSS `mask-image`).
	MaskSilhouette,
	/// Pure `#FFFFFF` thread RGB preserving layer opacity/alpha (prevents dark-fringe bleed in 3D/avatar shaders).
	WhiteThreadAlpha,
	/// Opaque grayscale mask: white `#FFFFFF` thread on solid `#000000` background.
	MaskWhiteOnBlack,
	/// Inverted opaque grayscale mask: black `#000000` thread on solid `#FFFFFF` background.
	MaskBlackOnWhite,
}

/// Options for standalone SVG export.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct ExportSvgOptions {
	pub color_mode: SvgColorMode,
	/// Explicit solid background hex (`None` = transparent default!).
	pub background_hex: Option<String>,
	/// For `Topology::Ribbon` + `RibbonMode::SeamlessTile`, when `true`, exports 3 concatenated periods instead of 1 period.
	pub ribbon_three_periods: bool,
	/// Optional explicit pixel `width` and `height` attributes on root `<svg>`.
	pub pixel_size: Option<(u32, u32)>,
}

/// Notice emitted when a layer awaits an unloaded user asset (never silently substituted).
#[derive(Debug, Clone, Serialize)]
pub struct MissingAssetNotice {
	pub layer_id: u32,
	pub layer_name: String,
	pub kind: &'static str,
	pub detail: String,
}

/// Result of rendering the interactive studio stage.
#[derive(Debug, Clone, Serialize)]
pub struct StageRender {
	pub view_box: [f64; 4],
	pub recommended_size: [u32; 2],
	pub artwork_inner_svg: String,
	pub overlay_inner_svg: String,
	pub total_paths: usize,
	pub total_commands: usize,
	pub missing_assets: Vec<MissingAssetNotice>,
}

struct SynthesizedLayer {
	id: u32,
	path: BezierPath,
	style: LayerStyle,
	stroke_width: f64,
	color: String,
	opacity: f64,
}

/// Maximum cumulative vector path commands permitted when synthesizing a single document.
pub const MAX_TOTAL_RENDER_COMMANDS: usize = 250_000;

/// Returns the true repeating period count (`1` or `2`) for a seamless [`Topology::Ribbon`].
///
/// Odd-division layers with alternating motifs or [`FriezeSymmetry::Glide`] flip parity across
/// a single canonical period, so their true seamless tile spans 2 canonical periods (`512 × 320`).
#[must_use]
pub fn fundamental_ribbon_periods(doc: &LaceDocument) -> u32 {
	if doc.topology != Topology::Ribbon || doc.ribbon_mode != RibbonMode::SeamlessTile {
		return 1;
	}
	let needs_double = doc.layers.iter().any(|layer| {
		if !layer.visible {
			return false;
		}
		let is_discrete = !matches!(
			layer.motif,
			MotifSpec::Tatting {
				kind: TattingKind::ScallopChain | TattingKind::ReseauMesh,
				..
			} | MotifSpec::Guilloche { .. }
		);
		if !is_discrete {
			return false;
		}
		let sub = layer.divisions.clamp(1, 16);
		let has_alternating = matches!(layer.motif, MotifSpec::Emblem { alternate: Some(_), .. });
		let is_glide = layer.frieze == FriezeSymmetry::Glide;
		(sub % 2 == 1) && (has_alternating || is_glide)
	});
	if needs_double { 2 } else { 1 }
}

fn compute_view_box_for_periods(doc: &LaceDocument, ribbon_periods: u32) -> ([f64; 4], [u32; 2]) {
	match doc.topology {
		Topology::Doily => (
			[
				-DOILY_CANVAS_SIZE * 0.5,
				-DOILY_CANVAS_SIZE * 0.5,
				DOILY_CANVAS_SIZE,
				DOILY_CANVAS_SIZE,
			],
			[2048, 2048],
		),
		Topology::Ribbon => match doc.ribbon_mode {
			RibbonMode::SeamlessTile => {
				let periods = ribbon_periods.clamp(1, 16);
				let w = RIBBON_PERIOD_WIDTH * f64::from(periods);
				let px_w = periods * 512;
				([0.0, -RIBBON_HEIGHT * 0.5, w, RIBBON_HEIGHT], [px_w, 640])
			}
			RibbonMode::CappedDivider => {
				let span = f64::from(doc.ribbon_span_periods.clamp(2, 10)) * RIBBON_PERIOD_WIDTH;
				let total_w = span + 180.0;
				([-90.0, -RIBBON_HEIGHT * 0.5, total_w, RIBBON_HEIGHT], [2048, 512])
			}
		},
		Topology::Frame => {
			let (w, h) = doc.frame_aspect.dimensions();
			([-w * 0.5, -h * 0.5, w, h], [w as u32 * 2, h as u32 * 2])
		}
	}
}

/// Computes the canonical `[x, y, width, height]` `viewBox` and default export pixel dimensions.
#[must_use]
pub fn compute_view_box(doc: &LaceDocument, ribbon_three_periods: bool) -> ([f64; 4], [u32; 2]) {
	let tile_periods = fundamental_ribbon_periods(doc);
	let visible_periods = if ribbon_three_periods {
		(tile_periods * 3).min(16)
	} else {
		tile_periods
	};
	compute_view_box_for_periods(doc, visible_periods)
}

/// Renders the interactive studio stage (pure artwork inner SVG + separate non-destructive unit-guide overlay).
#[must_use]
pub fn render_stage(
	doc: &LaceDocument,
	fonts: &FontRegistry,
	selected_layer_id: Option<u32>,
	show_unit_guide: bool,
	ribbon_three_periods_preview: bool,
) -> StageRender {
	let tile_periods = fundamental_ribbon_periods(doc);
	let visible_periods = if ribbon_three_periods_preview {
		(tile_periods * 3).min(16)
	} else {
		tile_periods
	};
	let (view_box, recommended_size) = compute_view_box_for_periods(doc, visible_periods);
	let (layers, missing_assets) = synthesize_document(doc, fonts, visible_periods);

	let mut artwork = String::with_capacity(layers.len() * 1024);
	let mut total_cmds = 0_usize;
	for syn in &layers {
		total_cmds += syn.path.cmds.len();
		write_layer_svg_element(&mut artwork, syn, SvgColorMode::FixedColors, true);
	}

	let overlay_inner_svg = if show_unit_guide {
		selected_layer_id
			.and_then(|sel_id| {
				doc.layers
					.iter()
					.enumerate()
					.find(|(_, l)| l.id == sel_id && l.visible)
					.map(|(idx, layer)| render_unit_guide_overlay(doc, layer, idx + 1, view_box))
			})
			.unwrap_or_default()
	} else {
		String::new()
	};

	StageRender {
		view_box,
		recommended_size,
		artwork_inner_svg: artwork,
		overlay_inner_svg,
		total_paths: layers.len(),
		total_commands: total_cmds,
		missing_assets,
	}
}

/// Renders a standalone, self-contained `<svg>` directly from the committed `LaceDocument` model.
/// Never includes editor guides, selection badges, or private assets.
#[must_use]
pub fn render_export_svg(doc: &LaceDocument, fonts: &FontRegistry, opts: &ExportSvgOptions) -> String {
	let is_seamless_ribbon = doc.topology == Topology::Ribbon && doc.ribbon_mode == RibbonMode::SeamlessTile;
	let visible_periods = if is_seamless_ribbon {
		let tile_periods = fundamental_ribbon_periods(doc);
		if opts.ribbon_three_periods {
			(tile_periods * 3).min(16)
		} else if let Some((px_w, px_h)) = opts.pixel_size
			&& px_w > 0
			&& px_h > 0
		{
			let tile_ratio = (RIBBON_PERIOD_WIDTH * f64::from(tile_periods)) / RIBBON_HEIGHT;
			let target_ratio = f64::from(px_w) / f64::from(px_h);
			let tiles = (target_ratio / tile_ratio).round().clamp(1.0, 16.0) as u32;
			(tiles * tile_periods).min(16)
		} else {
			tile_periods
		}
	} else {
		1
	};
	let (vb, default_px) = compute_view_box_for_periods(doc, visible_periods);
	let (px_w, px_h) = opts.pixel_size.unwrap_or((default_px[0], default_px[1]));
	let (layers, _) = synthesize_document(doc, fonts, visible_periods);
	let par_attr = if is_seamless_ribbon && opts.pixel_size.is_some() {
		" preserveAspectRatio=\"none\""
	} else {
		""
	};

	let mut svg = String::with_capacity(layers.len() * 1024 + 512);
	let _ = write!(
		svg,
		"<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{px_w}\" height=\"{px_h}\" viewBox=\"{:.2} {:.2} {:.2} {:.2}\"{par_attr}>",
		vb[0], vb[1], vb[2], vb[3]
	);

	if !doc.title.trim().is_empty() {
		let _ = write!(svg, "<title>{}</title>", xml_escape(doc.title.trim()));
	}

	// Background handling: mask modes have deterministic opaque backgrounds; normal modes default to transparent
	let effective_bg: Option<String> = match opts.color_mode {
		SvgColorMode::MaskWhiteOnBlack => Some("#000000".to_string()),
		SvgColorMode::MaskBlackOnWhite => Some("#FFFFFF".to_string()),
		SvgColorMode::MaskSilhouette => None,
		SvgColorMode::FixedColors | SvgColorMode::CurrentColor | SvgColorMode::WhiteThreadAlpha => {
			opts.background_hex.as_deref().and_then(sanitize_hex_color)
		}
	};

	if let Some(bg) = effective_bg {
		let _ = write!(
			svg,
			"<rect x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" fill=\"{bg}\"/>",
			vb[0], vb[1], vb[2], vb[3]
		);
	}

	for syn in &layers {
		write_layer_svg_element(&mut svg, syn, opts.color_mode, false);
	}

	svg.push_str("</svg>");
	svg
}

/// Renders a `36 × 36` actual-shape miniature SVG swatch of a single layer's motif for the layer list UI.
#[must_use]
pub fn render_layer_swatch_svg(layer: &LaceLayer, fonts: &FontRegistry) -> String {
	let unit = match extract_primary_unit_motif(layer, fonts) {
		Ok(p) if !p.is_empty() => p.centered_and_fitted(26.0),
		_ => {
			let mut fallback = BezierPath::new();
			fallback.add_circle(0.0, 0.0, 10.0);
			fallback
		}
	};
	let d = unit.to_svg_d(1);
	match layer.style {
		LayerStyle::Filled => format!(
			"<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"-18 -18 36 36\" aria-hidden=\"true\"><path d=\"{d}\" fill=\"currentColor\" fill-rule=\"evenodd\"/></svg>"
		),
		LayerStyle::Stroked => format!(
			"<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"-18 -18 36 36\" aria-hidden=\"true\"><path d=\"{d}\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"1.6\" stroke-linecap=\"round\" stroke-linejoin=\"round\"/></svg>"
		),
		LayerStyle::FilledAndStroked => format!(
			"<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"-18 -18 36 36\" aria-hidden=\"true\"><path d=\"{d}\" fill=\"currentColor\" fill-opacity=\"0.45\" fill-rule=\"evenodd\" stroke=\"currentColor\" stroke-width=\"1.3\" stroke-linecap=\"round\" stroke-linejoin=\"round\"/></svg>"
		),
	}
}

/// Generates ready-to-paste HTML/CSS usage snippet tailored to the current topology and SVG color mode.
#[must_use]
pub fn build_web_snippet(doc: &LaceDocument, filename: &str, color_mode: SvgColorMode) -> String {
	match (doc.topology, doc.ribbon_mode, color_mode) {
		(Topology::Ribbon, RibbonMode::SeamlessTile, SvgColorMode::MaskSilhouette) => format!(
			"/* Seamless CSS mask-image chapter divider (inherits any CSS background-color!) */\n.lace-divider {{\n  block-size: 40px;\n  background-color: currentColor;\n  -webkit-mask: url(\"./{filename}\") repeat-x center / auto 100%;\n  mask: url(\"./{filename}\") repeat-x center / auto 100%;\n}}"
		),
		(Topology::Ribbon, RibbonMode::SeamlessTile, _) => format!(
			"/* Seamless repeating horizontal lace ribbon */\n.lace-ribbon {{\n  block-size: 48px;\n  background: url(\"./{filename}\") repeat-x center / auto 100%;\n}}"
		),
		(Topology::Frame, _, _) => format!(
			"<!-- Ornamental SVG card frame with safe inner content inset ({:.0}%) -->\n<figure class=\"lace-card\" style=\"position:relative; display:grid; place-items:center;\">\n  <img src=\"./{filename}\" alt=\"\" style=\"width:100%; height:auto; pointer-events:none;\">\n  <div style=\"position:absolute; inset:{:.0}%;\">Your content</div>\n</figure>",
			doc.frame_inset * 100.0,
			doc.frame_inset * 100.0
		),
		(_, _, SvgColorMode::CurrentColor) => format!(
			"<!-- Inline currentColor SVG: paste exported <svg> markup inside a styled wrapper -->\n<div class=\"lace-emblem\" style=\"color: #e6c26b; max-width: 320px;\">\n  <!-- Paste {filename} inline <svg> here -->\n</div>"
		),
		_ => format!(
			"<img src=\"./{filename}\" alt=\"{}\" loading=\"lazy\" decoding=\"async\">",
			xml_escape(&doc.title)
		),
	}
}

fn write_layer_svg_element(out: &mut String, syn: &SynthesizedLayer, mode: SvgColorMode, interactive_attrs: bool) {
	if syn.path.is_empty() {
		return;
	}
	let d = syn.path.to_svg_d(2);
	let color_str = match mode {
		SvgColorMode::FixedColors => syn.color.as_str(),
		SvgColorMode::CurrentColor => "currentColor",
		SvgColorMode::MaskSilhouette | SvgColorMode::MaskBlackOnWhite => "#000000",
		SvgColorMode::WhiteThreadAlpha | SvgColorMode::MaskWhiteOnBlack => "#FFFFFF",
	};

	let opaque_mask = matches!(
		mode,
		SvgColorMode::MaskSilhouette | SvgColorMode::MaskWhiteOnBlack | SvgColorMode::MaskBlackOnWhite
	);

	out.push_str("<path");
	if interactive_attrs {
		let _ = write!(out, " class=\"lace-layer-path\" data-layer-id=\"{}\"", syn.id);
	}
	let _ = write!(out, " d=\"{d}\"");

	match syn.style {
		LayerStyle::Filled => {
			let _ = write!(out, " fill=\"{color_str}\" fill-rule=\"evenodd\"");
		}
		LayerStyle::Stroked => {
			let _ = write!(
				out,
				" fill=\"none\" stroke=\"{color_str}\" stroke-width=\"{:.2}\" stroke-linecap=\"round\" stroke-linejoin=\"round\"",
				syn.stroke_width
			);
		}
		LayerStyle::FilledAndStroked => {
			let _ = write!(
				out,
				" fill=\"{color_str}\" fill-rule=\"evenodd\" stroke=\"{color_str}\" stroke-width=\"{:.2}\" stroke-linecap=\"round\" stroke-linejoin=\"round\"",
				syn.stroke_width
			);
		}
	}

	if !opaque_mask && (syn.opacity - 1.0).abs() > 1e-3 {
		let _ = write!(out, " opacity=\"{:.3}\"", syn.opacity);
	}
	out.push_str("/>");
}

fn synthesize_document(doc: &LaceDocument, fonts: &FontRegistry, ribbon_periods: u32) -> (Vec<SynthesizedLayer>, Vec<MissingAssetNotice>) {
	let mut out = Vec::with_capacity(doc.layers.len());
	let mut missing = Vec::new();
	let mut total_cmds = 0_usize;

	for layer in &doc.layers {
		if !layer.visible {
			continue;
		}
		let path = match synthesize_layer_geometry(doc, layer, fonts, ribbon_periods, &mut missing) {
			Some(p) if !p.is_empty() => p,
			_ => continue,
		};
		let next_total = total_cmds.saturating_add(path.cmds.len());
		if next_total > MAX_TOTAL_RENDER_COMMANDS {
			missing.push(MissingAssetNotice {
				layer_id: layer.id,
				layer_name: layer.name.clone(),
				kind: "command-limit",
				detail: format!("Exceeded {MAX_TOTAL_RENDER_COMMANDS} total path commands"),
			});
			continue;
		}
		total_cmds = next_total;
		out.push(SynthesizedLayer {
			id: layer.id,
			path,
			style: layer.style,
			stroke_width: layer.stroke_width,
			color: sanitize_hex_color(&layer.color).unwrap_or_else(|| "#FFFFFF".to_string()),
			opacity: layer.opacity.clamp(0.05, 1.0),
		});
	}
	(out, missing)
}

fn synthesize_layer_geometry(
	doc: &LaceDocument,
	layer: &LaceLayer,
	fonts: &FontRegistry,
	ribbon_periods: u32,
	missing: &mut Vec<MissingAssetNotice>,
) -> Option<BezierPath> {
	// Continuous mathematical / needlework structures adapt directly to the topology curve!
	match &layer.motif {
		MotifSpec::Tatting {
			kind: TattingKind::ScallopChain,
			picots,
			openness,
		} => {
			return Some(synthesize_scallop_chain(doc, layer, *picots, *openness, ribbon_periods));
		}
		MotifSpec::Tatting {
			kind: TattingKind::ReseauMesh,
			picots,
			openness,
		} => {
			return Some(synthesize_reseau_mesh(doc, layer, *picots, *openness, ribbon_periods));
		}
		MotifSpec::Guilloche {
			kind,
			lobes,
			modulation,
			harmonic,
		} => {
			return Some(synthesize_guilloche(
				doc,
				layer,
				*kind,
				*lobes,
				*modulation,
				*harmonic,
				ribbon_periods,
			));
		}
		_ => {}
	}

	// Discrete unit motif(s): primary + optional alternating secondary emblem
	let primary_unit = match extract_primary_unit_motif(layer, fonts) {
		Ok(p) => p,
		Err(notice) => {
			missing.push(notice);
			return None;
		}
	};
	let alternate_unit = match &layer.motif {
		MotifSpec::Emblem { alternate: Some(alt), .. } => Some(alt.build_path()),
		_ => None,
	};

	let local_base = Affine2::skew_x(layer.skew_x_deg)
		.then(Affine2::scale(layer.scale * layer.aspect, layer.scale))
		.then(Affine2::rotate(layer.local_rotate_deg.to_radians()));
	let p_unit = primary_unit.transformed(local_base);
	let a_unit = alternate_unit.map(|u| u.transformed(local_base));

	Some(match doc.topology {
		Topology::Doily => place_discrete_doily(layer, &p_unit, a_unit.as_ref()),
		Topology::Ribbon => place_discrete_ribbon(doc, layer, &p_unit, a_unit.as_ref(), ribbon_periods),
		Topology::Frame => place_discrete_frame(doc, layer, &p_unit, a_unit.as_ref()),
	})
}

fn extract_primary_unit_motif(layer: &LaceLayer, fonts: &FontRegistry) -> Result<BezierPath, MissingAssetNotice> {
	match &layer.motif {
		MotifSpec::Typography { font_id, text } => match fonts.extract_text_outlines(font_id, text) {
			GlyphExtract::Outlines(p) => Ok(p),
			GlyphExtract::MissingFont(fid) => Err(MissingAssetNotice {
				layer_id: layer.id,
				layer_name: layer.name.clone(),
				kind: "missing-font",
				detail: fid,
			}),
			GlyphExtract::MissingGlyphs(chars) => Err(MissingAssetNotice {
				layer_id: layer.id,
				layer_name: layer.name.clone(),
				kind: "missing-glyphs",
				detail: chars,
			}),
		},
		MotifSpec::Tatting {
			kind: TattingKind::TattingRing,
			picots,
			openness,
		} => Ok(build_tatting_ring_unit(*picots, *openness)),
		MotifSpec::Tatting {
			kind: TattingKind::EyeletFlower,
			picots,
			openness,
		} => Ok(build_eyelet_flower_unit(*picots, *openness)),
		MotifSpec::Emblem { primary, .. } => Ok(primary.build_path()),
		MotifSpec::CustomPath { path_d, .. } => match BezierPath::parse_svg_d(path_d) {
			Ok(p) => Ok(p.centered_and_fitted(96.0)),
			Err(err) => Err(MissingAssetNotice {
				layer_id: layer.id,
				layer_name: layer.name.clone(),
				kind: "invalid-path",
				detail: err,
			}),
		},
		// Continuous motifs handled separately; provide clean swatch fallback for layer list thumbnails
		MotifSpec::Tatting {
			kind: TattingKind::ScallopChain,
			picots,
			openness,
		} => Ok(build_tatting_ring_unit((*picots).max(3), *openness)),
		MotifSpec::Tatting {
			kind: TattingKind::ReseauMesh,
			..
		} => {
			let mut d = BezierPath::new();
			d.move_to(0.0, -34.0);
			d.line_to(34.0, 0.0);
			d.line_to(0.0, 34.0);
			d.line_to(-34.0, 0.0);
			d.close();
			d.add_circle(0.0, -34.0, 4.0);
			d.add_circle(34.0, 0.0, 4.0);
			d.add_circle(0.0, 34.0, 4.0);
			d.add_circle(-34.0, 0.0, 4.0);
			Ok(d)
		}
		MotifSpec::Guilloche { lobes, modulation, .. } => {
			let k = f64::from((*lobes).clamp(3, 10));
			let mut pts = Vec::with_capacity(96);
			for i in 0..96 {
				let t = f64::from(i) * TAU / 96.0;
				let r = 28.0 * (1.0 + modulation.clamp(0.15, 0.7) * (k * t).cos());
				pts.push(Vec2::new(r * t.cos(), r * t.sin()));
			}
			Ok(BezierPath::from_smooth_closed(&pts))
		}
	}
}

fn build_tatting_ring_unit(picots: u32, openness: f64) -> BezierPath {
	let mut p = BezierPath::new();
	let rx = 26.0 * openness.clamp(0.4, 1.5);
	let ry = 34.0;
	// Outer & inner double-stitch tatting ring
	p.add_ellipse(0.0, 0.0, rx, ry);
	p.add_ellipse(0.0, 2.0, (rx * 0.56).max(4.0), (ry * 0.56).max(5.0));

	// Delicate picot loops crowning the upper arc (-155 deg .. -25 deg)
	let n = picots.clamp(0, 18);
	for i in 0..n {
		let t = if n == 1 { 0.5 } else { f64::from(i) / f64::from(n - 1) };
		let ang = (-152.0_f64 + t * 124.0).to_radians();
		let (sa, ca) = ang.sin_cos();
		let bx = (rx + 5.5) * ca;
		let by = (ry + 5.5) * sa;
		p.add_circle(bx, by, 4.4);
	}
	p
}

fn build_eyelet_flower_unit(picots: u32, openness: f64) -> BezierPath {
	let mut p = BezierPath::new();
	let n = picots.clamp(4, 14);
	let r_ring = 22.0 * openness.clamp(0.5, 1.4);
	p.add_circle(0.0, 0.0, 7.5);
	for i in 0..n {
		let ang = f64::from(i) * TAU / f64::from(n);
		let petal = {
			let mut e = BezierPath::new();
			e.add_ellipse(0.0, -r_ring, 5.5, 11.0);
			e
		};
		p.append_transformed(&petal, Affine2::rotate(ang));
	}
	p
}

fn place_station_motif(
	out: &mut BezierPath,
	unit: &BezierPath,
	pos: Vec2,
	world_angle_rad: f64,
	mirrored_x: bool,
	mirrored_y: bool,
	orientation: MotifOrientation,
) {
	let sx = if mirrored_x && orientation == MotifOrientation::FollowSymmetry {
		-1.0
	} else {
		1.0
	};
	let sy = if mirrored_y && orientation == MotifOrientation::FollowSymmetry {
		-1.0
	} else {
		1.0
	};
	let rot = match orientation {
		MotifOrientation::KeepUpright => 0.0,
		MotifOrientation::FollowSymmetry | MotifOrientation::KeepChirality => world_angle_rad,
	};
	let m = Affine2::scale(sx, sy)
		.then(Affine2::rotate(rot))
		.then(Affine2::translate(pos.x, pos.y));
	out.append_transformed(unit, m);
}

fn place_discrete_doily(layer: &LaceLayer, primary: &BezierPath, alternate: Option<&BezierPath>) -> BezierPath {
	let mut out = BezierPath::new();
	let n = layer.divisions.clamp(1, 96);
	let step = TAU / f64::from(n);
	let phase = layer.phase_deg.to_radians();
	let r = layer.radius;

	for i in 0..n {
		let unit = if i % 2 == 1
			&& let Some(alt) = alternate
		{
			alt
		} else {
			primary
		};
		let theta = phase + f64::from(i) * step;
		// Station at top (0, -r) rotated by theta, plus tangential shift
		let local_pos = Vec2::new(layer.tangential_shift, -r);
		let rot = Affine2::rotate(theta);
		let world_pos = rot.apply(local_pos);
		place_station_motif(&mut out, unit, world_pos, theta, false, false, layer.orientation);

		if layer.mirror {
			// Dihedral reflection across the bisector ray theta + step/2 (or radial mirror pair)
			let local_mirror = Vec2::new(-layer.tangential_shift, -r);
			let rot_m = Affine2::rotate(theta + step * 0.5);
			let world_pos_m = if layer.tangential_shift.abs() > 1e-3 {
				rot.apply(local_mirror)
			} else {
				rot_m.apply(Vec2::new(0.0, -r))
			};
			let ang_m = if layer.tangential_shift.abs() > 1e-3 {
				theta
			} else {
				theta + step * 0.5
			};
			place_station_motif(&mut out, unit, world_pos_m, ang_m, true, false, layer.orientation);
		}
	}
	out
}

fn place_discrete_ribbon(
	doc: &LaceDocument,
	layer: &LaceLayer,
	primary: &BezierPath,
	alternate: Option<&BezierPath>,
	ribbon_periods: u32,
) -> BezierPath {
	let mut out = BezierPath::new();
	let sub = layer.divisions.clamp(1, 16);
	let step = RIBBON_PERIOD_WIDTH / f64::from(sub);
	let phase_x = (layer.phase_deg / 360.0) * RIBBON_PERIOD_WIDTH + layer.tangential_shift;

	let (period_start, period_end) = match doc.ribbon_mode {
		// Wrap neighbor periods [-1, ..., ribbon_periods] so boundaries match seamlessly!
		RibbonMode::SeamlessTile => (-1_i32, ribbon_periods.clamp(1, 16).cast_signed()),
		RibbonMode::CappedDivider => (0_i32, doc.ribbon_span_periods.clamp(2, 10).cast_signed() - 1),
	};

	for p in period_start..=period_end {
		let base_x = f64::from(p) * RIBBON_PERIOD_WIDTH;
		for k in 0..sub {
			let global_idx = p * sub.cast_signed() + k.cast_signed();
			let unit = if global_idx.rem_euclid(2) == 1
				&& let Some(alt) = alternate
			{
				alt
			} else {
				primary
			};
			let cx = base_x + (f64::from(k) + 0.5) * step + phase_x;
			let cy = layer.radius;

			match layer.frieze {
				FriezeSymmetry::Hop => {
					place_station_motif(&mut out, unit, Vec2::new(cx, cy), 0.0, false, false, layer.orientation);
				}
				FriezeSymmetry::Sidle => {
					place_station_motif(
						&mut out,
						unit,
						Vec2::new(cx - step * 0.22, cy),
						0.0,
						false,
						false,
						layer.orientation,
					);
					place_station_motif(&mut out, unit, Vec2::new(cx + step * 0.22, cy), 0.0, true, false, layer.orientation);
				}
				FriezeSymmetry::Jump => {
					place_station_motif(&mut out, unit, Vec2::new(cx, cy), 0.0, false, false, layer.orientation);
					if cy.abs() > 1e-2 {
						let rot_flip = if layer.orientation == MotifOrientation::KeepUpright {
							0.0
						} else {
							PI
						};
						place_station_motif(&mut out, unit, Vec2::new(cx, -cy), rot_flip, true, false, layer.orientation);
					}
				}
				FriezeSymmetry::Glide => {
					let odd = global_idx.rem_euclid(2) == 1;
					let y_pos = if odd { -cy } else { cy };
					place_station_motif(&mut out, unit, Vec2::new(cx, y_pos), 0.0, false, odd, layer.orientation);
				}
				FriezeSymmetry::SpinningSidle => {
					for &(dx, mx) in &[(-step * 0.22, false), (step * 0.22, true)] {
						place_station_motif(&mut out, unit, Vec2::new(cx + dx, cy), 0.0, mx, false, layer.orientation);
						if cy.abs() > 1e-2 {
							place_station_motif(&mut out, unit, Vec2::new(cx + dx, -cy), 0.0, mx, true, layer.orientation);
						}
					}
				}
			}
		}
	}

	// Ornamental left/right finials in CappedDivider mode
	if doc.ribbon_mode == RibbonMode::CappedDivider {
		let span_w = f64::from(doc.ribbon_span_periods.clamp(2, 10)) * RIBBON_PERIOD_WIDTH;
		place_station_motif(
			&mut out,
			primary,
			Vec2::new(-34.0, 0.0),
			-FRAC_PI_2,
			false,
			false,
			layer.orientation,
		);
		place_station_motif(
			&mut out,
			primary,
			Vec2::new(span_w + 34.0, 0.0),
			FRAC_PI_2,
			true,
			false,
			layer.orientation,
		);
	}

	out
}

fn place_discrete_frame(doc: &LaceDocument, layer: &LaceLayer, primary: &BezierPath, alternate: Option<&BezierPath>) -> BezierPath {
	let mut out = BezierPath::new();
	let (w, h) = doc.frame_aspect.dimensions();
	let base_margin = w.min(h) * 0.13;
	let half_x = (w * 0.5 - base_margin + layer.radius).clamp(60.0, w * 0.48);
	let half_y = (h * 0.5 - base_margin + layer.radius).clamp(60.0, h * 0.48);

	let nx = layer.divisions.clamp(2, 32);
	let ny = ((f64::from(nx) * (half_y / half_x)).round() as u32).clamp(2, 32);

	// 4 fixed corner ornaments angled outward at 45° diagonals
	let corners = [
		(Vec2::new(-half_x, -half_y), -PI * 0.25),
		(Vec2::new(half_x, -half_y), PI * 0.25),
		(Vec2::new(half_x, half_y), PI * 0.75),
		(Vec2::new(-half_x, half_y), -PI * 0.75),
	];
	for &(cpos, cang) in &corners {
		place_station_motif(&mut out, primary, cpos, cang, false, false, layer.orientation);
	}

	// Top & bottom straight integer-repeated edges (skipping corner stations 0 and nx)
	for i in 1..nx {
		let t = f64::from(i) / f64::from(nx);
		let x = -half_x + t * (2.0 * half_x);
		let unit = if i % 2 == 1
			&& let Some(alt) = alternate
		{
			alt
		} else {
			primary
		};
		let mirror_pair = layer.mirror && (i * 2 > nx);
		place_station_motif(&mut out, unit, Vec2::new(x, -half_y), 0.0, mirror_pair, false, layer.orientation);
		place_station_motif(&mut out, unit, Vec2::new(x, half_y), PI, !mirror_pair, false, layer.orientation);
	}

	// Left & right straight integer-repeated edges
	for j in 1..ny {
		let t = f64::from(j) / f64::from(ny);
		let y = -half_y + t * (2.0 * half_y);
		let unit = if j % 2 == 1
			&& let Some(alt) = alternate
		{
			alt
		} else {
			primary
		};
		let mirror_pair = layer.mirror && (j * 2 > ny);
		place_station_motif(
			&mut out,
			unit,
			Vec2::new(half_x, y),
			FRAC_PI_2,
			mirror_pair,
			false,
			layer.orientation,
		);
		place_station_motif(
			&mut out,
			unit,
			Vec2::new(-half_x, y),
			-FRAC_PI_2,
			!mirror_pair,
			false,
			layer.orientation,
		);
	}

	out
}

fn synthesize_scallop_chain(doc: &LaceDocument, layer: &LaceLayer, picots: u32, openness: f64, ribbon_periods: u32) -> BezierPath {
	let mut p = BezierPath::new();
	let amp = 26.0 * layer.scale * openness.clamp(0.3, 1.6);
	let n_picots = picots.clamp(0, 16);

	match doc.topology {
		Topology::Doily => {
			let n = layer.divisions.clamp(3, 96);
			let r = layer.radius.abs().max(24.0);
			let phase = layer.phase_deg.to_radians();
			let step = TAU / f64::from(n);

			// Outer & inner scalloped cord arches
			for &offset in &[0.0, -5.5 * layer.scale] {
				let r_base = (r + offset).max(8.0);
				for i in 0..n {
					let a0 = phase + f64::from(i) * step;
					let a1 = a0 + step;
					let p0 = Vec2::new(r_base * a0.sin(), -r_base * a0.cos());
					let p3 = Vec2::new(r_base * a1.sin(), -r_base * a1.cos());
					let c1_a = a0 + step * 0.30;
					let c2_a = a0 + step * 0.70;
					let r_peak = r_base + amp * 1.32;
					let c1 = Vec2::new(r_peak * c1_a.sin(), -r_peak * c1_a.cos());
					let c2 = Vec2::new(r_peak * c2_a.sin(), -r_peak * c2_a.cos());
					if i == 0 {
						p.move_to(p0.x, p0.y);
					}
					p.cubic_to(c1.x, c1.y, c2.x, c2.y, p3.x, p3.y);
				}
				p.close();
			}

			// Picot pearl loops along each scallop crest
			for i in 0..n {
				let a0 = phase + f64::from(i) * step;
				for k in 0..n_picots {
					let u = (f64::from(k) + 1.0) / (f64::from(n_picots) + 1.0);
					let ang = a0 + u * step;
					let arch = (u * PI).sin();
					let rp = r + amp * arch + 5.2 * layer.scale;
					p.add_circle(rp * ang.sin(), -rp * ang.cos(), 3.6 * layer.scale);
				}
			}
		}
		Topology::Ribbon => {
			let sub = layer.divisions.clamp(1, 16);
			let step = RIBBON_PERIOD_WIDTH / f64::from(sub);
			let (p_start, p_end) = match doc.ribbon_mode {
				RibbonMode::SeamlessTile => (-1_i32, ribbon_periods.clamp(1, 16).cast_signed()),
				RibbonMode::CappedDivider => (0_i32, doc.ribbon_span_periods.clamp(2, 10).cast_signed() - 1),
			};
			let signs: &[f64] = if matches!(layer.frieze, FriezeSymmetry::Jump | FriezeSymmetry::SpinningSidle) && layer.radius.abs() > 1e-2
			{
				&[1.0, -1.0]
			} else {
				&[1.0]
			};

			for &sgn in signs {
				let y_base = layer.radius * sgn;
				let dir = if y_base >= 0.0 { 1.0 } else { -1.0 };
				for &cord_off in &[0.0, -4.5 * layer.scale * dir] {
					let y0 = y_base + cord_off;
					let mut first = true;
					for per in p_start..=p_end {
						let bx = f64::from(per) * RIBBON_PERIOD_WIDTH;
						for k in 0..sub {
							let x0 = bx + f64::from(k) * step;
							let x1 = x0 + step;
							if first {
								p.move_to(x0, y0);
								first = false;
							}
							p.cubic_to(
								x0 + step * 0.28,
								y0 + dir * amp * 1.3,
								x0 + step * 0.72,
								y0 + dir * amp * 1.3,
								x1,
								y0,
							);
						}
					}
				}
				for per in p_start..=p_end {
					let bx = f64::from(per) * RIBBON_PERIOD_WIDTH;
					for k in 0..sub {
						let x0 = bx + f64::from(k) * step;
						for m in 0..n_picots {
							let u = (f64::from(m) + 1.0) / (f64::from(n_picots) + 1.0);
							let arch = (u * PI).sin();
							let xp = x0 + u * step;
							let yp = y_base + dir * (amp * arch + 4.8 * layer.scale);
							p.add_circle(xp, yp, 3.3 * layer.scale);
						}
					}
				}
			}
		}
		Topology::Frame => {
			let (w, h) = doc.frame_aspect.dimensions();
			let base_margin = w.min(h) * 0.13;
			let hx = (w * 0.5 - base_margin + layer.radius).clamp(60.0, w * 0.48);
			let hy = (h * 0.5 - base_margin + layer.radius).clamp(60.0, h * 0.48);
			let nx = layer.divisions.clamp(3, 32);
			let ny = ((f64::from(nx) * (hy / hx)).round() as u32).clamp(3, 32);

			add_scallop_edge(
				&mut p,
				Vec2::new(-hx, -hy),
				Vec2::new(hx, -hy),
				Vec2::new(0.0, -1.0),
				nx,
				amp,
				n_picots,
				layer.scale,
			);
			add_scallop_edge(
				&mut p,
				Vec2::new(hx, -hy),
				Vec2::new(hx, hy),
				Vec2::new(1.0, 0.0),
				ny,
				amp,
				n_picots,
				layer.scale,
			);
			add_scallop_edge(
				&mut p,
				Vec2::new(hx, hy),
				Vec2::new(-hx, hy),
				Vec2::new(0.0, 1.0),
				nx,
				amp,
				n_picots,
				layer.scale,
			);
			add_scallop_edge(
				&mut p,
				Vec2::new(-hx, hy),
				Vec2::new(-hx, -hy),
				Vec2::new(-1.0, 0.0),
				ny,
				amp,
				n_picots,
				layer.scale,
			);
		}
	}
	p
}

#[allow(clippy::too_many_arguments)]
fn add_scallop_edge(p: &mut BezierPath, a: Vec2, b: Vec2, normal: Vec2, segs: u32, amp: f64, picots: u32, scale: f64) {
	p.move_to(a.x, a.y);
	for i in 0..segs {
		let t0 = f64::from(i) / f64::from(segs);
		let t1 = f64::from(i + 1) / f64::from(segs);
		let p0 = a.lerp(b, t0);
		let p3 = a.lerp(b, t1);
		let m1 = p0.lerp(p3, 0.30);
		let m2 = p0.lerp(p3, 0.70);
		p.cubic_to(
			m1.x + normal.x * amp * 1.3,
			m1.y + normal.y * amp * 1.3,
			m2.x + normal.x * amp * 1.3,
			m2.y + normal.y * amp * 1.3,
			p3.x,
			p3.y,
		);
	}
	for i in 0..segs {
		let t0 = f64::from(i) / f64::from(segs);
		let t1 = f64::from(i + 1) / f64::from(segs);
		let p0 = a.lerp(b, t0);
		let p3 = a.lerp(b, t1);
		for m in 0..picots {
			let u = (f64::from(m) + 1.0) / (f64::from(picots) + 1.0);
			let base = p0.lerp(p3, u);
			let arch = (u * PI).sin();
			let dist = amp * arch + 4.4 * scale;
			p.add_circle(base.x + normal.x * dist, base.y + normal.y * dist, 3.0 * scale);
		}
	}
}

fn synthesize_reseau_mesh(doc: &LaceDocument, layer: &LaceLayer, rings_param: u32, openness: f64, ribbon_periods: u32) -> BezierPath {
	let mut p = BezierPath::new();
	let band = 48.0 * layer.scale * openness.clamp(0.4, 1.6);
	let rows = rings_param.clamp(2, 8);

	match doc.topology {
		Topology::Doily => {
			let n = layer.divisions.clamp(8, 64);
			let r_mid = layer.radius.abs().max(45.0);
			let r_in = (r_mid - band * 0.5).max(16.0);
			let dr = band / f64::from(rows);
			let step = TAU / f64::from(n);

			for row in 0..rows {
				let r0 = r_in + f64::from(row) * dr;
				let r1 = r0 + dr;
				let shift0 = if row % 2 == 1 { step * 0.5 } else { 0.0 };
				let shift1 = if (row + 1) % 2 == 1 { step * 0.5 } else { 0.0 };
				for i in 0..n {
					let a = shift0 + f64::from(i) * step;
					let b_left = shift1 + f64::from(i) * step - (if row % 2 == 0 { step * 0.5 } else { -step * 0.5 });
					let b_right = b_left + step;
					let pa = Vec2::new(r0 * a.sin(), -r0 * a.cos());
					let pl = Vec2::new(r1 * b_left.sin(), -r1 * b_left.cos());
					let pr = Vec2::new(r1 * b_right.sin(), -r1 * b_right.cos());
					p.move_to(pl.x, pl.y);
					p.line_to(pa.x, pa.y);
					p.line_to(pr.x, pr.y);
					p.add_circle(pa.x, pa.y, 1.9 * layer.scale);
				}
			}
		}
		Topology::Ribbon => {
			let cols_per_period = (layer.divisions.clamp(1, 12) * 4).clamp(4, 24);
			let dx = RIBBON_PERIOD_WIDTH / f64::from(cols_per_period);
			let dy = (band * 2.0) / f64::from(rows);
			let y_top = layer.radius - band;
			let (p_start, p_end) = match doc.ribbon_mode {
				RibbonMode::SeamlessTile => (-1_i32, ribbon_periods.clamp(1, 16).cast_signed()),
				RibbonMode::CappedDivider => (0_i32, doc.ribbon_span_periods.clamp(2, 10).cast_signed() - 1),
			};

			for per in p_start..=p_end {
				let bx = f64::from(per) * RIBBON_PERIOD_WIDTH;
				for row in 0..rows {
					let y0 = y_top + f64::from(row) * dy;
					let y1 = y0 + dy;
					let off0 = if row % 2 == 1 { dx * 0.5 } else { 0.0 };
					for c in 0..cols_per_period {
						let x = bx + off0 + f64::from(c) * dx;
						p.move_to(x - dx * 0.5, y1);
						p.line_to(x, y0);
						p.line_to(x + dx * 0.5, y1);
						p.add_circle(x, y0, 1.7 * layer.scale);
					}
				}
			}
		}
		Topology::Frame => {
			let (w, h) = doc.frame_aspect.dimensions();
			let base_margin = w.min(h) * 0.13;
			let hx = (w * 0.5 - base_margin + layer.radius).clamp(60.0, w * 0.48);
			let hy = (h * 0.5 - base_margin + layer.radius).clamp(60.0, h * 0.48);
			let half_band = band * 0.35;
			for &delta in &[-half_band, half_band] {
				let rx = hx + delta;
				let ry = hy + delta;
				p.move_to(-rx, -ry);
				p.line_to(rx, -ry);
				p.line_to(rx, ry);
				p.line_to(-rx, ry);
				p.close();
			}
		}
	}
	p
}

#[allow(clippy::too_many_arguments, clippy::many_single_char_names)]
fn synthesize_guilloche(
	doc: &LaceDocument,
	layer: &LaceLayer,
	kind: GuillocheKind,
	lobes: u32,
	modulation: f64,
	harmonic: u32,
	ribbon_periods: u32,
) -> BezierPath {
	let mut p = BezierPath::new();
	let k = f64::from(lobes.clamp(2, 48));
	let h = f64::from(harmonic.clamp(1, 16));
	let m = modulation.clamp(0.05, 1.2) * layer.scale;
	let phase = layer.phase_deg.to_radians();

	match doc.topology {
		Topology::Doily => {
			let r_base = layer.radius.abs().max(28.0);
			let samples = (lobes.clamp(6, 48) as usize * 16).clamp(128, 512);
			match kind {
				GuillocheKind::Rhodonea => {
					let mut pts = Vec::with_capacity(samples);
					for i in 0..samples {
						let t = (i as f64) * TAU / (samples as f64);
						let rad = r_base * (1.0 + m * 0.55 * (k * (t - phase)).cos() + m * 0.18 * (k * h * (t - phase)).cos());
						pts.push(Vec2::new(rad * t.sin(), -rad * t.cos()));
					}
					p.append(&BezierPath::from_smooth_closed(&pts));
				}
				GuillocheKind::Hypotrochoid => {
					let mut pts = Vec::with_capacity(samples);
					let r_roll = r_base / (k + 1.0);
					let d = r_roll * (1.0 + m * 2.4 * h * 0.35);
					for i in 0..samples {
						let t = phase + (i as f64) * TAU / (samples as f64);
						let x = (r_base - r_roll) * t.cos() + d * ((k) * t).cos();
						let y = (r_base - r_roll) * t.sin() - d * ((k) * t).sin();
						pts.push(Vec2::new(x, y));
					}
					p.append(&BezierPath::from_smooth_closed(&pts));
				}
				GuillocheKind::WaveBraid => {
					let strands = harmonic.clamp(2, 4);
					for s in 0..strands {
						let sp = phase + f64::from(s) * TAU / f64::from(strands);
						let mut pts = Vec::with_capacity(samples);
						for i in 0..samples {
							let t = (i as f64) * TAU / (samples as f64);
							let rad = r_base + 22.0 * m * (k * t + sp).sin();
							pts.push(Vec2::new(rad * t.sin(), -rad * t.cos()));
						}
						p.append(&BezierPath::from_smooth_closed(&pts));
					}
				}
			}
		}
		Topology::Ribbon => {
			let freq = f64::from(lobes.clamp(1, 16));
			let strands = match kind {
				GuillocheKind::WaveBraid => harmonic.clamp(2, 4),
				_ => 2,
			};
			let (x_min, x_max) = match doc.ribbon_mode {
				RibbonMode::SeamlessTile => (
					-RIBBON_PERIOD_WIDTH,
					RIBBON_PERIOD_WIDTH * f64::from(ribbon_periods.clamp(1, 16) + 1),
				),
				RibbonMode::CappedDivider => (0.0, f64::from(doc.ribbon_span_periods.clamp(2, 10)) * RIBBON_PERIOD_WIDTH),
			};
			let signs: &[f64] = if matches!(layer.frieze, FriezeSymmetry::Jump | FriezeSymmetry::SpinningSidle) && layer.radius.abs() > 1e-2
			{
				&[1.0, -1.0]
			} else {
				&[1.0]
			};
			let steps = (((x_max - x_min) / RIBBON_PERIOD_WIDTH) * 48.0).round() as usize;
			for &sgn in signs {
				let y_center = layer.radius * sgn;
				for s in 0..strands {
					let sp = phase + f64::from(s) * TAU / f64::from(strands);
					let mut pts = Vec::with_capacity(steps + 1);
					for i in 0..=steps {
						let u = (i as f64) / (steps as f64);
						let x = x_min + u * (x_max - x_min);
						let ang = (x / RIBBON_PERIOD_WIDTH) * TAU * freq + sp;
						let dx_loop = if kind == GuillocheKind::Hypotrochoid {
							12.0 * m * (ang * 2.0).cos()
						} else {
							0.0
						};
						let y = y_center + 26.0 * m * ang.sin();
						pts.push(Vec2::new(x + dx_loop, y));
					}
					p.append(&BezierPath::from_smooth_open(&pts));
				}
			}
		}
		Topology::Frame => {
			let (w, h_box) = doc.frame_aspect.dimensions();
			let base_margin = w.min(h_box) * 0.13;
			let hx = (w * 0.5 - base_margin + layer.radius).clamp(60.0, w * 0.48);
			let hy = (h_box * 0.5 - base_margin + layer.radius).clamp(60.0, h_box * 0.48);
			let strands = harmonic.clamp(2, 3);
			let waves = f64::from(layer.divisions.clamp(4, 24) * 2);
			for s in 0..strands {
				let sp = f64::from(s) * PI;
				add_wave_segment(
					&mut p,
					Vec2::new(-hx, -hy),
					Vec2::new(hx, -hy),
					Vec2::new(0.0, -1.0),
					waves,
					14.0 * m,
					sp,
				);
				add_wave_segment(
					&mut p,
					Vec2::new(hx, -hy),
					Vec2::new(hx, hy),
					Vec2::new(1.0, 0.0),
					waves,
					14.0 * m,
					sp,
				);
				add_wave_segment(
					&mut p,
					Vec2::new(hx, hy),
					Vec2::new(-hx, hy),
					Vec2::new(0.0, 1.0),
					waves,
					14.0 * m,
					sp,
				);
				add_wave_segment(
					&mut p,
					Vec2::new(-hx, hy),
					Vec2::new(-hx, -hy),
					Vec2::new(-1.0, 0.0),
					waves,
					14.0 * m,
					sp,
				);
			}
		}
	}
	p
}

fn add_wave_segment(p: &mut BezierPath, a: Vec2, b: Vec2, normal: Vec2, waves: f64, amp: f64, phase: f64) {
	let steps = (waves as usize * 8).clamp(32, 192);
	let mut pts = Vec::with_capacity(steps + 1);
	for i in 0..=steps {
		let u = (i as f64) / (steps as f64);
		let base = a.lerp(b, u);
		let off = amp * (u * TAU * waves + phase).sin();
		pts.push(Vec2::new(base.x + normal.x * off, base.y + normal.y * off));
	}
	p.append(&BezierPath::from_smooth_open(&pts));
}

/// Renders `UNArtDesign`'s non-destructive fundamental-unit guide (`1単位` bracket + small layer badge number).
/// Never alters thread color and is strictly omitted from all exports and `@media print`.
fn render_unit_guide_overlay(doc: &LaceDocument, layer: &LaceLayer, index_1based: usize, vb: [f64; 4]) -> String {
	let mut out = String::with_capacity(512);
	out.push_str("<g class=\"lace-unit-guide\" aria-hidden=\"true\">");

	match doc.topology {
		Topology::Doily => {
			let n = layer.divisions.clamp(1, 96);
			let step = TAU / f64::from(n);
			let a0 = layer.phase_deg.to_radians() - step * 0.5;
			let a1 = a0 + step;
			let r = layer.radius.abs().clamp(45.0, 445.0);
			let r_in = (r - 36.0).max(16.0);
			let r_out = (r + 36.0).min(475.0);

			for &ang in &[a0, a1] {
				let (s, c) = ang.sin_cos();
				let _ = write!(
					out,
					"<line x1=\"{:.1}\" y1=\"{:.1}\" x2=\"{:.1}\" y2=\"{:.1}\" class=\"guide-stroke\"/>",
					r_in * s,
					-r_in * c,
					r_out * s,
					-r_out * c
				);
			}
			let mut arc = BezierPath::new();
			// Convert screen angle (0 at top = -PI/2)
			arc.add_arc(0.0, 0.0, r_out, a0 - FRAC_PI_2, a1 - FRAC_PI_2, true);
			let _ = write!(out, "<path d=\"{}\" class=\"guide-arc\"/>", arc.to_svg_d(1));

			let mid = f64::midpoint(a0, a1);
			let bx = (r_out + 18.0) * mid.sin();
			let by = -(r_out + 18.0) * mid.cos();
			write_guide_badge(&mut out, bx, by, index_1based);
		}
		Topology::Ribbon => {
			// Bracket exact 1-period boundaries [0, P]
			let y = layer.radius.clamp(-125.0, 125.0);
			let y_top = (y - 42.0).max(vb[1] + 10.0);
			let y_bot = (y + 42.0).min(vb[1] + vb[3] - 10.0);
			let p = RIBBON_PERIOD_WIDTH;
			let _ = write!(
				out,
				"<path d=\"M 10 {y_top:.1} L 0 {y_top:.1} L 0 {y_bot:.1} L 10 {y_bot:.1} M {:.1} {y_top:.1} L {p:.1} {y_top:.1} L {p:.1} {y_bot:.1} L {:.1} {y_bot:.1}\" class=\"guide-bracket\"/>",
				p - 10.0,
				p - 10.0
			);
			write_guide_badge(&mut out, 18.0, y_top + 14.0, index_1based);
		}
		Topology::Frame => {
			let (w, h) = doc.frame_aspect.dimensions();
			let base_margin = w.min(h) * 0.13;
			let hx = (w * 0.5 - base_margin + layer.radius).clamp(60.0, w * 0.48);
			let hy = (h * 0.5 - base_margin + layer.radius).clamp(60.0, h * 0.48);
			let nx = layer.divisions.clamp(2, 32);
			let seg = (2.0 * hx) / f64::from(nx);
			// Mark top-left corner seam + 1 edge repeat unit + inner safe content margin
			let _ = write!(
				out,
				"<path d=\"M {:.1} {:.1} L {:.1} {:.1} M {:.1} {:.1} L {:.1} {:.1}\" class=\"guide-bracket\"/>",
				-hx,
				-hy - 18.0,
				-hx,
				-hy + 18.0,
				-hx + seg,
				-hy - 18.0,
				-hx + seg,
				-hy + 18.0
			);
			let inset_w = w * (1.0 - 2.0 * doc.frame_inset);
			let inset_h = h * (1.0 - 2.0 * doc.frame_inset);
			let _ = write!(
				out,
				"<rect x=\"{:.1}\" y=\"{:.1}\" width=\"{:.1}\" height=\"{:.1}\" class=\"guide-safe-box\"/>",
				-inset_w * 0.5,
				-inset_h * 0.5,
				inset_w,
				inset_h
			);
			write_guide_badge(&mut out, -hx + seg * 0.5, -hy - 22.0, index_1based);
		}
	}

	out.push_str("</g>");
	out
}

fn write_guide_badge(out: &mut String, cx: f64, cy: f64, num: usize) {
	let _ = write!(
		out,
		"<g transform=\"translate({cx:.1},{cy:.1})\"><circle r=\"11\" class=\"guide-badge-bg\"/><text y=\"3.8\" text-anchor=\"middle\" class=\"guide-badge-text\">{num}</text></g>"
	);
}

#[must_use]
pub fn xml_escape(raw: &str) -> String {
	let mut out = String::with_capacity(raw.len());
	for ch in raw.chars() {
		match ch {
			'&' => out.push_str("&amp;"),
			'<' => out.push_str("&lt;"),
			'>' => out.push_str("&gt;"),
			'"' => out.push_str("&quot;"),
			'\'' => out.push_str("&apos;"),
			_ => out.push(ch),
		}
	}
	out
}
