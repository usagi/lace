//! Core library for **U.N. Lace Design Studio** (`usagi/lace` `2.2.0`).
//!
//! Pure-safe-Rust 2D Bézier lace geometry, `ttf-parser` font glyph outlining, 4 motif engines,
//! 3 layout topologies (`Doily`, `Ribbon`, `Frame`), and `#v=2&...` recipe serialization.

pub mod emblem;
pub mod font;
pub mod model;
pub mod path;
pub mod render;
pub mod theme;
pub mod unitypackage;
pub mod vroidcustomitem;

pub use crate::{
	emblem::EmblemKind,
	font::{FONT_CINZEL_DECORATIVE, FONT_ELSIE_SWASH, FONT_PARISIENNE, FontRegistry, GlyphExtract},
	model::{
		DOILY_CANVAS_SIZE, FrameAspect, FriezeSymmetry, GENERATOR_VERSION, GuillocheKind, LaceDocument, LaceLayer, LayerStyle,
		MotifOrientation, MotifSpec, PresetSummary, RECIPE_SCHEMA_VERSION, RIBBON_HEIGHT, RIBBON_PERIOD_WIDTH, RibbonMode, TattingKind,
		Topology, builtin_preset_summaries, preset_by_id, sanitize_hex_color,
	},
	path::{Affine2, BBox, BezierPath, PathCmd, Vec2},
	render::{
		ExportSvgOptions, MAX_TOTAL_RENDER_COMMANDS, MissingAssetNotice, StageRender, SvgColorMode, build_web_snippet, compute_view_box,
		fundamental_ribbon_periods, render_export_svg, render_layer_swatch_svg, render_stage, xml_escape,
	},
	theme::{ResolvedAppearance, Tone, generate_unuit_theme_css, resolve_daily_appearance},
	unitypackage::{UnityMaterialPreset, UnityPackageOptions, build_unity_package, generate_relief_maps},
	vroidcustomitem::{
		VroidClothingSlot, VroidCustomItemOptions, VroidPlacementPreset, build_vroid_custom_item, render_vroid_uv_preview_rgba,
	},
};

#[cfg(test)]
mod tests {
	use std::path::PathBuf;

	use super::*;

	fn load_bundled_fonts() -> FontRegistry {
		let fonts_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../site/fonts");
		let mut reg = FontRegistry::new();
		for (id, name, file) in [
			(FONT_ELSIE_SWASH, "Elsie Swash Caps", "ElsieSwashCaps-Regular.ttf"),
			(FONT_PARISIENNE, "Parisienne", "Parisienne-Regular.ttf"),
			(FONT_CINZEL_DECORATIVE, "Cinzel Decorative", "CinzelDecorative-Regular.ttf"),
		] {
			let bytes = std::fs::read(fonts_dir.join(file)).expect("bundled OFL font file must exist");
			reg.register_font(id, name, false, bytes).expect("bundled OFL font must parse");
		}
		reg
	}

	#[test]
	fn bezier_path_parser_handles_arcs_and_rejects_script_markup() {
		let p = BezierPath::parse_svg_d("M 0 0 L 20 0 A 10 10 0 0 1 40 0 Q 30 20 0 20 Z").expect("valid SVG path with arc");
		let b = p.bounds().expect("non-empty bounds");
		assert!(b.width() >= 39.9 && b.height() >= 19.9);

		// Extracting d="..." from a single <path> tag strips all attributes/events
		let from_tag =
			BezierPath::parse_svg_d("<path onclick=\"evil()\" d=\"M0,0 C10,20 30,20 40,0 Z\" fill=\"red\"/>").expect("extracts d safely");
		let svg_d = from_tag.to_svg_d(2);
		assert!(!svg_d.contains("onclick"));
		assert!(svg_d.starts_with("M0 0 C10 20 30 20 40 0 Z"));

		// Arbitrary HTML/script without d="..." is rejected
		assert!(BezierPath::parse_svg_d("<svg><script>alert(1)</script></svg>").is_err());
	}

