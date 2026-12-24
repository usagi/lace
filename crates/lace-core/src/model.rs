//! Document, topology, layer, preset, randomizer, and `#v=2&...` recipe codec for U.N. Lace Design Studio.

use serde::{Deserialize, Serialize};

use crate::emblem::EmblemKind;
use crate::font::{FONT_CINZEL_DECORATIVE, FONT_ELSIE_SWASH, FONT_PARISIENNE};

/// Product recipe schema version.
pub const RECIPE_SCHEMA_VERSION: u32 = 2;
/// Deterministic randomizer algorithm version.
pub const GENERATOR_VERSION: u32 = 2;

/// Canonical Doily canvas size (`-500..500` × `-500..500`).
pub const DOILY_CANVAS_SIZE: f64 = 1000.0;
/// Canonical Ribbon single-period width $P$.
pub const RIBBON_PERIOD_WIDTH: f64 = 256.0;
/// Canonical Ribbon height (`-160..160`).
pub const RIBBON_HEIGHT: f64 = 320.0;

/// Overall layout topology of the lace piece.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum Topology {
	/// Circular concentric mandala / doily (`Cn` / `Dn`).
	#[default]
	Doily,
	/// Horizontal repeating lace trim / chapter divider.
	Ribbon,
	/// Rectangular ornamental border with fixed 4-corner medallions and integer-repeated edges.
	Frame,
}

/// Sub-mode for [`Topology::Ribbon`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum RibbonMode {
	/// Exact 1-period seamless tile (`viewBox` width = $P$, neighbor periods wrapped across $x=0$ and $x=P$).
	#[default]
	SeamlessTile,
	/// Self-contained fixed-width horizontal section divider with left/right ornamental finials.
	CappedDivider,
}

/// Frieze symmetry group applied along a [`Topology::Ribbon`] layer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum FriezeSymmetry {
	/// $p1$: direct translation along the band.
	#[default]
	Hop,
	/// $p1m1$: horizontal mirror pairs within each period.
	Sidle,
	/// $p11m$: top-and-bottom vertical reflection across the ribbon centerline.
	Jump,
	/// $p11g$: glide reflection (alternating top/bottom steps — classic vine/braid!).
	Glide,
	/// $p2mm$: full 4-way horizontal + vertical reflection.
	SpinningSidle,
}

/// Aspect ratio preset for [`Topology::Frame`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum FrameAspect {
	/// `1:1` (`1000 × 1000`) square coaster / album frame.
	Square,
	/// `4:3` (`1200 × 900`) classic card frame.
	#[default]
	Card4x3,
	/// `16:9` (`1280 × 720`) stream / presentation frame.
	Wide16x9,
	/// `1 : 1.414` (`900 × 1272`) portrait book / A-series page frame.
	BookPortrait,
}

impl FrameAspect {
	#[must_use]
	pub const fn dimensions(self) -> (f64, f64) {
		match self {
			Self::Square => (1000.0, 1000.0),
			Self::Card4x3 => (1200.0, 900.0),
			Self::Wide16x9 => (1280.0, 720.0),
			Self::BookPortrait => (900.0, 1272.0),
		}
	}
}

/// Controls how motif chirality / orientation behaves under reflection or rotation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum MotifOrientation {
	/// Motif mirrors naturally with `Dn` / frieze reflections (classic kaleidoscope lace).
	#[default]
	FollowSymmetry,
	/// Placement mirrors symmetrically, while the motif itself never flips backwards (ideal for letters & asymmetric rabbits!).
	KeepChirality,
	/// Motif remains vertically upright ($0^\circ$ world rotation) at every placement station.
	KeepUpright,
}

/// Tatting & Bobbin craft sub-generator kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum TattingKind {
	/// Oval tatting ring crowned with outer picot loops & pierced inner eyelet.
	#[default]
	TattingRing,
	/// Continuous scalloped chain arch spanning each angular sector / period with picot pearls.
	ScallopChain,
	/// Delicate hexagonal / diamond tulle netting (`réseau`) with woven knot pearls.
	ReseauMesh,
	/// Broderie Anglaise pierced eyelet flower cluster.
	EyeletFlower,
}

/// Mathematical Guilloché & Rose curve sub-generator kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum GuillocheKind {
	/// Polar rose / rhodonea filigree loop ($r = R(\text{offset} + \cos(k\theta))$).
	#[default]
	Rhodonea,
	/// Rolling-circle hypotrochoid / spirograph filigree.
	Hypotrochoid,
	/// Interlaced phase-shifted harmonic wave braid along the ring, ribbon, or frame.
	WaveBraid,
}

/// Motif generator specification for a single [`LaceLayer`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "engine", rename_all = "kebab-case")]
pub enum MotifSpec {
	Typography {
		font_id: String,
		text: String,
	},
	Tatting {
		kind: TattingKind,
		picots: u32,
		openness: f64,
	},
	Guilloche {
		kind: GuillocheKind,
		lobes: u32,
		modulation: f64,
		harmonic: u32,
	},
	Emblem {
		primary: EmblemKind,
		#[serde(default, skip_serializing_if = "Option::is_none")]
		alternate: Option<EmblemKind>,
	},
	CustomPath {
		path_d: String,
		#[serde(default, skip_serializing_if = "Option::is_none")]
		source_hint: Option<String>,
	},
}

impl Default for MotifSpec {
	fn default() -> Self {
		Self::Typography {
			font_id: FONT_ELSIE_SWASH.to_string(),
			text: "a".to_string(),
		}
	}
}

/// Thread rendering style for a layer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum LayerStyle {
	/// Solid thread silhouette (`fill-rule="evenodd"`).
	#[default]
	Filled,
	/// Hollow stroked thread contour (`fill="none"`).
	Stroked,
	/// Filled silhouette reinforced with outer thread stroke.
	FilledAndStroked,
}

