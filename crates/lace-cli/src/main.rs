//! CLI helper for showcase SVG generation, `unuit` theme CSS sync, license/notice sync,
//! `unpm-build` release safety gate execution, and `SemVer` version planning.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use lace_core::{
	ExportSvgOptions, FONT_CINZEL_DECORATIVE, FONT_ELSIE_SWASH, FONT_PARISIENNE, FontRegistry, builtin_preset_summaries,
	generate_unuit_theme_css, preset_by_id, render_export_svg, xml_escape,
};
use unpm_build::gate::{NoticeMode, RunOptions, evaluate_gate, evaluate_notices, load_config, run_notices};
use unpm_build::{Version, versioning};

fn main() -> Result<(), Box<dyn std::error::Error>> {
	let repo_root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
	let args: Vec<String> = env::args().skip(1).collect();
	let cmd = args.first().map_or("verify", String::as_str);

	match cmd {
		"showcase" => generate_showcase(&repo_root)?,
		"sync-theme" => sync_theme(&repo_root)?,
		"sync-license" => sync_license(&repo_root)?,
		"gate" => run_gate_cli(&repo_root, &args[1..])?,
		"next-version" => run_next_version(&repo_root, &args[1..])?,
		"verify" => verify_all(&repo_root)?,
		other => {
			return Err(format!(
				"Unknown command '{other}' (expected 'showcase', 'sync-theme', 'sync-license', 'gate', 'next-version', or 'verify')."
			)
			.into());
		}
	}
	Ok(())
}