	#[test]
	fn bundled_ofl_fonts_extract_pure_bezier_paths_and_missing_local_font_never_silently_substitutes() {
		let fonts = load_bundled_fonts();
		for fid in [FONT_ELSIE_SWASH, FONT_PARISIENNE, FONT_CINZEL_DECORATIVE] {
			match fonts.extract_text_outlines(fid, "Qa&") {
				GlyphExtract::Outlines(p) => {
					assert!(!p.is_empty());
					let d = p.to_svg_d(2);
					assert!(d.contains('M') && (d.contains('Q') || d.contains('C')));
				}
				other => panic!("expected outlines for {fid}, got {other:?}"),
			}
		}

		// Missing local font must explicitly report MissingFont instead of silently picking another font
		let mut doc = preset_by_id("the-first-2014").unwrap();
		doc.layers[0].motif = MotifSpec::Typography {
			font_id: "local:user-private-font".to_string(),
			text: "兎".to_string(),
		};
		let stage = render_stage(&doc, &fonts, Some(1), true, false);
		assert_eq!(stage.missing_assets.len(), 1);
		assert_eq!(stage.missing_assets[0].kind, "missing-font");
	}

	#[test]
	fn all_presets_and_topologies_render_self_contained_text_free_svgs() {
		let fonts = load_bundled_fonts();
		for summary in builtin_preset_summaries() {
			let doc = preset_by_id(summary.id).expect("preset must exist");
			let svg = render_export_svg(&doc, &fonts, &ExportSvgOptions::default());
			assert!(svg.starts_with("<svg xmlns=\"http://www.w3.org/2000/svg\""));
			assert!(svg.contains("<path d=\""));
			assert!(
				!svg.contains("<text"),
				"exported artwork SVG must never emit font-dependent <text> elements"
			);
			assert!(!svg.contains("<script"), "exported SVG must contain zero scripts");
			assert!(!svg.contains("lace-unit-guide"), "exported SVG must contain zero editor overlays");
		}
	}

	#[test]
	fn export_output_is_invariant_under_selection_and_only_changes_background_when_explicit() {
		let fonts = load_bundled_fonts();
		let doc = preset_by_id("royal-swash-doily").unwrap();

		// Stage render with layer 1 vs layer 4 selected vs no guide must never alter exported transparent SVG
		let _stage_a = render_stage(&doc, &fonts, Some(1), true, false);
		let _stage_b = render_stage(&doc, &fonts, Some(4), false, false);

		let svg_transparent = render_export_svg(&doc, &fonts, &ExportSvgOptions::default());
		assert!(!svg_transparent.contains("<rect "), "default export must be strictly transparent");

		let svg_with_bg = render_export_svg(
			&doc,
			&fonts,
			&ExportSvgOptions {
				background_hex: Some("#101829".to_string()),
				..ExportSvgOptions::default()
			},
		);
		assert!(svg_with_bg.contains("<rect x=\"-500.00\" y=\"-500.00\" width=\"1000.00\" height=\"1000.00\" fill=\"#101829\"/>"));
	}

	#[test]
	fn ribbon_seamless_tile_wraps_across_period_boundaries_and_locked_layers_survive_randomize() {
		let fonts = load_bundled_fonts();
		let mut doc = preset_by_id("rabbit-moon-cuff").unwrap();
		doc.layers[0].locked = true;
		let locked_snapshot = doc.layers[0].clone();

		doc.randomize_unlocked(20_261_221);
		assert_eq!(
			doc.layers[0], locked_snapshot,
			"pinned/locked layer must stay untouched during randomize"
		);

		let svg_1p = render_export_svg(&doc, &fonts, &ExportSvgOptions::default());
		assert!(svg_1p.contains("viewBox=\"0.00 -160.00 256.00 320.00\""));

		let svg_3p = render_export_svg(
			&doc,
			&fonts,
			&ExportSvgOptions {
				ribbon_three_periods: true,
				..ExportSvgOptions::default()
			},
		);
		assert!(svg_3p.contains("viewBox=\"0.00 -160.00 768.00 320.00\""));
	}