/// Single concentric ring / ribbon track / frame band layer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LaceLayer {
	/// Stable unique ID independent of z-order index.
	pub id: u32,
	pub name: String,
	pub visible: bool,
	/// When locked (pinned), Randomize and partial preset mixes preserve this layer untouched.
	#[serde(default)]
	pub locked: bool,
	pub motif: MotifSpec,
	/// Repetition count ($N$ around Doily; sub-repeats per period $P$ in Ribbon; edge repeats in Frame).
	pub divisions: u32,
	/// Enables `Dn` dihedral reflection in Doily (or mirrors corners/edges in Frame).
	pub mirror: bool,
	/// Frieze symmetry mode used when `document.topology == Topology::Ribbon`.
	#[serde(default)]
	pub frieze: FriezeSymmetry,
	/// Controls whether mirrored placements flip the motif itself.
	#[serde(default)]
	pub orientation: MotifOrientation,
	/// Radial distance in Doily (`0..460`), Y-offset from centerline in Ribbon (`-130..130`), or border inset offset in Frame (`-140..140`).
	pub radius: f64,
	/// Tangential / along-track shift (`lace.js` `shift_x` generalization).
	#[serde(default)]
	pub tangential_shift: f64,
	/// Angular phase offset in degrees (`0..360`).
	#[serde(default)]
	pub phase_deg: f64,
	/// Local motif rotation in degrees (`-180..180`).
	#[serde(default)]
	pub local_rotate_deg: f64,
	/// Uniform motif scale multiplier (`0.10..3.50`).
	pub scale: f64,
	/// Local X/Y aspect ratio multiplier (`0.35..2.80`).
	#[serde(default = "default_one")]
	pub aspect: f64,
	/// Local horizontal shear angle in degrees (`-45..45`).
	#[serde(default)]
	pub skew_x_deg: f64,
	pub style: LayerStyle,
	pub stroke_width: f64,
	/// Thread hex color (`#RRGGBB`).
	pub color: String,
	/// Layer opacity (`0.05..1.0`).
	pub opacity: f64,
}

const fn default_one() -> f64 {
	1.0
}

impl LaceLayer {
	pub fn clamp_valid(&mut self) {
		self.divisions = self.divisions.clamp(1, 96);
		self.radius = self.radius.clamp(-460.0, 460.0);
		self.tangential_shift = self.tangential_shift.clamp(-240.0, 240.0);
		self.phase_deg = self.phase_deg.clamp(-360.0, 360.0);
		self.local_rotate_deg = self.local_rotate_deg.clamp(-180.0, 180.0);
		self.scale = self.scale.clamp(0.08, 4.0);
		self.aspect = self.aspect.clamp(0.30, 3.0);
		self.skew_x_deg = self.skew_x_deg.clamp(-50.0, 50.0);
		self.stroke_width = self.stroke_width.clamp(0.3, 16.0);
		self.opacity = self.opacity.clamp(0.05, 1.0);
		self.color = sanitize_hex_color(&self.color).unwrap_or_else(|| "#FFFFFF".to_string());
		match &mut self.motif {
			MotifSpec::Tatting { picots, openness, .. } => {
				*picots = (*picots).clamp(0, 20);
				*openness = openness.clamp(0.15, 1.8);
			}
			MotifSpec::Guilloche {
				lobes,
				modulation,
				harmonic,
				..
			} => {
				*lobes = (*lobes).clamp(2, 48);
				*modulation = modulation.clamp(0.05, 1.2);
				*harmonic = (*harmonic).clamp(1, 16);
			}
			MotifSpec::Typography { text, .. } => {
				let filtered: String = text.chars().filter(|c| !c.is_control()).take(8).collect();
				*text = if filtered.is_empty() { "a".to_string() } else { filtered };
			}
			MotifSpec::Emblem { .. } | MotifSpec::CustomPath { .. } => {}
		}
	}
}

/// Complete serializable lace artwork model (strictly separated from UI theme and preview backing).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LaceDocument {
	pub version: u32,
	pub title: String,
	pub topology: Topology,
	#[serde(default)]
	pub ribbon_mode: RibbonMode,
	/// Number of periods spanned when `ribbon_mode == RibbonMode::CappedDivider` (`2..=8`).
	#[serde(default = "default_ribbon_span")]
	pub ribbon_span_periods: u32,
	#[serde(default)]
	pub frame_aspect: FrameAspect,
	/// Inner safe content margin ratio for Frame guide (`0.10..0.38`).
	#[serde(default = "default_frame_inset")]
	pub frame_inset: f64,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub seed: Option<u64>,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub generator_version: Option<u32>,
	pub next_layer_id: u32,
	pub layers: Vec<LaceLayer>,
}

const fn default_ribbon_span() -> u32 {
	4
}

const fn default_frame_inset() -> f64 {
	0.16
}

fn validate_recipe_version(version: u32) -> Result<(), String> {
	if version > RECIPE_SCHEMA_VERSION {
		return Err(format!(
			"Recipe version v{version} was created by a newer version of U.N. Lace Design Studio (supported: v{RECIPE_SCHEMA_VERSION})."
		));
	}
	if version != RECIPE_SCHEMA_VERSION {
		return Err(format!(
			"Unsupported recipe version: v{version} (supported: v{RECIPE_SCHEMA_VERSION})."
		));
	}
	Ok(())
}

impl Default for LaceDocument {
	fn default() -> Self {
		preset_by_id("royal-swash-doily").unwrap_or_else(build_homage_2014_preset)
	}
}

impl LaceDocument {
	pub fn clamp_valid(&mut self) {
		self.version = RECIPE_SCHEMA_VERSION;
		self.ribbon_span_periods = self.ribbon_span_periods.clamp(2, 10);
		self.frame_inset = self.frame_inset.clamp(0.08, 0.36);
		if self.layers.len() > 24 {
			self.layers.truncate(24);
		}
		let mut max_id = 0_u32;
		for layer in &mut self.layers {
			layer.clamp_valid();
			max_id = max_id.max(layer.id);
		}
		self.next_layer_id = self.next_layer_id.max(max_id + 1);
	}

	/// Checks whether any visible layer depends on a user-dropped local font that cannot be embedded in a URL.
	#[must_use]
	pub fn uses_local_user_font(&self) -> bool {
		self.layers.iter().any(|l| match &l.motif {
			MotifSpec::Typography { font_id, .. } => font_id.starts_with("local:"),
			_ => false,
		})
	}