fn read_lf(path: &Path) -> Result<String, Box<dyn std::error::Error>> {
	Ok(fs::read_to_string(path)?.replace("\r\n", "\n"))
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

fn render_licenses_html(notices_txt: &str) -> String {
	let escaped = xml_escape(notices_txt.trim_end());
	format!(
		r#"<!doctype html>
<html lang="en" data-lace-theme="nocturne">
<head>
	<meta charset="utf-8">
	<meta name="viewport" content="width=device-width, initial-scale=1">
	<title>Licenses &amp; Bundled Fonts — U.N. Lace Design Studio</title>
	<link rel="stylesheet" href="./unuit-theme.css">
	<link rel="stylesheet" href="./styles.css">
	<style>
		.lic-wrap {{ max-width: 960px; margin: 0 auto; padding: 28px 20px 56px; }}
		.lic-nav {{ display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between; gap: 10px; margin-bottom: 18px; }}
		.lic-links {{ display: flex; flex-wrap: wrap; gap: 8px; }}
		.lic-pre {{
			padding: 18px;
			border-radius: 10px;
			background: var(--lace-panel);
			border: 1px solid var(--lace-border);
			color: var(--lace-text);
			font-family: ui-monospace, SFMono-Regular, Consolas, monospace;
			font-size: 12px;
			line-height: 1.55;
			overflow-x: auto;
			white-space: pre-wrap;
			word-break: break-word;
		}}
	</style>
	<script>
		try {{
			const pref = localStorage.getItem("usagi.lace.appearance");
			const resolved = (pref === "nocturne" || pref === "porcelain" || pref === "amethyst")
				? pref
				: (window.matchMedia("(prefers-color-scheme: light)").matches ? "porcelain" : "nocturne");
			document.documentElement.dataset.laceTheme = resolved;
		}} catch (_) {{}}
	</script>
</head>
<body>
	<main class="lic-wrap">
		<div class="lic-nav">
			<div>
				<h1 style="margin:0;font-size:18px;">U.N. Lace Design Studio — Licenses &amp; Third-Party Notices</h1>
				<p style="margin:4px 0 0;color:var(--lace-muted);font-size:12.5px;">Project MIT License, Bundled Unmodified SIL OFL 1.1 Fonts, and Rust/WebAssembly Runtime Notices</p>
			</div>
			<div class="lic-links">
				<a class="btn btn-compact" href="./index.html">← Back to Studio</a>
				<a class="btn btn-compact" href="https://usagi.network/" target="_blank" rel="noopener">USAGI.NETWORK ↗</a>
				<a class="btn btn-compact" href="./LICENSE">LICENSE (MIT)</a>
				<a class="btn btn-compact" href="./THIRD_PARTY_NOTICES.txt">Plain Text (.txt)</a>
			</div>
		</div>
		<pre class="lic-pre">{escaped}</pre>
	</main>
</body>
</html>
"#
	)
}

fn sync_theme(repo_root: &Path) -> Result<(), Box<dyn std::error::Error>> {
	let css = generate_unuit_theme_css();
	let out_path = repo_root.join("site/unuit-theme.css");
	fs::write(&out_path, css)?;
	println!("Synced {}", out_path.display());
	Ok(())
}

fn sync_license(repo_root: &Path) -> Result<(), Box<dyn std::error::Error>> {
	let root_lic = read_lf(&repo_root.join("LICENSE"))?;
	fs::write(repo_root.join("site/LICENSE"), root_lic)?;

	let notices = read_lf(&repo_root.join("site/THIRD_PARTY_NOTICES.txt"))?;
	fs::write(repo_root.join("site/pkg/LICENSE"), &notices)?;
	fs::write(repo_root.join("site/licenses.html"), render_licenses_html(&notices))?;
	println!("Synced site/LICENSE, site/pkg/LICENSE, and site/licenses.html");
	Ok(())
}

fn run_gate_cli(repo_root: &Path, args: &[String]) -> Result<(), Box<dyn std::error::Error>> {
	let mut mode = NoticeMode::Check;
	let mut notices_only = false;
	let mut report_json: Option<PathBuf> = None;

	let mut i = 0;
	while i < args.len() {
		match args[i].as_str() {
			"--write" => mode = NoticeMode::Write,
			"--check" => mode = NoticeMode::Check,
			"--dry-run" => mode = NoticeMode::DryRun,
			"--notices-only" => notices_only = true,
			"--report-json" => {
				i += 1;
				let p = args.get(i).ok_or("Missing path after --report-json")?;
				report_json = Some(PathBuf::from(p));
			}
			other => return Err(format!("Unknown gate flag '{other}'").into()),
		}
		i += 1;
	}

	let gate_path = repo_root.join("unpm-gate.json");
	let (cfg, base_dir) = load_config(&gate_path)?;
	let opts = RunOptions {
		notice_mode: mode,
		..RunOptions::default()
	};

	if notices_only {
		let outcome = evaluate_notices(&cfg, &base_dir, &opts);
		if let Some(rp) = report_json {
			let body = serde_json::to_string_pretty(&outcome)?;
			fs::write(rp, format!("{body}\n"))?;
		}
		if !outcome.summary.passed {
			return Err(format!("Gate notices failed: {}", outcome.errors.join("; ")).into());
		}
		if mode == NoticeMode::Write {
			sync_license(repo_root)?;
		}
		println!("Gate notices passed ({} packages, mode={mode:?}).", outcome.summary.package_count);
	} else {
		let outcome = evaluate_gate(&cfg, &base_dir, &opts);
		if let Some(rp) = report_json {
			let body = serde_json::to_string_pretty(&outcome)?;
			fs::write(rp, format!("{body}\n"))?;
		}
		if !outcome.passed {
			return Err(format!("Gate failed: {}", outcome.errors.join("; ")).into());
		}
		if mode == NoticeMode::Write {
			sync_license(repo_root)?;
		}
		println!(
			"Gate passed (audit findings={}, notices packages={}, mode={mode:?}).",
			outcome.audit.summary.findings.len(),
			outcome.notices.summary.package_count
		);
	}
	Ok(())
}

fn run_next_version(repo_root: &Path, args: &[String]) -> Result<(), Box<dyn std::error::Error>> {
	if args.len() < 2 {
		return Err("Usage: lace-cli next-version <major|minor|patch> <experimental|alpha|beta|rc|stable> [tag...]".into());
	}
	let bump = args[0].as_str();
	let stage = args[1].as_str();
	let raw_tags: Vec<String> = if args.len() > 2 {
		args[2..].to_vec()
	} else {
		let out = Command::new("git").arg("-C").arg(repo_root).args(["tag", "-l"]).output()?;
		if !out.status.success() {
			return Err(format!("git tag -l failed: {}", String::from_utf8_lossy(&out.stderr).trim()).into());
		}
		String::from_utf8(out.stdout)?
			.lines()
			.map(str::trim)
			.filter(|l| !l.is_empty())
			.map(str::to_owned)
			.collect()
	};

	let mut history = Vec::new();
	for t in &raw_tags {
		let stripped = t.strip_prefix('v').unwrap_or(t);
		history.push(stripped.parse::<Version>()?);
	}
	let next = versioning::next(&history, bump, stage)?;
	println!("version={next}");
	println!("tag={next}");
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

fn verify_all(repo_root: &Path) -> Result<(), Box<dyn std::error::Error>> {
	let fonts = load_fonts(repo_root)?;
	for summary in builtin_preset_summaries() {
		let doc = preset_by_id(summary.id).ok_or("missing preset")?;
		let svg = render_export_svg(&doc, &fonts, &ExportSvgOptions::default());
		if !svg.contains("<path ") || svg.contains("<script") {
			return Err(format!("Preset {} produced invalid SVG.", summary.id).into());
		}
	}

	let root_lic = read_lf(&repo_root.join("LICENSE"))?;
	let site_lic = read_lf(&repo_root.join("site/LICENSE"))?;
	if root_lic != site_lic {
		return Err("site/LICENSE drifted from root LICENSE (run `lace-cli sync-license`).".into());
	}

	let expected_css = generate_unuit_theme_css();
	let actual_css = read_lf(&repo_root.join("site/unuit-theme.css"))?;
	if expected_css != actual_css {
		return Err("site/unuit-theme.css drifted from unuit theme tokens (run `lace-cli sync-theme`).".into());
	}

	let notices = read_lf(&repo_root.join("site/THIRD_PARTY_NOTICES.txt"))?;
	let pkg_lic = read_lf(&repo_root.join("site/pkg/LICENSE"))?;
	if notices != pkg_lic {
		return Err("site/pkg/LICENSE drifted from site/THIRD_PARTY_NOTICES.txt (run `lace-cli sync-license`).".into());
	}

	let expected_html = render_licenses_html(&notices);
	let actual_html = read_lf(&repo_root.join("site/licenses.html"))?;
	if expected_html != actual_html {
		return Err("site/licenses.html drifted from site/THIRD_PARTY_NOTICES.txt (run `lace-cli sync-license`).".into());
	}

	let (cfg, base_dir) = load_config(&repo_root.join("unpm-gate.json"))?;
	let summary = run_notices(
		&cfg,
		&base_dir,
		&RunOptions {
			notice_mode: NoticeMode::Check,
			..RunOptions::default()
		},
	)?;

	let wasm_path = repo_root.join("site/pkg/lace_wasm_bg.wasm");
	let wasm_status = if wasm_path.is_file() {
		let wasm_bytes = fs::read(&wasm_path)?;
		verify_no_local_paths(&wasm_bytes, repo_root)?;
		", site/pkg/lace_wasm_bg.wasm (no local paths)"
	} else {
		""
	};

	println!(
		"Verified {} presets, site/unuit-theme.css, site/LICENSE, site/pkg/LICENSE, site/licenses.html, unpm-build notices ({} crates){wasm_status}.",
		builtin_preset_summaries().len(),
		summary.package_count
	);
	Ok(())
}

fn verify_no_local_paths(bytes: &[u8], repo_root: &Path) -> Result<(), Box<dyn std::error::Error>> {
	let mut raw_candidates = Vec::new();
	for key in ["USERPROFILE", "HOME"] {
		if let Ok(val) = env::var(key) {
			raw_candidates.push(val);
		}
	}
	raw_candidates.push(repo_root.to_string_lossy().into_owned());
	if let Ok(canon) = repo_root.canonicalize() {
		let s = canon.to_string_lossy().into_owned();
		let stripped = s.strip_prefix(r"\\?\").unwrap_or(&s).to_owned();
		raw_candidates.push(stripped);
	}

	let mut needles: Vec<String> = Vec::new();
	for raw in raw_candidates {
		let trimmed = raw.trim().trim_end_matches(['\\', '/']);
		if trimmed.len() < 4 {
			continue;
		}
		for variant in [trimmed.to_owned(), trimmed.replace('\\', "/")] {
			if variant.len() >= 4 && !needles.contains(&variant) {
				needles.push(variant);
			}
		}
	}

	for needle in &needles {
		let b = needle.as_bytes();
		if bytes.windows(b.len()).any(|w| w == b) {
			return Err(format!("Local path '{needle}' leaked into site/pkg/lace_wasm_bg.wasm (build with --remap-path-prefix).").into());
		}
	}
	Ok(())
}