	#[test]
	fn url_recipe_round_trips_and_strips_local_font_identifiers_and_file_hints() {
		let mut doc = preset_by_id("guilloche-gold-crest").unwrap();
		doc.layers.push(LaceLayer {
			id: 98,
			name: "Local Font A Layer".to_string(),
			visible: true,
			locked: false,
			motif: MotifSpec::Typography {
				font_id: "local:MyPrivateFontA.ttf".to_string(),
				text: "R".to_string(),
			},
			divisions: 8,
			mirror: false,
			frieze: FriezeSymmetry::Hop,
			orientation: MotifOrientation::KeepChirality,
			radius: 180.0,
			tangential_shift: 0.0,
			phase_deg: 0.0,
			local_rotate_deg: 0.0,
			scale: 1.0,
			aspect: 1.0,
			skew_x_deg: 0.0,
			style: LayerStyle::Filled,
			stroke_width: 1.5,
			color: "#FFFFFF".to_string(),
			opacity: 1.0,
		});
		doc.layers.push(LaceLayer {
			id: 99,
			name: "Local Font B Layer".to_string(),
			visible: true,
			locked: false,
			motif: MotifSpec::Typography {
				font_id: "local:SecondSecretFontB.otf".to_string(),
				text: "S".to_string(),
			},
			divisions: 8,
			mirror: false,
			frieze: FriezeSymmetry::Hop,
			orientation: MotifOrientation::KeepChirality,
			radius: 240.0,
			tangential_shift: 0.0,
			phase_deg: 0.0,
			local_rotate_deg: 0.0,
			scale: 1.0,
			aspect: 1.0,
			skew_x_deg: 0.0,
			style: LayerStyle::Filled,
			stroke_width: 1.5,
			color: "#FFFFFF".to_string(),
			opacity: 1.0,
		});

		let hash = doc.encode_url_fragment().expect("encode URL fragment");
		assert!(hash.starts_with("v=2&r="));
		let decoded = LaceDocument::decode_url_fragment(&hash).expect("decode URL fragment");
		let debug_str = format!("{decoded:?}");
		assert!(
			!debug_str.contains("MyPrivateFontA") && !debug_str.contains("SecondSecretFontB"),
			"private font filenames must never leak into URL recipe"
		);
		let len = decoded.layers.len();
		match &decoded.layers[len - 2].motif {
			MotifSpec::Typography { font_id, .. } => assert_eq!(font_id, "local:awaiting-1"),
			other => panic!("unexpected motif: {other:?}"),
		}
		match &decoded.layers[len - 1].motif {
			MotifSpec::Typography { font_id, .. } => assert_eq!(font_id, "local:awaiting-2"),
			other => panic!("unexpected motif: {other:?}"),
		}
	}