	/// Checks whether any layer uses a large custom SVG path (> 1200 chars) better shared as a JSON recipe file.
	#[must_use]
	pub fn has_large_custom_path(&self) -> bool {
		self.layers.iter().any(|l| match &l.motif {
			MotifSpec::CustomPath { path_d, .. } => path_d.len() > 1200,
			_ => false,
		})
	}

	/// Produces a privacy- and collision-safe external recipe copy:
	/// - Strips `source_hint` from custom SVG paths.
	/// - Maps every distinct `local:*` font ID (including `local:user-*` or legacy `local:*`)
	///   to filename-free waiting slots `"local:awaiting-1"`, `"local:awaiting-2"`, ...
	///   preserving shared-font grouping within the recipe while never colliding with
	///   `local:user-*` fonts already loaded in a recipient's active session.
	#[must_use]
	pub fn sanitized_for_external_recipe(&self) -> Self {
		let mut clean = self.clone();
		clean.clamp_valid();
		let mut slot_map: Vec<(String, String)> = Vec::new();
		for layer in &mut clean.layers {
			if let MotifSpec::Typography { font_id, .. } = &mut layer.motif
				&& font_id.starts_with("local:")
			{
				if let Some((_, existing_slot)) = slot_map.iter().find(|(orig, _)| orig == font_id) {
					*font_id = existing_slot.clone();
				} else {
					let next_num = slot_map.len() + 1;
					let slot = format!("local:awaiting-{next_num}");
					slot_map.push((font_id.clone(), slot.clone()));
					*font_id = slot;
				}
			}
			if let MotifSpec::CustomPath { source_hint, .. } = &mut layer.motif {
				*source_hint = None;
			}
		}
		clean
	}

	/// Serializes this document as pretty-printed external `.lace.json` with anonymized awaiting local-font slots.
	///
	/// # Errors
	/// Returns an error if JSON serialization fails or exceeds the 512 KB limit.
	pub fn encode_recipe_json(&self) -> Result<String, String> {
		let clean = self.sanitized_for_external_recipe();
		let json = serde_json::to_string_pretty(&clean).map_err(|e| format!("Recipe JSON encode error: {e}"))?;
		if json.len() > 524_288 {
			return Err("Recipe JSON exceeds 512 KB safety limit.".to_string());
		}
		Ok(json)
	}

	/// Parses an external `.lace.json` string and normalizes any `local:*` font IDs (including legacy `local:user-*`)
	/// into awaiting slots (`local:awaiting-1`, `local:awaiting-2`, ...) so pre-registered `local:user-*` fonts in the
	/// current session can never silently bind to an imported recipe layer before explicit user assignment.
	///
	/// # Errors
	/// Returns an error if the JSON is malformed, uses an unsupported schema version, or exceeds safety limits.
	pub fn decode_recipe_json(raw_json: &str) -> Result<Self, String> {
		if raw_json.len() > 524_288 {
			return Err("Recipe JSON exceeds 512 KB safety limit.".to_string());
		}
		let parsed: Self = serde_json::from_str(raw_json).map_err(|e| format!("Invalid recipe JSON: {e}"))?;
		validate_recipe_version(parsed.version)?;
		Ok(parsed.sanitized_for_external_recipe())
	}

	/// Encodes this document into a `#v=2&r=<base64url>` recipe fragment.
	///
	/// # Errors
	/// Returns an error if serialization fails or the payload exceeds the 64 KB URL limit.
	pub fn encode_url_fragment(&self) -> Result<String, String> {
		let clean = self.sanitized_for_external_recipe();
		let json = serde_json::to_vec(&clean).map_err(|e| format!("Recipe encode error: {e}"))?;
		let b64 = base64url_encode(&json);
		if b64.len() > 65_536 {
			return Err("Recipe URL exceeds 64 KB safety limit. Save as recipe JSON instead.".to_string());
		}
		Ok(format!("v={RECIPE_SCHEMA_VERSION}&r={b64}"))
	}

	/// Decodes a `#v=2&r=<base64url>` URL hash fragment.
	///
	/// # Errors
	/// Returns an error if the version is unsupported or payload is malformed.
	pub fn decode_url_fragment(fragment: &str) -> Result<Self, String> {
		let trimmed = fragment.trim().trim_start_matches('#').trim_start_matches('?');
		let mut ver_ok = false;
		let mut payload: Option<&str> = None;
		for part in trimmed.split('&') {
			if let Some((k, v)) = part.split_once('=') {
				match k {
					"v" => {
						if let Ok(ver) = v.parse::<u32>() {
							validate_recipe_version(ver)?;
							ver_ok = true;
						} else {
							return Err(format!("Unsupported recipe version: {v}"));
						}
					}
					"r" => payload = Some(v),
					_ => {}
				}
			}
		}
		if !ver_ok {
			return Err("Missing recipe version `v=2`.".to_string());
		}
		let raw_b64 = payload.ok_or_else(|| "Missing recipe payload `r=`.".to_string())?;
		if raw_b64.len() > 65_536 {
			return Err("Recipe URL exceeds 64 KB safety limit.".to_string());
		}
		let bytes = base64url_decode(raw_b64)?;
		let doc: Self = serde_json::from_slice(&bytes).map_err(|e| format!("Invalid recipe JSON: {e}"))?;
		validate_recipe_version(doc.version)?;
		Ok(doc.sanitized_for_external_recipe())
	}

