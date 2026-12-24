//! Atelier theme resolution and CSS custom-property generation typed with `unuit::theme::Surface`.

use serde::{Deserialize, Serialize};

pub use unuit::theme::{Metrics, Palette, STANDARD, Surface};
pub use unuit::widgets::Tone;

/// Dark atelier surface (`nocturne`).
pub const NOCTURNE: Surface = Surface {
	surface: 0x0b_0f18,
	text: 0xf3_efe6,
	secondary: 0xab_b5ca,
	boundary: 0x46_567a,
	primary: 0xe6_c26b,
	on_primary: 0x10_1420,
	focus: 0xb9_caff,
};

/// Light atelier surface (`porcelain`).
pub const PORCELAIN: Surface = Surface {
	surface: 0xf7_f3eb,
	text: 0x17_1c2a,
	secondary: 0x52_5a6e,
	boundary: 0x8f_8473,
	primary: 0x1c_2438,
	on_primary: 0xfa_f6ee,
	focus: 0x55_429e,
};

/// Alternate dark atelier surface (`amethyst`).
pub const AMETHYST: Surface = Surface {
	surface: 0x15_1020,
	text: 0xf7_f0fa,
	secondary: 0xc4_b5d4,
	boundary: 0x68_528e,
	primary: 0xeb_c675,
	on_primary: 0x18_1124,
	focus: 0xd6_bfff,
};

/// Public MIT atelier themes for U.N. Lace Design Studio.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LaceTheme {
	#[default]
	Nocturne,
	Porcelain,
	Amethyst,
}

impl LaceTheme {
	/// Canonical theme identifier matching `data-lace-theme`.
	#[must_use]
	pub const fn key(self) -> &'static str {
		match self {
			Self::Nocturne => "nocturne",
			Self::Porcelain => "porcelain",
			Self::Amethyst => "amethyst",
		}
	}

	/// `unuit::theme::Surface` semantic color palette for this theme.
	#[must_use]
	pub const fn surface(self) -> Surface {
		match self {
			Self::Nocturne => NOCTURNE,
			Self::Porcelain => PORCELAIN,
			Self::Amethyst => AMETHYST,
		}
	}

	/// Whether this theme uses a dark color scheme.
	#[must_use]
	pub const fn is_dark(self) -> bool {
		!matches!(self, Self::Porcelain)
	}
}

/// Operating system preferred color scheme.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OsScheme {
	Dark,
	Light,
}

/// Stored UI appearance preference (`system` or an explicit atelier theme).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AppearancePref {
	#[default]
	System,
	Explicit(LaceTheme),
}

impl AppearancePref {
	/// Parses a stored preference key. Unknown future keys return `None` so callers keep them untouched.
	#[must_use]
	pub fn from_stored_key(stored: Option<&str>) -> Option<Self> {
		match stored {
			None | Some("system") => Some(Self::System),
			Some("nocturne") => Some(Self::Explicit(LaceTheme::Nocturne)),
			Some("porcelain") => Some(Self::Explicit(LaceTheme::Porcelain)),
			Some("amethyst") => Some(Self::Explicit(LaceTheme::Amethyst)),
			_ => None,
		}
	}

	/// Canonical storage key for this preference.
	#[must_use]
	pub const fn key(self) -> &'static str {
		match self {
			Self::System => "system",
			Self::Explicit(theme) => theme.key(),
		}
	}

	/// Resolves the daily UI theme without letting `Amethyst` replace the last daily fallback.
	#[must_use]
	pub const fn resolve_daily(self, scheme: Option<OsScheme>, previous: Option<LaceTheme>) -> LaceTheme {
		match (self, scheme, previous) {
			(Self::Explicit(theme), _, _) => theme,
			(Self::System, Some(OsScheme::Light), _) | (Self::System, None, Some(LaceTheme::Porcelain)) => LaceTheme::Porcelain,
			(Self::System, Some(OsScheme::Dark) | None, _) => LaceTheme::Nocturne,
		}
	}
}

/// Result of resolving daily UI appearance without mutating unknown saved keys.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResolvedAppearance {
	pub theme_key: String,
	pub active_pref_key: Option<String>,
	pub is_dark: bool,
	pub remember_daily_key: Option<String>,
}

/// Resolves the active atelier theme for daily UI screens.
///
/// Unknown future keys return `active_pref_key: None` so host storage is preserved unchanged.
#[must_use]
pub fn resolve_daily_appearance(stored: Option<&str>, os_scheme: Option<&str>, previous_daily: Option<&str>) -> ResolvedAppearance {
	let scheme = match os_scheme {
		Some("dark") => Some(OsScheme::Dark),
		Some("light") => Some(OsScheme::Light),
		_ => None,
	};
	let prev = match previous_daily {
		Some("nocturne") => Some(LaceTheme::Nocturne),
		Some("porcelain") => Some(LaceTheme::Porcelain),
		_ => None,
	};

	let (resolved, active_pref_key) = if let Some(pref) = AppearancePref::from_stored_key(stored) {
		(pref.resolve_daily(scheme, prev), Some(pref.key().to_string()))
	} else {
		(AppearancePref::System.resolve_daily(scheme, prev), None)
	};

	let key = resolved.key().to_string();
	let is_dark = resolved.is_dark();
	let remember_daily_key = (resolved != LaceTheme::Amethyst).then(|| key.clone());

	ResolvedAppearance {
		theme_key: key,
		active_pref_key,
		is_dark,
		remember_daily_key,
	}
}