	#[test]
	fn recipe_json_export_and_legacy_import_never_collide_with_preloaded_session_local_fonts() {
		let mut fonts = load_bundled_fonts();
		// Recipient session already has a different font registered at `local:user-1` (Elsie)
		let elsie_bytes =
			std::fs::read(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../site/fonts/ElsieSwashCaps-Regular.ttf")).unwrap();
		fonts
			.register_font("local:user-1", "Elsie Local", true, elsie_bytes)
			.expect("register local:user-1");

		// Sender saves a recipe where Layer 1 used `local:user-1` (Parisienne) and Layer 2 used `local:user-2` (Cinzel)
		let mut sender_doc = preset_by_id("the-first-2014").unwrap();
		sender_doc.layers[0].motif = MotifSpec::Typography {
			font_id: "local:user-1".to_string(),
			text: "a".to_string(),
		};
		sender_doc.layers[1].motif = MotifSpec::Typography {
			font_id: "local:user-2".to_string(),
			text: "Q".to_string(),
		};

		// 1. New exported JSON must already anonymize `local:user-1/2` -> `local:awaiting-1/2`
		let exported_json = sender_doc.encode_recipe_json().expect("encode recipe JSON");
		assert!(!exported_json.contains("local:user-1") && !exported_json.contains("local:user-2"));
		let imported = LaceDocument::decode_recipe_json(&exported_json).expect("decode exported recipe JSON");
		let stage = render_stage(&imported, &fonts, Some(1), false, false);
		assert_eq!(
			stage.missing_assets.len(),
			2,
			"both local-font layers must await explicit reassignment even when local:user-1 is pre-registered"
		);

		// 2. Legacy raw JSON that still contains literal `local:user-1` and `local:user-2` must ALSO normalize on import
		let legacy_raw_json = serde_json::to_string(&sender_doc).unwrap();
		assert!(legacy_raw_json.contains("local:user-1"));
		let imported_legacy = LaceDocument::decode_recipe_json(&legacy_raw_json).expect("decode legacy recipe JSON");
		let stage_legacy = render_stage(&imported_legacy, &fonts, Some(1), false, false);
		assert_eq!(
			stage_legacy.missing_assets.len(),
			2,
			"legacy JSON with local:user-1 must never silently bind to recipient's pre-loaded local:user-1"
		);
	}

	#[test]
	fn site_license_and_cargo_lock_parity() {
		let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
		let root_lic = std::fs::read_to_string(root.join("LICENSE")).unwrap().replace("\r\n", "\n");
		let site_lic = std::fs::read_to_string(root.join("site/LICENSE")).unwrap().replace("\r\n", "\n");
		assert_eq!(root_lic, site_lic, "site/LICENSE must match root LICENSE");

		let notices_txt = std::fs::read_to_string(root.join("site/THIRD_PARTY_NOTICES.txt"))
			.unwrap()
			.replace("\r\n", "\n");
		let pkg_lic = std::fs::read_to_string(root.join("site/pkg/LICENSE"))
			.unwrap()
			.replace("\r\n", "\n");
		assert_eq!(notices_txt, pkg_lic, "site/pkg/LICENSE must match site/THIRD_PARTY_NOTICES.txt");

		let licenses_html = std::fs::read_to_string(root.join("site/licenses.html"))
			.unwrap()
			.replace("\r\n", "\n");
		let index_html = std::fs::read_to_string(root.join("site/index.html")).unwrap();
		assert!(index_html.contains("./licenses.html") && index_html.contains("./LICENSE") && index_html.contains("./unuit-theme.css"));

		let actual_theme_css = std::fs::read_to_string(root.join("site/unuit-theme.css"))
			.unwrap()
			.replace("\r\n", "\n");
		assert_eq!(
			actual_theme_css,
			generate_unuit_theme_css(),
			"site/unuit-theme.css must match generated unuit theme tokens"
		);

		let gate_cfg = std::fs::read_to_string(root.join("unpm-gate.json")).unwrap();
		assert!(
			gate_cfg.contains("\"lace-wasm\"") && gate_cfg.contains("\"wasm32-unknown-unknown\""),
			"unpm-gate.json must prune notices for lace-wasm / wasm32-unknown-unknown"
		);

		for needle in ["unuit 2.0.0", "ttf-parser 0.25.1", "wasm-bindgen 0.2.131", "wgpu 31.0.1"] {
			assert!(
				notices_txt.contains(needle),
				"WASM runtime dependency `{needle}` missing from site/THIRD_PARTY_NOTICES.txt"
			);
			assert!(
				licenses_html.contains(needle),
				"WASM runtime dependency `{needle}` missing from site/licenses.html"
			);
		}

		for ofl_file in ["ElsieSwashCaps-OFL.txt", "Parisienne-OFL.txt", "CinzelDecorative-OFL.txt"] {
			let ofl_text = std::fs::read_to_string(root.join("site/fonts").join(ofl_file))
				.unwrap()
				.replace("\r\n", "\n");
			assert!(
				notices_txt.contains(ofl_text.trim()),
				"Bundled font license `{ofl_file}` must appear verbatim in site/THIRD_PARTY_NOTICES.txt"
			);
		}

		// Both Rust 1.100.1 stdlib Unicode (1991-2024) and unicode-ident 1.0.27 LICENSE-UNICODE (1991-2023) must be preserved verbatim
		for doc_body in [&notices_txt, &licenses_html] {
			assert!(
				doc_body.contains("Copyright © 1991-2024 Unicode, Inc."),
				"Rust 1.100.1 stdlib Unicode 1991-2024 notice must be present"
			);
			assert!(
				doc_body.contains("Copyright © 1991-2023 Unicode, Inc."),
				"unicode-ident 1.0.27 verbatim LICENSE-UNICODE (1991-2023) notice must be present"
			);
		}
	}

	#[test]
	fn extract_d_attribute_ignores_id_and_data_d_attributes() {
		let with_id = BezierPath::parse_svg_d(r#"<path id="x" d="M 0 0 L 10 0 L 5 10 Z"/>"#).expect("must ignore id=");
		let b1 = with_id.bounds().expect("bounds");
		assert!((b1.width() - 10.0).abs() < 1e-6 && (b1.height() - 10.0).abs() < 1e-6);

		let with_data_d = BezierPath::parse_svg_d(r#"<path data-d="bad" d = 'M 0 0 L 20 0 L 10 15 Z'/>"#).expect("must ignore data-d=");
		let b2 = with_data_d.bounds().expect("bounds");
		assert!((b2.width() - 20.0).abs() < 1e-6 && (b2.height() - 15.0).abs() < 1e-6);
	}

	#[test]
	fn recipe_json_and_url_reject_newer_schema_versions() {
		let doc = preset_by_id("royal-swash-doily").unwrap();
		let mut val: serde_json::Value = serde_json::from_str(&doc.encode_recipe_json().unwrap()).unwrap();
		val["version"] = serde_json::json!(3);
		let v3_json = serde_json::to_string(&val).unwrap();
		let err = LaceDocument::decode_recipe_json(&v3_json).expect_err("v3 JSON must be rejected");
		assert!(err.contains("v3") && err.contains("newer"), "unexpected error: {err}");

		let err_url = LaceDocument::decode_url_fragment("#v=3&r=abc").expect_err("v3 URL must be rejected");
		assert!(err_url.contains("v3") && err_url.contains("newer"), "unexpected error: {err_url}");
	}

	#[test]
	fn odd_division_ribbon_doubles_period_and_wide_uv_export_fills_edge_to_edge() {
		let fonts = load_bundled_fonts();
		let mut doc = preset_by_id("rabbit-moon-cuff").unwrap();
		doc.topology = Topology::Ribbon;
		doc.ribbon_mode = RibbonMode::SeamlessTile;
		for l in &mut doc.layers {
			l.visible = false;
		}
		let first = &mut doc.layers[0];
		first.visible = true;
		first.divisions = 1; // odd!
		first.frieze = FriezeSymmetry::Glide;
		first.motif = MotifSpec::Emblem {
			primary: EmblemKind::RabbitUpright,
			alternate: Some(EmblemKind::MoonPhase),
		};

		assert_eq!(fundamental_ribbon_periods(&doc), 2);
		let (vb, _) = compute_view_box(&doc, false);
		assert!(
			(vb[2] - 512.0).abs() < 1e-6,
			"odd glide/alternating ribbon must span 512 units, got {}",
			vb[2]
		);

		// Wide UV export on a normal 1-period ribbon fills exact integer period count with preserveAspectRatio="none"
		let mut simple = preset_by_id("rabbit-moon-cuff").unwrap();
		simple.topology = Topology::Ribbon;
		simple.ribbon_mode = RibbonMode::SeamlessTile;
		for l in &mut simple.layers {
			l.divisions = 2;
		}
		assert_eq!(fundamental_ribbon_periods(&simple), 1);

		let svg_2048x512 = render_export_svg(
			&simple,
			&fonts,
			&ExportSvgOptions {
				pixel_size: Some((2048, 512)),
				..ExportSvgOptions::default()
			},
		);
		assert!(
			svg_2048x512.contains(r#"viewBox="0.00 -160.00 1280.00 320.00" preserveAspectRatio="none""#),
			"2048x512 must emit 5 periods (1280.00) with preserveAspectRatio=none"
		);

		let svg_2048x256 = render_export_svg(
			&simple,
			&fonts,
			&ExportSvgOptions {
				pixel_size: Some((2048, 256)),
				..ExportSvgOptions::default()
			},
		);
		assert!(
			svg_2048x256.contains(r#"viewBox="0.00 -160.00 2560.00 320.00" preserveAspectRatio="none""#),
			"2048x256 must emit 10 periods (2560.00) with preserveAspectRatio=none"
		);
	}

	#[test]
	fn pathological_command_count_triggers_command_limit_notice() {
		let fonts = load_bundled_fonts();
		let mut heavy_d = String::from("M 0 0 ");
		for i in 1..=2000 {
			use std::fmt::Write as _;
			let _ = write!(heavy_d, "L {i} 1 ");
		}
		heavy_d.push('Z');
		let base = LaceLayer {
			id: 1,
			name: "Heavy".to_string(),
			visible: true,
			locked: false,
			motif: MotifSpec::CustomPath {
				path_d: heavy_d,
				source_hint: None,
			},
			divisions: 48,
			mirror: true,
			frieze: FriezeSymmetry::Hop,
			orientation: MotifOrientation::FollowSymmetry,
			radius: 200.0,
			tangential_shift: 0.0,
			phase_deg: 0.0,
			local_rotate_deg: 0.0,
			scale: 1.0,
			aspect: 1.0,
			skew_x_deg: 0.0,
			style: LayerStyle::Stroked,
			stroke_width: 1.0,
			color: "#FFFFFF".to_string(),
			opacity: 1.0,
		};
		let layers: Vec<LaceLayer> = (1..=4)
			.map(|id| {
				let mut l = base.clone();
				l.id = id;
				l.name = format!("Heavy {id}");
				l
			})
			.collect();
		let doc = LaceDocument {
			version: RECIPE_SCHEMA_VERSION,
			title: "Heavy Test".to_string(),
			topology: Topology::Doily,
			ribbon_mode: RibbonMode::SeamlessTile,
			ribbon_span_periods: 4,
			frame_aspect: FrameAspect::Card4x3,
			frame_inset: 0.16,
			seed: None,
			generator_version: None,
			next_layer_id: 5,
			layers,
		};
		let stage = render_stage(&doc, &fonts, None, false, false);
		assert!(stage.total_commands <= MAX_TOTAL_RENDER_COMMANDS);
		assert!(
			stage.missing_assets.iter().any(|m| m.kind == "command-limit"),
			"must report command-limit notice when cap is exceeded"
		);
	}
}