	/// Deterministically randomizes all **unlocked** (`!layer.locked`) layers using `seed`,
	/// keeping locked layers untouched so users can pin favorites and re-roll the rest!
	pub fn randomize_unlocked(&mut self, seed: u64) {
		let mut rng = SplitMix64::new(seed);
		self.seed = Some(seed);
		self.generator_version = Some(GENERATOR_VERSION);

		let palettes = [
			["#FFFFFF", "#F4EAD5", "#E6C26B"],
			["#FFFDF9", "#DCE6F7", "#B8CCF0"],
			["#F7EFE2", "#E8B8C8", "#FFFFFF"],
			["#1C202B", "#3A314C", "#7A5C38"],
		];
		let pal = palettes[(rng.next_u32() as usize) % palettes.len()];
		let base_divs = [6_u32, 8, 10, 12, 16, 18, 24][(rng.next_u32() as usize) % 7];

		let total = self.layers.len().max(1);
		for (idx, layer) in self.layers.iter_mut().enumerate() {
			if layer.locked {
				continue;
			}
			let frac = if total <= 1 { 0.55 } else { (idx as f64) / ((total - 1) as f64) };
			layer.color = pal[idx % pal.len()].to_string();
			layer.mirror = rng.next_bool();
			layer.frieze = match rng.next_u32() % 5 {
				0 => FriezeSymmetry::Hop,
				1 => FriezeSymmetry::Sidle,
				2 => FriezeSymmetry::Jump,
				3 => FriezeSymmetry::Glide,
				_ => FriezeSymmetry::SpinningSidle,
			};

			match self.topology {
				Topology::Doily => {
					layer.divisions = if idx == 0 {
						base_divs
					} else {
						(base_divs * ((idx as u32 % 2) + 1)).min(48)
					};
					layer.radius = (65.0 + frac * 310.0 + rng.next_f64_signed() * 22.0).clamp(35.0, 420.0);
				}
				Topology::Ribbon => {
					layer.divisions = [1_u32, 2, 2, 4][(rng.next_u32() as usize) % 4];
					layer.radius = (-95.0 + frac * 190.0 + rng.next_f64_signed() * 14.0).clamp(-115.0, 115.0);
				}
				Topology::Frame => {
					layer.divisions = [4_u32, 6, 8, 10][(rng.next_u32() as usize) % 4];
					layer.radius = (-45.0 + frac * 90.0).clamp(-80.0, 80.0);
				}
			}

			layer.local_rotate_deg = (rng.next_f64_signed() * 45.0).round();
			layer.scale = (0.55 + rng.next_f64() * 0.85).clamp(0.4, 1.6);

			match rng.next_u32() % 4 {
				0 => {
					let fonts = [FONT_ELSIE_SWASH, FONT_PARISIENNE, FONT_CINZEL_DECORATIVE];
					let glyphs = ["a", "S", "Q", "&", "g", "R", "8", "J"];
					layer.motif = MotifSpec::Typography {
						font_id: fonts[(rng.next_u32() as usize) % fonts.len()].to_string(),
						text: glyphs[(rng.next_u32() as usize) % glyphs.len()].to_string(),
					};
					layer.style = if rng.next_bool() { LayerStyle::Filled } else { LayerStyle::Stroked };
					layer.stroke_width = 1.6;
					layer.orientation = MotifOrientation::FollowSymmetry;
				}
				1 => {
					let kinds = [
						TattingKind::TattingRing,
						TattingKind::ScallopChain,
						TattingKind::ReseauMesh,
						TattingKind::EyeletFlower,
					];
					let kind = kinds[(rng.next_u32() as usize) % kinds.len()];
					layer.motif = MotifSpec::Tatting {
						kind,
						picots: 5 + (rng.next_u32() % 7),
						openness: 0.65 + rng.next_f64() * 0.55,
					};
					layer.style = LayerStyle::Stroked;
					layer.stroke_width = if kind == TattingKind::ReseauMesh { 1.0 } else { 1.8 };
				}
				2 => {
					let kinds = [GuillocheKind::Rhodonea, GuillocheKind::Hypotrochoid, GuillocheKind::WaveBraid];
					layer.motif = MotifSpec::Guilloche {
						kind: kinds[(rng.next_u32() as usize) % kinds.len()],
						lobes: base_divs.clamp(4, 24),
						modulation: 0.22 + rng.next_f64() * 0.45,
						harmonic: 2 + (rng.next_u32() % 5),
					};
					layer.style = LayerStyle::Stroked;
					layer.stroke_width = 1.4;
				}
				_ => {
					let primary = EmblemKind::ALL[(rng.next_u32() as usize) % EmblemKind::ALL.len()];
					let alternate = if rng.next_bool() {
						Some(EmblemKind::ALL[(rng.next_u32() as usize) % EmblemKind::ALL.len()])
					} else {
						None
					};
					layer.motif = MotifSpec::Emblem { primary, alternate };
					layer.style = if rng.next_bool() {
						LayerStyle::Filled
					} else {
						LayerStyle::FilledAndStroked
					};
					layer.stroke_width = 1.3;
					layer.orientation = MotifOrientation::KeepChirality;
				}
			}
			layer.clamp_valid();
		}
	}

	/// Partial preset borrow: borrows only thread colors/opacities from `donor` onto unlocked layers.
	pub fn borrow_palette_from(&mut self, donor: &Self) {
		if donor.layers.is_empty() {
			return;
		}
		for (i, layer) in self.layers.iter_mut().enumerate() {
			if layer.locked {
				continue;
			}
			let src = &donor.layers[i % donor.layers.len()];
			layer.color.clone_from(&src.color);
			layer.opacity = src.opacity;
		}
	}

	/// Partial preset borrow: replaces or appends the outermost border layer from `donor`.
	pub fn borrow_outer_border_from(&mut self, donor: &Self) {
		let Some(mut border) = donor.layers.last().cloned() else {
			return;
		};
		border.id = self.next_layer_id;
		self.next_layer_id += 1;
		border.locked = false;
		if let Some(last) = self.layers.last_mut()
			&& !last.locked
		{
			border.id = last.id;
			*last = border;
		} else if self.layers.len() < 24 {
			self.layers.push(border);
		}
	}
}

/// Metadata summary for built-in curated presets.
#[derive(Debug, Clone, Serialize)]
pub struct PresetSummary {
	pub id: &'static str,
	pub title_ja: &'static str,
	pub title_en: &'static str,
	pub topology: Topology,
}

