//! CLI helper to generate showcase SVG samples and verify deployed `site/` license parity.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};

use lace_core::{
	ExportSvgOptions, FONT_CINZEL_DECORATIVE, FONT_ELSIE_SWASH, FONT_PARISIENNE, FontRegistry, builtin_preset_summaries, preset_by_id,
	render_export_svg,
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
	let repo_root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
	let args: Vec<String> = env::args().skip(1).collect();
	let cmd = args.first().map_or("verify", String::as_str);

	match cmd {
		"showcase" => generate_showcase(&repo_root)?,
		"sync-license" => sync_license(&repo_root)?,
		"verify" => {
			sync_license(&repo_root)?;
			verify_presets_and_site(&repo_root)?;
		}
		other => {
			return Err(format!("Unknown command '{other}' (expected 'showcase', 'sync-license', or 'verify').").into());
		}
	}
	Ok(())
}

fn load_fonts(repo_root: &Path) -> Result<FontRegistry, Box<dyn std::error::Error>> {
	let fonts_dir = repo_root.join("site/fonts");
	let mut reg = FontRegistry::new();
	for (id, name, file) in [
		(FONT_ELSIE_SWASH, "Elsie Swash Caps", "ElsieSwashCaps-Regular.ttf"),
		(FONT_PARISIENNE, "Parisienne", "Parisienne-Regular.ttf"),
		(FONT_CINZEL_DECORATIVE, "Cinzel Decorative", "CinzelDecorative-Regular.ttf"),
	] {
		let bytes = fs::read(fonts_dir.join(file))?;
		reg.register_font(id, name, false, bytes)?;
	}
	Ok(reg)
}

fn sync_license(repo_root: &Path) -> Result<(), Box<dyn std::error::Error>> {
	let root_lic = fs::read_to_string(repo_root.join("LICENSE"))?.replace("\r\n", "\n");
	fs::write(repo_root.join("site/LICENSE"), root_lic)?;
	Ok(())
}

fn generate_showcase(repo_root: &Path) -> Result<(), Box<dyn std::error::Error>> {
	let fonts = load_fonts(repo_root)?;
	let out_dir = repo_root.join("docs/images");
	fs::create_dir_all(&out_dir)?;

	for (preset_id, out_name, bg) in [
		("royal-swash-doily", "showcase-doily.svg", "#101829"),
		("rabbit-moon-cuff", "showcase-ribbon.svg", "#141A2E"),
		("acanthus-book-frame", "showcase-frame.svg", "#181526"),
	] {
		let doc = preset_by_id(preset_id).ok_or("missing preset")?;
		let opts = ExportSvgOptions {
			background_hex: Some(bg.to_string()),
			ribbon_three_periods: true,
			..ExportSvgOptions::default()
		};
		let svg = render_export_svg(&doc, &fonts, &opts);
		fs::write(out_dir.join(out_name), svg)?;
	}
	println!("Generated 3 showcase SVGs in {}", out_dir.display());
	Ok(())
}

fn verify_presets_and_site(repo_root: &Path) -> Result<(), Box<dyn std::error::Error>> {
	let fonts = load_fonts(repo_root)?;
	for summary in builtin_preset_summaries() {
		let doc = preset_by_id(summary.id).ok_or("missing preset")?;
		let svg = render_export_svg(&doc, &fonts, &ExportSvgOptions::default());
		if !svg.contains("<path ") || svg.contains("<script") {
			return Err(format!("Preset {} produced invalid SVG.", summary.id).into());
		}
	}
	let root_lic = fs::read(repo_root.join("LICENSE"))?;
	let site_lic = fs::read(repo_root.join("site/LICENSE"))?;
	if root_lic != site_lic {
		return Err("site/LICENSE does not byte-match root LICENSE.".into());
	}
	println!("Verified {} presets and site/LICENSE parity.", builtin_preset_summaries().len());
	Ok(())
}