fn hex_rgb(c: u32) -> String {
	format!("#{:06x}", c & 0x00ff_ffff)
}

fn push_theme_block(out: &mut String, selector: &str, theme: LaceTheme) {
	let s = theme.surface();
	let color_scheme = if theme.is_dark() { "dark" } else { "light" };
	out.push_str(selector);
	out.push_str(" {\n");
	out.push_str("\tcolor-scheme: ");
	out.push_str(color_scheme);
	out.push_str(";\n");
	for (name, color) in [
		("--un-surface", s.surface),
		("--un-text", s.text),
		("--un-secondary", s.secondary),
		("--un-boundary", s.boundary),
		("--un-primary", s.primary),
		("--un-on-primary", s.on_primary),
		("--un-focus", s.focus),
	] {
		out.push('\t');
		out.push_str(name);
		out.push_str(": ");
		out.push_str(&hex_rgb(color));
		out.push_str(";\n");
	}
	out.push_str("}\n");
}

/// Generates deterministic LF-only CSS custom properties from `unuit::theme::Surface` tokens.
#[must_use]
pub fn generate_unuit_theme_css() -> String {
	let mut out = String::from("/* Generated by lace-cli sync-theme from unuit::theme::Surface (MIT) */\n");
	push_theme_block(&mut out, ":root,\nhtml[data-lace-theme=\"nocturne\"]", LaceTheme::Nocturne);
	push_theme_block(&mut out, "html[data-lace-theme=\"porcelain\"]", LaceTheme::Porcelain);
	push_theme_block(&mut out, "html[data-lace-theme=\"amethyst\"]", LaceTheme::Amethyst);
	out
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn stored_keys_resolve_cleanly_without_clobbering_unknown_keys() {
		assert_eq!(AppearancePref::from_stored_key(None), Some(AppearancePref::System));
		assert_eq!(AppearancePref::from_stored_key(Some("system")), Some(AppearancePref::System));
		assert_eq!(
			AppearancePref::from_stored_key(Some("nocturne")),
			Some(AppearancePref::Explicit(LaceTheme::Nocturne))
		);
		assert_eq!(
			AppearancePref::from_stored_key(Some("porcelain")),
			Some(AppearancePref::Explicit(LaceTheme::Porcelain))
		);
		assert_eq!(
			AppearancePref::from_stored_key(Some("amethyst")),
			Some(AppearancePref::Explicit(LaceTheme::Amethyst))
		);

		let unknown = resolve_daily_appearance(Some("future-theme-v9"), Some("light"), Some("nocturne"));
		assert_eq!(unknown.theme_key, "porcelain");
		assert_eq!(unknown.active_pref_key, None);
		assert!(!unknown.is_dark);
	}

	#[test]
	fn daily_retention_and_amethyst_do_not_overwrite_previous_daily() {
		let sys_light = resolve_daily_appearance(Some("system"), Some("light"), None);
		assert_eq!(sys_light.theme_key, "porcelain");
		assert_eq!(sys_light.active_pref_key.as_deref(), Some("system"));
		assert_eq!(sys_light.remember_daily_key.as_deref(), Some("porcelain"));

		let sys_unknown_os = resolve_daily_appearance(Some("system"), None, Some("porcelain"));
		assert_eq!(sys_unknown_os.theme_key, "porcelain");

		let amethyst = resolve_daily_appearance(Some("amethyst"), Some("light"), Some("porcelain"));
		assert_eq!(amethyst.theme_key, "amethyst");
		assert!(amethyst.is_dark);
		assert_eq!(amethyst.remember_daily_key, None);
	}

	#[test]
	fn generated_css_emits_unuit_surface_tokens_and_tone_distinction() {
		let css = generate_unuit_theme_css();
		assert!(!css.contains('\r'));
		assert!(css.contains("unuit::theme::Surface"));
		assert!(css.contains("html[data-lace-theme=\"nocturne\"]"));
		assert!(css.contains("html[data-lace-theme=\"porcelain\"]"));
		assert!(css.contains("html[data-lace-theme=\"amethyst\"]"));
		assert!(css.contains(&format!("--un-surface: {};", hex_rgb(NOCTURNE.surface))));
		assert!(css.contains(&format!("--un-surface: {};", hex_rgb(PORCELAIN.surface))));
		assert!(css.contains(&format!("--un-surface: {};", hex_rgb(AMETHYST.surface))));
		assert_ne!(Tone::Unverified.color(&unuit::theme::DARK), Tone::Good.color(&unuit::theme::DARK));
	}
}