#[must_use]
pub fn builtin_preset_summaries() -> Vec<PresetSummary> {
	vec![
		PresetSummary {
			id: "royal-swash-doily",
			title_ja: "王宮スワッシュの白糸ドイリー",
			title_en: "Royal Swash White Doily",
			topology: Topology::Doily,
		},
		PresetSummary {
			id: "the-first-2014",
			title_ja: "The First 2014（初代 'a' オマージュ）",
			title_en: "The First 2014 ('a' Homage)",
			topology: Topology::Doily,
		},
		PresetSummary {
			id: "rabbit-moon-cuff",
			title_ja: "月相と立ち耳兎の袖口リボン",
			title_en: "Rabbit & Moon Cuff Ribbon",
			topology: Topology::Ribbon,
		},
		PresetSummary {
			id: "tatting-picot-medallion",
			title_ja: "タティング・ピコットとチュール網目",
			title_en: "Tatting Picot & Tulle Réseau",
			topology: Topology::Doily,
		},
		PresetSummary {
			id: "guilloche-gold-crest",
			title_ja: "金糸ギョーシェと百合紋章",
			title_en: "Gold Guilloché & Fleur Crest",
			topology: Topology::Doily,
		},
		PresetSummary {
			id: "lop-camellia-trim",
			title_ja: "垂れ耳兎と椿のスカラップ飾り帯",
			title_en: "Lop Rabbit & Camellia Trim",
			topology: Topology::Ribbon,
		},
		PresetSummary {
			id: "acanthus-book-frame",
			title_ja: "アカンサス唐草の装丁フレーム",
			title_en: "Acanthus Bookplate Frame",
			topology: Topology::Frame,
		},
		PresetSummary {
			id: "starlight-stream-frame",
			title_ja: "跳び兎と星環の16:9フレーム",
			title_en: "Leaping Rabbit 16:9 Frame",
			topology: Topology::Frame,
		},
	]
}

#[must_use]
pub fn preset_by_id(id: &str) -> Option<LaceDocument> {
	match id {
		"royal-swash-doily" => Some(build_royal_swash_preset()),
		"the-first-2014" => Some(build_homage_2014_preset()),
		"rabbit-moon-cuff" => Some(build_rabbit_moon_cuff_preset()),
		"tatting-picot-medallion" => Some(build_tatting_medallion_preset()),
		"guilloche-gold-crest" => Some(build_guilloche_gold_preset()),
		"lop-camellia-trim" => Some(build_lop_camellia_trim_preset()),
		"acanthus-book-frame" => Some(build_acanthus_frame_preset()),
		"starlight-stream-frame" => Some(build_stream_frame_preset()),
		_ => None,
	}
}

fn base_layer(id: u32, name: &str, motif: MotifSpec) -> LaceLayer {
	LaceLayer {
		id,
		name: name.to_string(),
		visible: true,
		locked: false,
		motif,
		divisions: 12,
		mirror: true,
		frieze: FriezeSymmetry::Sidle,
		orientation: MotifOrientation::FollowSymmetry,
		radius: 180.0,
		tangential_shift: 0.0,
		phase_deg: 0.0,
		local_rotate_deg: 0.0,
		scale: 1.0,
		aspect: 1.0,
		skew_x_deg: 0.0,
		style: LayerStyle::Filled,
		stroke_width: 1.6,
		color: "#FFFFFF".to_string(),
		opacity: 0.95,
	}
}

fn build_royal_swash_preset() -> LaceDocument {
	let mut l1 = base_layer(
		1,
		"Center Guilloché Star",
		MotifSpec::Guilloche {
			kind: GuillocheKind::Rhodonea,
			lobes: 12,
			modulation: 0.42,
			harmonic: 2,
		},
	);
	l1.radius = 96.0;
	l1.style = LayerStyle::Stroked;
	l1.stroke_width = 1.5;
	l1.opacity = 0.88;

	let mut l2 = base_layer(
		2,
		"Elsie Swash 'Q' Filigree",
		MotifSpec::Typography {
			font_id: FONT_ELSIE_SWASH.to_string(),
			text: "Q".to_string(),
		},
	);
	l2.divisions = 12;
	l2.mirror = true;
	l2.radius = 185.0;
	l2.scale = 1.25;
	l2.local_rotate_deg = 18.0;

	let mut l3 = base_layer(
		3,
		"Tulle Réseau Ground",
		MotifSpec::Tatting {
			kind: TattingKind::ReseauMesh,
			picots: 6,
			openness: 0.85,
		},
	);
	l3.divisions = 24;
	l3.radius = 285.0;
	l3.scale = 0.95;
	l3.style = LayerStyle::Stroked;
	l3.stroke_width = 1.0;
	l3.opacity = 0.65;

	let mut l4 = base_layer(
		4,
		"Parisienne '&' Wreath",
		MotifSpec::Typography {
			font_id: FONT_PARISIENNE.to_string(),
			text: "&".to_string(),
		},
	);
	l4.divisions = 16;
	l4.mirror = true;
	l4.radius = 305.0;
	l4.scale = 1.08;

	let mut l5 = base_layer(
		5,
		"Outer Picot Scallop",
		MotifSpec::Tatting {
			kind: TattingKind::ScallopChain,
			picots: 7,
			openness: 0.92,
		},
	);
	l5.divisions = 16;
	l5.radius = 392.0;
	l5.scale = 1.0;
	l5.style = LayerStyle::Stroked;
	l5.stroke_width = 2.0;

	LaceDocument {
		version: RECIPE_SCHEMA_VERSION,
		title: "Royal Swash White Doily".to_string(),
		topology: Topology::Doily,
		ribbon_mode: RibbonMode::SeamlessTile,
		ribbon_span_periods: 4,
		frame_aspect: FrameAspect::Card4x3,
		frame_inset: 0.16,
		seed: None,
		generator_version: None,
		next_layer_id: 6,
		layers: vec![l1, l2, l3, l4, l5],
	}
}

fn build_homage_2014_preset() -> LaceDocument {
	// Faithful vector-outlined tribute to 2014 lace.js (`'a'`, shift_x=22, division=9) + delicate outer ring
	let mut l1 = base_layer(
		1,
		"2014 'a' Ring (9-fold)",
		MotifSpec::Typography {
			font_id: FONT_PARISIENNE.to_string(),
			text: "a".to_string(),
		},
	);
	l1.divisions = 9;
	l1.mirror = false;
	l1.radius = 128.0;
	l1.tangential_shift = 42.0;
	l1.scale = 2.35;
	l1.style = LayerStyle::Filled;
	l1.color = "#FFFFFF".to_string();

	let mut l2 = base_layer(
		2,
		"Outer 'a' Echo (18-fold)",
		MotifSpec::Typography {
			font_id: FONT_ELSIE_SWASH.to_string(),
			text: "a".to_string(),
		},
	);
	l2.divisions = 18;
	l2.mirror = true;
	l2.radius = 295.0;
	l2.scale = 1.15;
	l2.opacity = 0.9;

	LaceDocument {
		version: RECIPE_SCHEMA_VERSION,
		title: "The First 2014 ('a' Homage)".to_string(),
		topology: Topology::Doily,
		ribbon_mode: RibbonMode::SeamlessTile,
		ribbon_span_periods: 4,
		frame_aspect: FrameAspect::Square,
		frame_inset: 0.16,
		seed: None,
		generator_version: None,
		next_layer_id: 3,
		layers: vec![l1, l2],
	}
}

fn build_rabbit_moon_cuff_preset() -> LaceDocument {
	let mut l1 = base_layer(
		1,
		"Tulle Netting Band",
		MotifSpec::Tatting {
			kind: TattingKind::ReseauMesh,
			picots: 4,
			openness: 0.85,
		},
	);
	l1.divisions = 2;
	l1.radius = 0.0;
	l1.scale = 0.95;
	l1.style = LayerStyle::Stroked;
	l1.stroke_width = 1.0;
	l1.opacity = 0.55;

	let mut l2 = base_layer(
		2,
		"Upright Rabbit & Moon Phase",
		MotifSpec::Emblem {
			primary: EmblemKind::RabbitUpright,
			alternate: Some(EmblemKind::MoonPhase),
		},
	);
	l2.divisions = 2;
	l2.frieze = FriezeSymmetry::Hop;
	l2.orientation = MotifOrientation::KeepChirality;
	l2.radius = -4.0;
	l2.scale = 0.88;
	l2.style = LayerStyle::Filled;
	l2.color = "#FFF8EB".to_string();

	let mut l3 = base_layer(
		3,
		"Top & Bottom Scallop Edge",
		MotifSpec::Tatting {
			kind: TattingKind::ScallopChain,
			picots: 5,
			openness: 0.9,
		},
	);
	l3.divisions = 2;
	l3.frieze = FriezeSymmetry::Jump;
	l3.radius = 104.0;
	l3.scale = 0.92;
	l3.style = LayerStyle::Stroked;
	l3.stroke_width = 1.9;
	l3.color = "#FFFFFF".to_string();

	let mut l4 = base_layer(
		4,
		"Gold Guilloché Hem Thread",
		MotifSpec::Guilloche {
			kind: GuillocheKind::WaveBraid,
			lobes: 4,
			modulation: 0.25,
			harmonic: 2,
		},
	);
	l4.divisions = 2;
	l4.frieze = FriezeSymmetry::Jump;
	l4.radius = 66.0;
	l4.scale = 0.7;
	l4.style = LayerStyle::Stroked;
	l4.stroke_width = 1.3;
	l4.color = "#E9C772".to_string();

	LaceDocument {
		version: RECIPE_SCHEMA_VERSION,
		title: "Rabbit & Moon Cuff Ribbon".to_string(),
		topology: Topology::Ribbon,
		ribbon_mode: RibbonMode::SeamlessTile,
		ribbon_span_periods: 4,
		frame_aspect: FrameAspect::Wide16x9,
		frame_inset: 0.16,
		seed: None,
		generator_version: None,
		next_layer_id: 5,
		layers: vec![l1, l2, l3, l4],
	}
}

fn build_tatting_medallion_preset() -> LaceDocument {
	let mut l1 = base_layer(
		1,
		"Center Eyelet Blossom",
		MotifSpec::Tatting {
			kind: TattingKind::EyeletFlower,
			picots: 8,
			openness: 0.85,
		},
	);
	l1.divisions = 8;
	l1.radius = 74.0;
	l1.scale = 0.85;
	l1.style = LayerStyle::Stroked;
	l1.stroke_width = 1.8;

	let mut l2 = base_layer(
		2,
		"Inner Tatting Rings",
		MotifSpec::Tatting {
			kind: TattingKind::TattingRing,
			picots: 7,
			openness: 0.95,
		},
	);
	l2.divisions = 12;
	l2.radius = 185.0;
	l2.scale = 1.05;
	l2.style = LayerStyle::Stroked;
	l2.stroke_width = 2.0;

	let mut l3 = base_layer(
		3,
		"Point d'Esprit Réseau",
		MotifSpec::Tatting {
			kind: TattingKind::ReseauMesh,
			picots: 6,
			openness: 1.0,
		},
	);
	l3.divisions = 24;
	l3.radius = 285.0;
	l3.style = LayerStyle::Stroked;
	l3.stroke_width = 1.05;
	l3.opacity = 0.72;

	let mut l4 = base_layer(
		4,
		"Outer Picot Scallop Crown",
		MotifSpec::Tatting {
			kind: TattingKind::ScallopChain,
			picots: 9,
			openness: 1.05,
		},
	);
	l4.divisions = 12;
	l4.radius = 382.0;
	l4.style = LayerStyle::Stroked;
	l4.stroke_width = 2.1;

	LaceDocument {
		version: RECIPE_SCHEMA_VERSION,
		title: "Tatting Picot & Tulle Réseau".to_string(),
		topology: Topology::Doily,
		ribbon_mode: RibbonMode::SeamlessTile,
		ribbon_span_periods: 4,
		frame_aspect: FrameAspect::Square,
		frame_inset: 0.16,
		seed: None,
		generator_version: None,
		next_layer_id: 5,
		layers: vec![l1, l2, l3, l4],
	}
}

fn build_guilloche_gold_preset() -> LaceDocument {
	let mut l1 = base_layer(
		1,
		"Hypotrochoid Engine Rose",
		MotifSpec::Guilloche {
			kind: GuillocheKind::Hypotrochoid,
			lobes: 16,
			modulation: 0.55,
			harmonic: 5,
		},
	);
	l1.radius = 170.0;
	l1.style = LayerStyle::Stroked;
	l1.stroke_width = 1.25;
	l1.color = "#E8C36A".to_string();

	let mut l2 = base_layer(
		2,
		"Cinzel 'S' Monogram Ring",
		MotifSpec::Typography {
			font_id: FONT_CINZEL_DECORATIVE.to_string(),
			text: "S".to_string(),
		},
	);
	l2.divisions = 12;
	l2.mirror = true;
	l2.radius = 255.0;
	l2.scale = 1.05;
	l2.color = "#FFF4DC".to_string();

	let mut l3 = base_layer(
		3,
		"Fleur-de-Lis Crown",
		MotifSpec::Emblem {
			primary: EmblemKind::FleurPetal,
			alternate: None,
		},
	);
	l3.divisions = 12;
	l3.mirror = false;
	l3.radius = 372.0;
	l3.scale = 0.92;
	l3.color = "#E8C36A".to_string();

	let mut l4 = base_layer(
		4,
		"Harmonic Braid Rim",
		MotifSpec::Guilloche {
			kind: GuillocheKind::WaveBraid,
			lobes: 24,
			modulation: 0.18,
			harmonic: 3,
		},
	);
	l4.radius = 430.0;
	l4.style = LayerStyle::Stroked;
	l4.stroke_width = 1.4;
	l4.color = "#FFF4DC".to_string();

	LaceDocument {
		version: RECIPE_SCHEMA_VERSION,
		title: "Gold Guilloché & Fleur Crest".to_string(),
		topology: Topology::Doily,
		ribbon_mode: RibbonMode::SeamlessTile,
		ribbon_span_periods: 4,
		frame_aspect: FrameAspect::Card4x3,
		frame_inset: 0.16,
		seed: None,
		generator_version: None,
		next_layer_id: 5,
		layers: vec![l1, l2, l3, l4],
	}
}

fn build_lop_camellia_trim_preset() -> LaceDocument {
	let mut l1 = base_layer(
		1,
		"Lop Rabbit & Camellia",
		MotifSpec::Emblem {
			primary: EmblemKind::RabbitLop,
			alternate: Some(EmblemKind::CamelliaRosette),
		},
	);
	l1.divisions = 2;
	l1.frieze = FriezeSymmetry::Hop;
	l1.orientation = MotifOrientation::KeepChirality;
	l1.radius = -12.0;
	l1.scale = 0.86;
	l1.color = "#FFFFFF".to_string();

	let mut l2 = base_layer(
		2,
		"Lower Scallop Picot Fringe",
		MotifSpec::Tatting {
			kind: TattingKind::ScallopChain,
			picots: 7,
			openness: 1.0,
		},
	);
	l2.divisions = 2;
	l2.frieze = FriezeSymmetry::Hop;
	l2.radius = 88.0;
	l2.scale = 1.0;
	l2.style = LayerStyle::Stroked;
	l2.stroke_width = 2.0;

	let mut l3 = base_layer(
		3,
		"Upper Stitching Braid",
		MotifSpec::Guilloche {
			kind: GuillocheKind::WaveBraid,
			lobes: 4,
			modulation: 0.2,
			harmonic: 2,
		},
	);
	l3.divisions = 2;
	l3.frieze = FriezeSymmetry::Hop;
	l3.radius = -96.0;
	l3.style = LayerStyle::Stroked;
	l3.stroke_width = 1.5;

	LaceDocument {
		version: RECIPE_SCHEMA_VERSION,
		title: "Lop Rabbit & Camellia Trim".to_string(),
		topology: Topology::Ribbon,
		ribbon_mode: RibbonMode::CappedDivider,
		ribbon_span_periods: 4,
		frame_aspect: FrameAspect::Card4x3,
		frame_inset: 0.16,
		seed: None,
		generator_version: None,
		next_layer_id: 4,
		layers: vec![l1, l2, l3],
	}
}

fn build_acanthus_frame_preset() -> LaceDocument {
	let mut l1 = base_layer(
		1,
		"Acanthus Border Scroll",
		MotifSpec::Emblem {
			primary: EmblemKind::AcanthusLeaf,
			alternate: Some(EmblemKind::FleurPetal),
		},
	);
	l1.divisions = 6;
	l1.mirror = true;
	l1.radius = 0.0;
	l1.scale = 0.78;
	l1.color = "#F7EFE2".to_string();

	let mut l2 = base_layer(
		2,
		"Outer Picot Scallop Frame",
		MotifSpec::Tatting {
			kind: TattingKind::ScallopChain,
			picots: 5,
			openness: 0.85,
		},
	);
	l2.divisions = 8;
	l2.radius = 44.0;
	l2.scale = 0.85;
	l2.style = LayerStyle::Stroked;
	l2.stroke_width = 1.8;
	l2.color = "#FFFFFF".to_string();

	let mut l3 = base_layer(
		3,
		"Inner Filigree Rule",
		MotifSpec::Guilloche {
			kind: GuillocheKind::WaveBraid,
			lobes: 12,
			modulation: 0.16,
			harmonic: 2,
		},
	);
	l3.divisions = 8;
	l3.radius = -44.0;
	l3.style = LayerStyle::Stroked;
	l3.stroke_width = 1.3;
	l3.color = "#E6C26B".to_string();

	LaceDocument {
		version: RECIPE_SCHEMA_VERSION,
		title: "Acanthus Bookplate Frame".to_string(),
		topology: Topology::Frame,
		ribbon_mode: RibbonMode::SeamlessTile,
		ribbon_span_periods: 4,
		frame_aspect: FrameAspect::BookPortrait,
		frame_inset: 0.17,
		seed: None,
		generator_version: None,
		next_layer_id: 4,
		layers: vec![l1, l2, l3],
	}
}

fn build_stream_frame_preset() -> LaceDocument {
	let mut l1 = base_layer(
		1,
		"Leaping Rabbit & Crescent",
		MotifSpec::Emblem {
			primary: EmblemKind::RabbitLeap,
			alternate: Some(EmblemKind::MoonPhase),
		},
	);
	l1.divisions = 8;
	l1.orientation = MotifOrientation::KeepChirality;
	l1.radius = 6.0;
	l1.scale = 0.72;
	l1.color = "#FFF6E5".to_string();

	let mut l2 = base_layer(
		2,
		"Outer Tatting Ring Trim",
		MotifSpec::Tatting {
			kind: TattingKind::TattingRing,
			picots: 5,
			openness: 0.85,
		},
	);
	l2.divisions = 10;
	l2.radius = 44.0;
	l2.scale = 0.65;
	l2.style = LayerStyle::Stroked;
	l2.stroke_width = 1.6;
	l2.color = "#E8C36A".to_string();

	LaceDocument {
		version: RECIPE_SCHEMA_VERSION,
		title: "Leaping Rabbit 16:9 Frame".to_string(),
		topology: Topology::Frame,
		ribbon_mode: RibbonMode::SeamlessTile,
		ribbon_span_periods: 4,
		frame_aspect: FrameAspect::Wide16x9,
		frame_inset: 0.14,
		seed: None,
		generator_version: None,
		next_layer_id: 3,
		layers: vec![l1, l2],
	}
}

/// Validates and normalizes a `#RRGGBB` color string.
#[must_use]
pub fn sanitize_hex_color(raw: &str) -> Option<String> {
	let s = raw.trim();
	let hex = s.strip_prefix('#').unwrap_or(s);
	if hex.len() == 6 && hex.bytes().all(|b| b.is_ascii_hexdigit()) {
		Some(format!("#{}", hex.to_ascii_uppercase()))
	} else if hex.len() == 3 && hex.bytes().all(|b| b.is_ascii_hexdigit()) {
		let mut out = String::with_capacity(7);
		out.push('#');
		for ch in hex.chars() {
			let up = ch.to_ascii_uppercase();
			out.push(up);
			out.push(up);
		}
		Some(out)
	} else {
		None
	}
}

struct SplitMix64 {
	state: u64,
}

impl SplitMix64 {
	const fn new(seed: u64) -> Self {
		Self {
			state: seed ^ 0x9E37_79B9_7F4A_7C15,
		}
	}

	fn next_u64(&mut self) -> u64 {
		self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
		let mut z = self.state;
		z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
		z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
		z ^ (z >> 31)
	}

	fn next_u32(&mut self) -> u32 {
		(self.next_u64() >> 32) as u32
	}

	fn next_bool(&mut self) -> bool {
		(self.next_u64() & 1) == 1
	}

	fn next_f64(&mut self) -> f64 {
		((self.next_u64() >> 11) as f64) * (1.0 / ((1_u64 << 53) as f64))
	}

	fn next_f64_signed(&mut self) -> f64 {
		self.next_f64() * 2.0 - 1.0
	}
}

const B64_TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

#[must_use]
pub fn base64url_encode(input: &[u8]) -> String {
	let mut out = String::with_capacity((input.len() * 4).div_ceil(3));
	let mut i = 0;
	while i + 3 <= input.len() {
		let n = (u32::from(input[i]) << 16) | (u32::from(input[i + 1]) << 8) | u32::from(input[i + 2]);
		out.push(B64_TABLE[((n >> 18) & 63) as usize] as char);
		out.push(B64_TABLE[((n >> 12) & 63) as usize] as char);
		out.push(B64_TABLE[((n >> 6) & 63) as usize] as char);
		out.push(B64_TABLE[(n & 63) as usize] as char);
		i += 3;
	}
	let rem = input.len() - i;
	if rem == 1 {
		let n = u32::from(input[i]) << 16;
		out.push(B64_TABLE[((n >> 18) & 63) as usize] as char);
		out.push(B64_TABLE[((n >> 12) & 63) as usize] as char);
	} else if rem == 2 {
		let n = (u32::from(input[i]) << 16) | (u32::from(input[i + 1]) << 8);
		out.push(B64_TABLE[((n >> 18) & 63) as usize] as char);
		out.push(B64_TABLE[((n >> 12) & 63) as usize] as char);
		out.push(B64_TABLE[((n >> 6) & 63) as usize] as char);
	}
	out
}

/// Decodes a Base64url string without padding.
///
/// # Errors
/// Returns an error if invalid characters or truncated lengths are encountered.
pub fn base64url_decode(input: &str) -> Result<Vec<u8>, String> {
	let s = input.trim_end_matches('=');
	if s.len() % 4 == 1 {
		return Err("Invalid base64url length.".to_string());
	}
	let val = |b: u8| -> Result<u32, String> {
		match b {
			b'A'..=b'Z' => Ok(u32::from(b - b'A')),
			b'a'..=b'z' => Ok(u32::from(b - b'a' + 26)),
			b'0'..=b'9' => Ok(u32::from(b - b'0' + 52)),
			b'-' | b'+' => Ok(62),
			b'_' | b'/' => Ok(63),
			_ => Err("Invalid base64url character.".to_string()),
		}
	};

	let bytes = s.as_bytes();
	let mut out = Vec::with_capacity(bytes.len() * 3 / 4);
	let mut i = 0;
	while i + 4 <= bytes.len() {
		let n = (val(bytes[i])? << 18) | (val(bytes[i + 1])? << 12) | (val(bytes[i + 2])? << 6) | val(bytes[i + 3])?;
		out.push(((n >> 16) & 0xFF) as u8);
		out.push(((n >> 8) & 0xFF) as u8);
		out.push((n & 0xFF) as u8);
		i += 4;
	}
	let rem = bytes.len() - i;
	if rem == 2 {
		let n = (val(bytes[i])? << 18) | (val(bytes[i + 1])? << 12);
		out.push(((n >> 16) & 0xFF) as u8);
	} else if rem == 3 {
		let n = (val(bytes[i])? << 18) | (val(bytes[i + 1])? << 12) | (val(bytes[i + 2])? << 6);
		out.push(((n >> 16) & 0xFF) as u8);
		out.push(((n >> 8) & 0xFF) as u8);
	}
	Ok(out)
}
