// U.N. Lace Design Studio 2.2.0 — Thin HTML/SVG Controller over Rust+WASM (MIT License)

import init, { LaceEngine, LacePreview3d } from "./pkg/lace_wasm.js";
import { I18N } from "./js/i18n.js";
import {
	APPEARANCE_KEY,
	BACKING_INFO,
	BUNDLED_FONTS,
	LANG_KEY,
	MAX_RASTER_PIXELS,
	MAX_UNDO,
	loadExportPrefs,
	safeStorageGet,
	safeStorageSet,
	saveExportPrefs,
	state,
} from "./js/state.js";

let exportWorker = null;
let exportWorkerDisabled = false;
let exportTaskSeq = 1;
const pendingWorkerTasks = new Map();
let preview3d = null;
let preview3dInitPromise = null;
let preview3dFailed = false;
const active3dPointers = new Map();
let last3dMiddlePress = 0;
let uvPreviewTimer = 0;
let preview3dTimer = 0;
let cachedPreviewCanvas = null;
let cachedPreviewKey = "";
let cachedPreview3dCanvas = null;
let cachedPreview3dKey = "";

function getExportWorker() {
	if (exportWorkerDisabled || typeof Worker === "undefined") return null;
	if (exportWorker) return exportWorker;
	try {
		const worker = new Worker(new URL("./js/export-worker.js", import.meta.url), { type: "module" });
		worker.addEventListener("message", (ev) => {
			const { id, ok, bytesBuffer, error } = ev.data || {};
			const entry = pendingWorkerTasks.get(id);
			if (!entry) return;
			pendingWorkerTasks.delete(id);
			if (ok) {
				entry.resolve(new Uint8Array(bytesBuffer));
			} else {
				entry.reject(new Error(error || "Export worker failed"));
			}
		});
		worker.addEventListener("error", (ev) => {
			exportWorkerDisabled = true;
			for (const entry of pendingWorkerTasks.values()) {
				entry.reject(new Error(ev.message || "Worker error"));
			}
			pendingWorkerTasks.clear();
		});
		exportWorker = worker;
		return worker;
	} catch {
		exportWorkerDisabled = true;
		return null;
	}
}

async function runPackageBuildInWorker(kind, docJson, optsJson, rgbaBytes, width, height) {
	const worker = getExportWorker();
	if (worker) {
		try {
			const id = exportTaskSeq++;
			const copy = rgbaBytes.slice().buffer;
			return await new Promise((resolve, reject) => {
				pendingWorkerTasks.set(id, { resolve, reject });
				worker.postMessage({ id, kind, docJson, optsJson, rgbaBuffer: copy, width, height }, [copy]);
			});
		} catch {
			exportWorkerDisabled = true;
		}
	}
	// Honest fallback to main-thread WASM if Worker is unavailable
	if (kind === "unity") {
		return LaceEngine.buildUnityPackage(docJson, optsJson, rgbaBytes, width, height);
	}
	return LaceEngine.buildVroidCustomItem(docJson, optsJson, rgbaBytes, width, height);
}

const $ = (id) => document.getElementById(id);

function activeDoc() {
	return state.draftDoc || state.committedDoc;
}

function activeLayer(doc = activeDoc()) {
	if (!doc || !doc.layers.length) return null;
	return doc.layers.find((l) => l.id === state.selectedLayerId) || doc.layers[0];
}

function announce(msg) {
	const el = $("sr-announcer");
	if (el) el.textContent = msg;
}

/* --- 1. Appearance Theme Management (System -> Nocturne/Porcelain + Manual Amethyst via unuit 2.0.0, preserveThemeEdit) --- */

function currentOsScheme() {
	if (!window.matchMedia) return null;
	if (window.matchMedia("(prefers-color-scheme: light)").matches) return "light";
	if (window.matchMedia("(prefers-color-scheme: dark)").matches) return "dark";
	return null;
}

function resolveAppearance(pref) {
	const osScheme = currentOsScheme();
	if (state.engine && typeof LaceEngine.resolveAppearanceJson === "function") {
		return JSON.parse(LaceEngine.resolveAppearanceJson(pref ?? null, osScheme, state.lastDailyTheme));
	}
	const normalized = pref === null || pref === undefined ? "system" : pref;
	let activePrefKey = null;
	let themeKey = null;
	if (normalized === "nocturne" || normalized === "porcelain" || normalized === "amethyst") {
		activePrefKey = normalized;
		themeKey = normalized;
	} else {
		if (normalized === "system") activePrefKey = "system";
		if (osScheme === "light") themeKey = "porcelain";
		else if (osScheme === "dark") themeKey = "nocturne";
		else themeKey = state.lastDailyTheme === "porcelain" ? "porcelain" : "nocturne";
	}
	return {
		theme_key: themeKey,
		active_pref_key: activePrefKey,
		is_dark: themeKey !== "porcelain",
		remember_daily_key: themeKey !== "amethyst" ? themeKey : null,
	};
}

function applyAppearance(pref, persist = false) {
	state.themePref = pref;
	const res = resolveAppearance(pref);
	if (res.remember_daily_key) {
		state.lastDailyTheme = res.remember_daily_key;
	}
	document.documentElement.dataset.laceTheme = res.theme_key;
	for (const btn of document.querySelectorAll("#theme-group > button")) {
		btn.setAttribute("aria-pressed", String(res.active_pref_key !== null && btn.dataset.themePref === res.active_pref_key));
	}
	if (persist && res.active_pref_key !== null) {
		safeStorageSet(APPEARANCE_KEY, res.active_pref_key);
	}
}

function preserveThemeEdit(event) {
	if (event.button !== 0) return;
	const active = document.activeElement;
	if (active && (active.matches("input, textarea") || active.isContentEditable)) {
		event.preventDefault();
	}
}

/* --- 2. Bilingual UI Copy --- */

function applyLanguage(lang, persist = false) {
	state.lang = lang === "en" ? "en" : "ja";
	document.documentElement.lang = state.lang;
	const t = I18N[state.lang];

	$("btn-lang").textContent = state.lang === "ja" ? "EN" : "日本語";
	$("btn-topo-doily").textContent = t.topo_doily;
	$("btn-topo-ribbon").textContent = t.topo_ribbon;
	$("btn-topo-frame").textContent = t.topo_frame;
	$("btn-borrow-toggle").textContent = t.borrow_btn;
	$("btn-borrow-palette").textContent = t.borrow_palette;
	$("btn-borrow-border").textContent = t.borrow_border;
	$("btn-randomize").textContent = t.randomize;
	$("btn-theme-nocturne").textContent = t.theme_nocturne;
	$("btn-theme-porcelain").textContent = t.theme_porcelain;
	$("btn-theme-amethyst").textContent = t.theme_amethyst;
	$("heading-layers").textContent = t.layers_title;
	$("btn-add-layer").textContent = t.add_layer;
	$("btn-dup-layer").textContent = t.dup_layer;
	$("btn-del-layer").textContent = t.del_layer;
	$("hint-layers").textContent = t.layers_hint;
	$("lbl-backing").textContent = t.backing_lbl;
	for (const el of document.querySelectorAll("[data-i18n]")) {
		const key = el.dataset.i18n;
		if (t[key]) el.textContent = t[key];
	}
	$("lbl-unit-guide").textContent = t.unit_guide;
	$("lbl-three-periods").textContent = t.three_periods;
	$("btn-mode-2d").textContent = t.mode_2d;
	$("btn-mode-3d").textContent = t.mode_3d;
	$("btn-shape-cylinder").textContent = t.shape_cylinder;
	$("btn-shape-frill").textContent = t.shape_frill;
	$("btn-shape-plane").textContent = t.shape_plane;
	$("lbl-3d-light").textContent = t.lbl_3d_light;
	$("lbl-3d-mannequin").textContent = t.lbl_3d_mannequin;
	$("btn-tone-torso").textContent = t.mannequin_torso;
	$("btn-tone-skin").textContent = t.mannequin_skin;
	$("btn-3d-reset").textContent = t.btn_3d_reset;
	$("lbl-3d-hint").textContent = t.preview_3d_hint;
	$("tab-btn-tune").textContent = t.tab_tune;
	$("tab-btn-export").textContent = t.tab_export;
	$("m-tab-layers").textContent = t.m_layers;
	$("m-tab-tune").textContent = t.m_tune;
	$("m-tab-export").textContent = t.m_export;
	$("hd-primary-knobs").textContent = t.hd_primary;
	$("lbl-divisions").textContent = t.lbl_divisions;
	$("lbl-scale").textContent = t.lbl_scale;
	$("lbl-mirror").textContent = t.lbl_mirror;
	$("lbl-frieze").textContent = t.lbl_frieze;
	const friezeSel = $("select-frieze");
	if (friezeSel) {
		const fMap = {
			hop: t.frieze_hop,
			sidle: t.frieze_sidle,
			jump: t.frieze_jump,
			glide: t.frieze_glide,
			"spinning-sidle": t.frieze_spinning_sidle,
		};
		for (const opt of friezeSel.options) {
			if (fMap[opt.value]) opt.textContent = fMap[opt.value];
		}
	}
	const setSelectLabels = (id, map) => {
		const sel = $(id);
		if (!sel) return;
		for (const opt of sel.options) {
			if (map[opt.value]) opt.textContent = map[opt.value];
		}
	};
	$("lbl-ribbon-mode").textContent = t.lbl_ribbon_mode;
	setSelectLabels("select-ribbon-mode", {
		"seamless-tile": t.rm_seamless,
		"capped-divider": t.rm_capped,
	});
	$("lbl-orientation").textContent = t.lbl_orientation;
	setSelectLabels("select-orientation", {
		"follow-symmetry": t.ori_follow,
		"keep-chirality": t.ori_chirality,
		"keep-upright": t.ori_upright,
	});
	$("hd-motif-engine").textContent = t.hd_engine;
	setSelectLabels("select-engine", {
		typography: t.eng_typography,
		tatting: t.eng_tatting,
		guilloche: t.eng_guilloche,
		emblem: t.eng_emblem,
		"custom-path": t.eng_custom,
	});
	$("lbl-tatting-kind").textContent = t.lbl_tatting_kind;
	$("lbl-picots").textContent = t.lbl_picots;
	$("lbl-openness").textContent = t.lbl_openness;
	setSelectLabels("select-tatting-kind", {
		"tatting-ring": t.tk_ring,
		"scallop-chain": t.tk_scallop,
		"reseau-mesh": t.tk_reseau,
		"eyelet-flower": t.tk_eyelet,
	});
	$("lbl-guilloche-kind").textContent = t.lbl_guilloche_kind;
	$("lbl-lobes").textContent = t.lbl_lobes;
	$("lbl-modulation").textContent = t.lbl_modulation;
	$("lbl-harmonic").textContent = t.lbl_harmonic;
	setSelectLabels("select-guilloche-kind", {
		rhodonea: t.gk_rhodonea,
		hypotrochoid: t.gk_hypotrochoid,
		"wave-braid": t.gk_wave,
	});
	$("hd-thread-style").textContent = t.hd_thread;
	$("lbl-style").textContent = t.lbl_style;
	$("lbl-stroke-width").textContent = t.lbl_stroke_w;
	$("lbl-thread-color").textContent = t.lbl_color;
	$("lbl-opacity").textContent = t.lbl_opacity;
	$("hd-local-transform").textContent = t.hd_transform;
	$("hd-export-preview").textContent = t.hd_export_preview;
	$("lbl-export-bg").textContent = t.lbl_export_bg;
	$("btn-copy-backing-color").textContent = t.copy_backing;
	$("hd-svg-export").textContent = t.hd_svg_export;
	$("btn-download-svg").textContent = t.dl_svg;
	$("btn-copy-svg").textContent = t.copy_svg;
	$("hd-raster-export").textContent = t.hd_raster_export;
	$("btn-print-pattern").textContent = t.print_btn;
	$("btn-copy-share-url").textContent = t.share_btn;
	$("btn-save-recipe").textContent = t.save_recipe;
	$("lbl-load-recipe").textContent = t.load_recipe;
	$("btn-restore-navy-backing").textContent = t.restore_navy;
	$("btn-restore-navy-backing").title = t.contrast_hint;
	$("hd-unity-export").textContent = t.hd_unity_export;
	$("lbl-unity-material").textContent = t.lbl_unity_material;
	$("lbl-unity-albedo").textContent = t.lbl_unity_albedo;
	$("lbl-unity-normal").textContent = t.lbl_unity_normal;
	$("lbl-unity-normal-strength").textContent = t.lbl_unity_normal_strength;
	$("btn-download-unity").textContent = t.btn_unity_dl;
	$("note-unity-license").textContent = t.unity_license_note;
	$("hd-vroid-export").textContent = t.hd_vroid_export;
	$("lbl-vroid-preset").textContent = t.lbl_vroid_preset;
	$("lbl-vroid-uv-preview").textContent = t.lbl_vroid_uv_preview;
	$("lbl-vroid-repeats").textContent = t.lbl_vroid_repeats;
	$("lbl-vroid-band-scale").textContent = t.lbl_vroid_band_scale;
	$("lbl-vroid-y-offset").textContent = t.lbl_vroid_y_offset;
	$("lbl-vroid-x-offset").textContent = t.lbl_vroid_x_offset;
	$("btn-download-vroid").textContent = t.btn_vroid_dl;
	$("note-vroid-license").textContent = t.vroid_license_note;
	const vSel = $("select-vroid-preset");
	if (vSel) {
		const vMap = {
			"socks-thigh": t.vp_socks_thigh,
			"socks-knee": t.vp_socks_knee,
			"socks-calf": t.vp_socks_calf,
			"socks-ankle": t.vp_socks_ankle,
			"innertop-collar": t.vp_innertop_collar,
			"innertop-waist": t.vp_innertop_waist,
			"innertop-chest-medallion": t.vp_innertop_chest,
			"innerbottom-waist": t.vp_innerbottom_waist,
		};
		for (const opt of vSel.options) {
			if (vMap[opt.value]) opt.textContent = vMap[opt.value];
		}
	}

	populatePresetDropdown();
	updateTopologyLabels();
	updateSeparationPillAndExportPreview();

	if (persist) {
		safeStorageSet(LANG_KEY, state.lang);
	}
}

/* --- 3. Undo / Redo & Scrub Lifecycle --- */

function pushUndoSnapshot(prevJson) {
	const currentJson = JSON.stringify(state.committedDoc);
	if (prevJson === currentJson) return;
	state.undoStack.push(prevJson);
	if (state.undoStack.length > MAX_UNDO) state.undoStack.shift();
	state.redoStack.length = 0;
	updateHistoryButtons();
}

function commitMutation(mutatorFn, historyMode = "undo") {
	const beforeJson = JSON.stringify(state.committedDoc);
	const next = JSON.parse(beforeJson);
	mutatorFn(next);
	state.draftDoc = null;
	state.scrubBaselineJson = null;
	state.committedDoc = next;
	state.bootNotice = null;
	ensureValidSelection();
	if (historyMode === "undo") {
		pushUndoSnapshot(beforeJson);
	}
	syncControlsFromDoc();
	rebuildLayerList();
	scheduleRender(true);
}

function beginScrub() {
	if (!state.scrubBaselineJson) {
		state.scrubBaselineJson = JSON.stringify(state.committedDoc);
	}
}

function updateDraft(mutatorFn) {
	beginScrub();
	const working = JSON.parse(JSON.stringify(activeDoc()));
	mutatorFn(working);
	state.draftDoc = working;
	scheduleRender(false);
}

function commitScrub() {
	if (!state.draftDoc || !state.scrubBaselineJson) return;
	const baseline = state.scrubBaselineJson;
	state.committedDoc = state.draftDoc;
	state.draftDoc = null;
	state.scrubBaselineJson = null;
	pushUndoSnapshot(baseline);
	rebuildLayerList();
	scheduleRender(true);
}

function cancelScrub() {
	if (!state.scrubBaselineJson) return false;
	state.committedDoc = JSON.parse(state.scrubBaselineJson);
	state.draftDoc = null;
	state.scrubBaselineJson = null;
	syncControlsFromDoc();
	rebuildLayerList();
	scheduleRender(true);
	announce(state.lang === "ja" ? "調整を元の値に戻しました" : "Reverted edit");
	return true;
}

function performUndo() {
	if (!state.undoStack.length) return;
	state.redoStack.push(JSON.stringify(state.committedDoc));
	state.committedDoc = JSON.parse(state.undoStack.pop());
	state.draftDoc = null;
	state.scrubBaselineJson = null;
	ensureValidSelection();
	updateHistoryButtons();
	syncControlsFromDoc();
	rebuildLayerList();
	scheduleRender(true);
}

function performRedo() {
	if (!state.redoStack.length) return;
	state.undoStack.push(JSON.stringify(state.committedDoc));
	state.committedDoc = JSON.parse(state.redoStack.pop());
	state.draftDoc = null;
	state.scrubBaselineJson = null;
	ensureValidSelection();
	updateHistoryButtons();
	syncControlsFromDoc();
	rebuildLayerList();
	scheduleRender(true);
}

function updateHistoryButtons() {
	$("btn-undo").disabled = state.undoStack.length === 0;
	$("btn-redo").disabled = state.redoStack.length === 0;
}

function ensureValidSelection() {
	const doc = activeDoc();
	if (!doc || !doc.layers.length) {
		state.selectedLayerId = null;
		return;
	}
	if (!doc.layers.some((l) => l.id === state.selectedLayerId)) {
		state.selectedLayerId = doc.layers[0].id;
	}
}

/* --- 4. Rendering Pipeline (Coalesced requestAnimationFrame) --- */

function scheduleRender(refreshExportThumb = false) {
	if (refreshExportThumb) state.needExportThumb = true;
	if (state.rafPending) return;
	state.rafPending = true;
	window.requestAnimationFrame(() => {
		state.rafPending = false;
		renderStageNow();
		if (state.needExportThumb) {
			state.needExportThumb = false;
			updateSeparationPillAndExportPreview();
		}
	});
}

function renderStageNow() {
	if (!state.engine || !activeDoc()) return;
	const doc = activeDoc();
	const docJson = JSON.stringify(doc);
	const selId = state.selectedLayerId ?? -1;
	const threePreview = doc.topology === "ribbon" && doc.ribbon_mode === "seamless-tile" && state.ribbonThreePeriodsPreview;

	const resJson = state.engine.renderStageJson(docJson, selId, state.showUnitGuide, threePreview);
	const stage = JSON.parse(resJson);

	const svgEl = $("lace-svg");
	const [vx, vy, vw, vh] = stage.view_box;
	svgEl.setAttribute("viewBox", `${vx} ${vy} ${vw} ${vh}`);
	svgEl.style.transform = state.zoom === 1.0 ? "" : `scale(${state.zoom})`;
	svgEl.style.transformOrigin = "center center";

	$("svg-artwork-layer").innerHTML = stage.artwork_inner_svg;
	$("svg-overlay-layer").innerHTML = stage.overlay_inner_svg;
	$("stage-metrics").textContent = `${stage.total_paths} layers · ${stage.total_commands} cmds`;

	// Missing external font / glyph / path / command-limit notice (never silently substitutes!)
	state.lastMissingAssets = Array.isArray(stage.missing_assets) ? stage.missing_assets : [];
	const noticeEl = $("asset-notice");
	const notices = [];
	if (state.bootNotice) {
		notices.push(state.bootNotice);
	}
	if (state.lastMissingAssets.length > 0) {
		const t = I18N[state.lang];
		const byKind = new Map();
		for (const m of state.lastMissingAssets) {
			if (!byKind.has(m.kind)) byKind.set(m.kind, []);
			byKind.get(m.kind).push(m.layer_name);
		}
		if (byKind.has("missing-font")) notices.push(t.awaiting_font_msg(byKind.get("missing-font").join(", ")));
		if (byKind.has("missing-glyphs")) notices.push(t.missing_glyphs_msg(byKind.get("missing-glyphs").join(", ")));
		if (byKind.has("invalid-path")) notices.push(t.invalid_path_msg(byKind.get("invalid-path").join(", ")));
		if (byKind.has("command-limit")) notices.push(t.command_limit_msg(byKind.get("command-limit").join(", ")));
		const other = state.lastMissingAssets.filter((m) => !["missing-font", "missing-glyphs", "invalid-path", "command-limit"].includes(m.kind));
		if (other.length > 0) notices.push(other.map((m) => `${m.layer_name}: ${m.detail}`).join(" / "));
	}
	if (notices.length > 0) {
		noticeEl.textContent = notices.join(" ");
		noticeEl.hidden = false;
	} else {
		noticeEl.hidden = true;
	}

	// Refresh ONLY the active layer's miniature swatch during live scrub (avoids re-synthesizing all layers)
	if (state.selectedLayerId != null) {
		const swatchContainer = document.querySelector(`.layer-row[data-layer-id="${state.selectedLayerId}"] .layer-swatch`);
		const selLayer = activeLayer(doc);
		if (swatchContainer && selLayer) {
			if (typeof state.engine.renderSingleSwatch === "function") {
				swatchContainer.innerHTML = state.engine.renderSingleSwatch(JSON.stringify(selLayer));
			} else {
				const swatches = JSON.parse(state.engine.renderSwatchesJson(docJson));
				if (swatches[String(state.selectedLayerId)]) {
					swatchContainer.innerHTML = swatches[String(state.selectedLayerId)];
				}
			}
		}
	}

	if (state.previewMode === "3d") {
		schedulePreview3dTextureUpdate();
	}
	if (state.rightTab === "export") {
		scheduleVroidUvPreviewUpdate();
	}
}

async function getPreviewRasterCanvas(docJson, doc) {
	const isRibbon = doc.topology === "ribbon" && doc.ribbon_mode === "seamless-tile";
	const w = isRibbon ? 512 : 512;
	const h = isRibbon ? 640 : 512;
	const key = `${docJson}:${w}x${h}`;
	if (cachedPreviewCanvas && cachedPreviewKey === key) {
		return cachedPreviewCanvas;
	}
	const svgOpts = {
		color_mode: "fixed-colors",
		background_hex: null,
		ribbon_three_periods: false,
		pixel_size: [w, h],
	};
	const canvas = await rasterizeSvgToCanvas(svgOpts, w, h);
	cachedPreviewCanvas = canvas;
	cachedPreviewKey = key;
	return canvas;
}

function scheduleVroidUvPreviewUpdate() {
	if (uvPreviewTimer) window.clearTimeout(uvPreviewTimer);
	uvPreviewTimer = window.setTimeout(async () => {
		uvPreviewTimer = 0;
		const uvCanvas = $("vroid-uv-canvas");
		const metaEl = $("vroid-uv-meta");
		if (!uvCanvas || !state.engine || !activeDoc()) return;
		try {
			const doc = activeDoc();
			const srcCanvas = await getPreviewRasterCanvas(JSON.stringify(doc), doc);
			const sctx = srcCanvas.getContext("2d");
			const srcImg = sctx.getImageData(0, 0, srcCanvas.width, srcCanvas.height);
			const opts = {
				placement: state.vroidPlacement,
				repeat_x: state.vroidRepeats,
				y_offset_px: state.vroidYOffset,
				x_offset_px: state.vroidXOffset,
				band_scale: state.vroidBandScale,
			};
			const size = uvCanvas.width;
			const res = LaceEngine.renderVroidUvPreview(
				JSON.stringify(opts),
				new Uint8Array(srcImg.data.buffer),
				srcCanvas.width,
				srcCanvas.height,
				size,
			);
			const ctx = uvCanvas.getContext("2d");
			ctx.putImageData(new ImageData(new Uint8ClampedArray(res.rgba), size, size), 0, 0);
			if (metaEl) metaEl.textContent = res.summary;
			res.free();
		} catch {
			if (metaEl) metaEl.textContent = "";
		}
	}, 90);
}

function resizePreview3dCanvas() {
	const canvas = $("lace-3d-canvas");
	if (!canvas || !preview3d) return;
	const rect = canvas.getBoundingClientRect();
	const dpr = Math.min(window.devicePixelRatio || 1, 2);
	const nextW = Math.max(1, Math.round(rect.width * dpr));
	const nextH = Math.max(1, Math.round(rect.height * dpr));
	if (canvas.width !== nextW || canvas.height !== nextH) {
		canvas.width = nextW;
		canvas.height = nextH;
	}
	preview3d.resize(nextW, nextH);
}

function showPreview3dFallback(message, allowRetry = false) {
	const fb = $("stage-3d-fallback");
	if (!fb) return;
	fb.textContent = "";
	const msgSpan = document.createElement("span");
	msgSpan.textContent = message;
	fb.appendChild(msgSpan);
	if (allowRetry) {
		const retryBtn = document.createElement("button");
		retryBtn.type = "button";
		retryBtn.id = "btn-3d-retry";
		retryBtn.className = "btn btn-compact";
		retryBtn.textContent = I18N[state.lang].webgpu_retry;
		retryBtn.addEventListener("click", () => {
			fb.hidden = true;
			void retryPreview3d();
		});
		fb.appendChild(retryBtn);
	}
	fb.hidden = false;
}

function handlePreview3dFault(reason) {
	const old = preview3d;
	preview3d = null;
	preview3dInitPromise = null;
	preview3dFailed = false;
	if (old) {
		try { old.free(); } catch {}
	}
	const detail = reason ? ` (${String(reason)})` : "";
	showPreview3dFallback(`${I18N[state.lang].webgpu_lost}${detail}`, true);
}

let retryPreview3d = async () => {};

function renderPreview3dFrame() {
	if (!preview3d || state.previewMode !== "3d") return;
	const fault = typeof preview3d.faultMessage === "function" ? preview3d.faultMessage() : null;
	if (fault) {
		handlePreview3dFault(fault);
		return;
	}
	try {
		preview3d.render();
	} catch (err) {
		handlePreview3dFault(err);
	}
}

function defaultShapeForDoc(doc) {
	return doc && doc.topology === "ribbon" && doc.ribbon_mode === "seamless-tile" ? "cylinder" : "plane";
}

function syncPreview3dShapeButtons() {
	for (const b of document.querySelectorAll("#shape-3d-group > button")) {
		b.setAttribute("aria-pressed", String(b.getAttribute("data-shape-3d") === state.preview3dShape));
	}
}

function syncLightAngleDisplay(deg) {
	const rounded = Math.round(Number(deg) || 0);
	const rng = $("rng-3d-light");
	const out = $("out-3d-light");
	if (rng) {
		rng.value = String(rounded);
		rng.setAttribute("aria-valuetext", `${rounded}°`);
	}
	if (out) {
		out.textContent = `${rounded}°`;
	}
}

function syncMannequinControls() {
	const pct = Math.round(Math.max(0, Math.min(1, Number(state.preview3dMannequinOpacity) || 0)) * 100);
	const rng = $("rng-3d-mannequin");
	const out = $("out-3d-mannequin");
	if (rng) {
		rng.value = String(pct);
		rng.setAttribute("aria-valuetext", `${pct}%`);
	}
	if (out) {
		out.textContent = `${pct}%`;
	}
	for (const b of document.querySelectorAll("#tone-3d-group > button")) {
		b.setAttribute("aria-pressed", String(b.getAttribute("data-mannequin-tone") === state.preview3dMannequinTone));
	}
}

function applyDefault3dShapeForDoc(doc) {
	if (!doc || state.preview3dManualShapeTopology === doc.topology) return;
	state.preview3dShape = defaultShapeForDoc(doc);
	syncPreview3dShapeButtons();
	if (preview3d) {
		preview3d.setShape(state.preview3dShape);
	}
}

async function getPreview3dRasterCanvas(docJson, doc) {
	const w = 1024;
	const h = 1024;
	const key = `${docJson}:${w}x${h}`;
	if (cachedPreview3dCanvas && cachedPreview3dKey === key) {
		return cachedPreview3dCanvas;
	}
	const svgOpts = {
		color_mode: "fixed-colors",
		background_hex: null,
		ribbon_three_periods: false,
		pixel_size: [w, h],
	};
	const canvas = await rasterizeSvgToCanvas(svgOpts, w, h);
	cachedPreview3dCanvas = canvas;
	cachedPreview3dKey = key;
	return canvas;
}

function schedulePreview3dTextureUpdate() {
	if (!preview3d || state.previewMode !== "3d") return;
	if (preview3dTimer) window.clearTimeout(preview3dTimer);
	preview3dTimer = window.setTimeout(async () => {
		preview3dTimer = 0;
		if (!preview3d || !state.engine || !activeDoc()) return;
		try {
			const doc = activeDoc();
			const isSeamless = doc.topology === "ribbon" && doc.ribbon_mode === "seamless-tile";
			const srcCanvas = await getPreview3dRasterCanvas(JSON.stringify(doc), doc);
			const sctx = srcCanvas.getContext("2d");
			const srcImg = sctx.getImageData(0, 0, srcCanvas.width, srcCanvas.height);
			preview3d.updateTexture(
				new Uint8Array(srcImg.data.buffer),
				srcCanvas.width,
				srcCanvas.height,
				isSeamless,
				state.unityNormalStrength,
			);
			renderPreview3dFrame();
		} catch {
			// Ignore transient scrub raster failure
		}
	}, 110);
}

/* --- 5. Layer List & Keyboard / Drag Reorder --- */

function motifSubtitle(layer) {
	const m = layer.motif;
	switch (m.engine) {
		case "typography":
			return `Typography "${m.text}" · ×${layer.divisions}`;
		case "tatting":
			return `Tatting (${m.kind}) · ×${layer.divisions}`;
		case "guilloche":
			return `Guilloché (${m.kind}) · ${m.lobes}`;
		case "emblem":
			return `Emblem (${m.primary}) · ×${layer.divisions}`;
		case "custom-path":
			return `Custom SVG Path · ×${layer.divisions}`;
		default:
			return `×${layer.divisions}`;
	}
}

function rebuildLayerList() {
	const listEl = $("layer-list");
	const doc = activeDoc();
	if (!state.engine || !doc) return;

	const swatches = JSON.parse(state.engine.renderSwatchesJson(JSON.stringify(doc)));
	listEl.innerHTML = "";

	doc.layers.forEach((layer, idx) => {
		const li = document.createElement("li");
		li.className = "layer-row";
		li.dataset.layerId = String(layer.id);
		li.dataset.hidden = String(!layer.visible);
		li.setAttribute("role", "option");
		li.setAttribute("tabindex", layer.id === state.selectedLayerId ? "0" : "-1");
		li.setAttribute("aria-selected", String(layer.id === state.selectedLayerId));

		const swatch = document.createElement("div");
		swatch.className = "layer-swatch";
		swatch.style.color = layer.color === "#1C202B" ? "#FFFFFF" : layer.color;
		swatch.innerHTML = swatches[String(layer.id)] || "";

		const meta = document.createElement("div");
		meta.className = "layer-meta";
		const title = document.createElement("span");
		title.className = "layer-title-line";
		title.textContent = `${idx + 1}. ${layer.name}`;
		const sub = document.createElement("span");
		sub.className = "layer-sub-line";
		sub.textContent = motifSubtitle(layer);
		meta.append(title, sub);

		const ctrls = document.createElement("div");
		ctrls.className = "layer-controls";

		const btnPin = document.createElement("button");
		btnPin.type = "button";
		btnPin.className = "layer-mini-btn";
		btnPin.setAttribute("aria-pressed", String(Boolean(layer.locked)));
		btnPin.title = state.lang === "ja" ? "層をピン固定（振直し保護）" : "Pin layer";
		btnPin.textContent = layer.locked ? "📌" : "📍";
		btnPin.addEventListener("click", (ev) => {
			ev.stopPropagation();
			commitMutation((d) => {
				const target = d.layers.find((x) => x.id === layer.id);
				if (target) target.locked = !target.locked;
			});
		});

		const btnVis = document.createElement("button");
		btnVis.type = "button";
		btnVis.className = "layer-mini-btn";
		btnVis.setAttribute("aria-pressed", String(layer.visible));
		btnVis.title = state.lang === "ja" ? "表示／非表示" : "Toggle visibility";
		btnVis.textContent = layer.visible ? "👁" : "–";
		btnVis.addEventListener("click", (ev) => {
			ev.stopPropagation();
			commitMutation((d) => {
				const target = d.layers.find((x) => x.id === layer.id);
				if (target) target.visible = !target.visible;
			});
		});

		const btnUp = document.createElement("button");
		btnUp.type = "button";
		btnUp.className = "layer-mini-btn";
		btnUp.disabled = idx === 0;
		btnUp.title = state.lang === "ja" ? "1つ上へ移動" : "Move layer up";
		btnUp.textContent = "↑";
		btnUp.addEventListener("click", (ev) => {
			ev.stopPropagation();
			moveLayerByOffset(layer.id, -1);
		});

		const btnDown = document.createElement("button");
		btnDown.type = "button";
		btnDown.className = "layer-mini-btn";
		btnDown.disabled = idx === doc.layers.length - 1;
		btnDown.title = state.lang === "ja" ? "1つ下へ移動" : "Move layer down";
		btnDown.textContent = "↓";
		btnDown.addEventListener("click", (ev) => {
			ev.stopPropagation();
			moveLayerByOffset(layer.id, 1);
		});

		ctrls.append(btnPin, btnVis, btnUp, btnDown);
		li.append(swatch, meta, ctrls);

		li.addEventListener("click", () => {
			selectLayer(layer.id, false);
		});

		li.addEventListener("keydown", (ev) => {
			if (ev.altKey && (ev.key === "ArrowUp" || ev.key === "ArrowDown")) {
				ev.preventDefault();
				moveLayerByOffset(layer.id, ev.key === "ArrowUp" ? -1 : 1, true);
			} else if (ev.key === "ArrowUp" && idx > 0) {
				ev.preventDefault();
				selectLayer(doc.layers[idx - 1].id, true);
			} else if (ev.key === "ArrowDown" && idx + 1 < doc.layers.length) {
				ev.preventDefault();
				selectLayer(doc.layers[idx + 1].id, true);
			}
		});

		listEl.appendChild(li);
	});

	$("btn-del-layer").disabled = doc.layers.length <= 1;
}

function selectLayer(layerId, focusRow = false) {
	state.selectedLayerId = layerId;
	for (const row of document.querySelectorAll(".layer-row")) {
		const isSel = Number(row.dataset.layerId) === layerId;
		row.setAttribute("aria-selected", String(isSel));
		row.setAttribute("tabindex", isSel ? "0" : "-1");
		if (isSel && focusRow) row.focus();
	}
	syncControlsFromDoc();
	scheduleRender(false);
}

function moveLayerByOffset(layerId, delta, restoreFocus = false) {
	commitMutation((d) => {
		const i = d.layers.findIndex((l) => l.id === layerId);
		const j = i + delta;
		if (i < 0 || j < 0 || j >= d.layers.length) return;
		const [item] = d.layers.splice(i, 1);
		d.layers.splice(j, 0, item);
		announce(state.lang === "ja" ? `${item.name} を ${j + 1} 番目へ移動しました` : `Moved ${item.name} to position ${j + 1}`);
	});
	if (restoreFocus) {
		const row = document.querySelector(`.layer-row[data-layer-id="${layerId}"]`);
		if (row) row.focus();
	}
}

/* --- 6. Syncing Inspector Controls <-> Active Document --- */

function updateTopologyLabels() {
	const doc = activeDoc();
	if (!doc) return;
	const t = I18N[state.lang];

	for (const btn of document.querySelectorAll("#topology-group > button")) {
		btn.setAttribute("aria-pressed", String(btn.dataset.topology === doc.topology));
	}

	const isRibbon = doc.topology === "ribbon";
	const isFrame = doc.topology === "frame";
	$("sec-topology-opts").hidden = !isRibbon && !isFrame;
	$("opts-ribbon").hidden = !isRibbon;
	$("opts-frame").hidden = !isFrame;
	$("row-ribbon-span").hidden = !(isRibbon && doc.ribbon_mode === "capped-divider");
	$("wrap-three-periods").hidden = !(isRibbon && doc.ribbon_mode === "seamless-tile");
	$("row-export-ribbon-scope").hidden = !(isRibbon && doc.ribbon_mode === "seamless-tile");

	$("row-mirror-toggle").hidden = isRibbon;
	$("row-frieze-select").hidden = !isRibbon;

	const rngRadius = $("rng-radius");
	if (doc.topology === "doily") {
		$("lbl-radius").textContent = t.lbl_radius_doily;
		rngRadius.min = "0";
		rngRadius.max = "440";
	} else if (isRibbon) {
		$("lbl-radius").textContent = t.lbl_radius_ribbon;
		rngRadius.min = "-130";
		rngRadius.max = "130";
	} else {
		$("lbl-radius").textContent = t.lbl_radius_frame;
		rngRadius.min = "-110";
		rngRadius.max = "110";
	}

	populateSizePresetsForTopology(doc);
}

function setPairedValue(baseId, val) {
	const rng = $(`rng-${baseId}`);
	const num = $(`num-${baseId}`);
	if (rng) rng.value = String(val);
	if (num) num.value = String(val);
}

function syncControlsFromDoc() {
	const doc = activeDoc();
	const layer = activeLayer(doc);
	if (!doc || !layer) return;

	updateTopologyLabels();

	const idx = doc.layers.findIndex((l) => l.id === layer.id);
	$("active-layer-num").textContent = `#${idx + 1}`;
	$("input-layer-name").value = layer.name;

	$("select-ribbon-mode").value = doc.ribbon_mode;
	setPairedValue("ribbon-span", doc.ribbon_span_periods);
	$("select-frame-aspect").value = doc.frame_aspect;

	setPairedValue("divisions", layer.divisions);
	setPairedValue("radius", Math.round(layer.radius));
	setPairedValue("scale", Number(layer.scale.toFixed(2)));
	$("chk-mirror").checked = Boolean(layer.mirror);
	$("select-frieze").value = layer.frieze || "hop";
	$("select-orientation").value = layer.orientation || "follow-symmetry";

	const eng = layer.motif.engine;
	$("select-engine").value = eng;
	for (const id of ["typography", "tatting", "guilloche", "emblem", "custom-path"]) {
		$(`engine-${id}`).hidden = id !== eng;
	}

	if (eng === "typography") {
		$("input-typo-text").value = layer.motif.text;
		ensureFontOptionExists(layer.motif.font_id);
		$("select-font").value = layer.motif.font_id;
	} else if (eng === "tatting") {
		$("select-tatting-kind").value = layer.motif.kind;
		setPairedValue("picots", layer.motif.picots);
		setPairedValue("openness", Number(layer.motif.openness.toFixed(2)));
	} else if (eng === "guilloche") {
		$("select-guilloche-kind").value = layer.motif.kind;
		setPairedValue("lobes", layer.motif.lobes);
		setPairedValue("modulation", Number(layer.motif.modulation.toFixed(2)));
		setPairedValue("harmonic", layer.motif.harmonic);
	} else if (eng === "emblem") {
		$("select-emblem-primary").value = layer.motif.primary;
		$("select-emblem-alt").value = layer.motif.alternate || "";
	} else if (eng === "custom-path") {
		$("textarea-custom-d").value = layer.motif.path_d;
		$("err-custom-d").hidden = true;
	}

	$("select-style").value = layer.style;
	setPairedValue("stroke-width", Number(layer.stroke_width.toFixed(1)));
	$("picker-thread-color").value = layer.color;
	$("input-thread-color").value = layer.color;
	setPairedValue("opacity", Number(layer.opacity.toFixed(2)));

	setPairedValue("rotate", Math.round(layer.local_rotate_deg || 0));
	setPairedValue("shift", Math.round(layer.tangential_shift || 0));
	setPairedValue("phase", Math.round(layer.phase_deg || 0));
	setPairedValue("aspect", Number((layer.aspect || 1).toFixed(2)));
	setPairedValue("skew", Math.round(layer.skew_x_deg || 0));
}

function ensureFontOptionExists(fontId) {
	const sel = $("select-font");
	if ([...sel.options].some((o) => o.value === fontId)) return;
	const opt = document.createElement("option");
	opt.value = fontId;
	opt.textContent = String(fontId).startsWith("local:awaiting")
		? `⏳ Local Font (${fontId.replace("local:", "")})`
		: fontId;
	sel.appendChild(opt);
}

/* --- 7. Export Preview, SVG, PNG/WebP Texture Channels, Print & Recipe Sharing --- */

function currentExportOptions() {
	const bgHex = state.exportBgMode === "solid" ? state.exportBgHex : null;
	return {
		color_mode: state.svgColorMode,
		background_hex: bgHex,
		ribbon_three_periods: Number(state.exportRibbonPeriods) === 3,
		pixel_size: [state.exportWidth, state.exportHeight],
	};
}

function isHighLuminanceHex(hex) {
	if (!/^#[0-9A-Fa-f]{6}$/.test(hex || "")) return false;
	const r = parseInt(hex.slice(1, 3), 16) / 255;
	const g = parseInt(hex.slice(3, 5), 16) / 255;
	const b = parseInt(hex.slice(5, 7), 16) / 255;
	return 0.2126 * r + 0.7152 * g + 0.0722 * b > 0.78;
}

function updateSeparationPillAndExportPreview() {
	const t = I18N[state.lang];
	const bInfo = BACKING_INFO[state.backing] || BACKING_INFO.navy;
	const bName = state.lang === "ja" ? bInfo.ja : bInfo.en;

	// Disable 1-shot backing color copy only when viewing transparency checker (which has no solid color)
	$("btn-copy-backing-color").disabled = !bInfo.hex;

	// Gentle inline action on the same status row when light threads are viewed on light backing (0px vertical stage shift!)
	const docObj = activeDoc();
	const lightBacking = state.backing === "ecru" || state.backing === "porcelain";
	const visibleLayers = docObj ? docObj.layers.filter((l) => l.visible) : [];
	const allLightThreads = visibleLayers.length > 0 && visibleLayers.every((l) => isHighLuminanceHex(l.color));
	$("btn-restore-navy-backing").hidden = !(lightBacking && allLightThreads);

	const isOpaqueMask = state.rasterChannel === "mask-white-on-black" || state.rasterChannel === "mask-black-on-white";
	const eName = isOpaqueMask
		? "Mask"
		: state.exportBgMode === "solid"
			? state.exportBgHex
			: t.transparent;

	$("separation-pill").textContent = t.sep_fmt(bName, eName);
	$("export-summary-badge").textContent = `${eName} · ${state.exportWidth}×${state.exportHeight}`;

	// Update primary raster button verb clearly ("透過PNGを保存" vs "PNGを保存" vs "WebPを保存")
	const fmtUpper = state.rasterFormat.toUpperCase();
	if (state.lang === "ja") {
		const prefix = state.exportBgMode === "transparent" && !isOpaqueMask ? "透過" : "";
		$("btn-download-raster").textContent = `${prefix}${fmtUpper}を保存 (.${state.rasterFormat})`;
	} else {
		const prefix = state.exportBgMode === "transparent" && !isOpaqueMask ? "Transparent " : "";
		$("btn-download-raster").textContent = `Save ${prefix}${fmtUpper} (.${state.rasterFormat})`;
	}

	if (!state.engine || !activeDoc()) return;
	const docJson = JSON.stringify(activeDoc());
	const svgMarkup = state.engine.renderExportSvg(docJson, JSON.stringify(currentExportOptions()));
	$("export-thumb-svg").innerHTML = svgMarkup;

	const slug = slugifyTitle(activeDoc().title);
	const snippet = LaceEngine.buildWebSnippet(docJson, `${slug}.svg`, JSON.stringify(state.svgColorMode));
	$("code-web-snippet").textContent = snippet;

	// Show pre-share notice if local font is active
	const usesLocal = activeDoc().layers.some((l) => l.motif.engine === "typography" && String(l.motif.font_id).startsWith("local:"));
	$("share-status-msg").textContent = usesLocal ? t.local_font_share_warn : "";

	// Update Unity package auto-wrap summary
	const isSeamless = activeDoc().topology === "ribbon" && activeDoc().ribbon_mode === "seamless-tile";
	$("unity-wrap-summary").textContent = isSeamless
		? t.unity_wrap_repeat(state.exportWidth, state.exportHeight)
		: t.unity_wrap_clamp(state.exportWidth, state.exportHeight);

	// Update VRoid Studio slot summary + live UV schematic preview
	const vp = state.vroidPlacement || "socks-thigh";
	$("vroid-slot-summary").textContent = vp.startsWith("innertop-")
		? t.vroid_slot_innertop
		: vp.startsWith("innerbottom-")
			? t.vroid_slot_innerbottom
			: t.vroid_slot_socks;
	$("row-vroid-repeats").hidden = vp === "innertop-chest-medallion";
	if (state.rightTab === "export") {
		scheduleVroidUvPreviewUpdate();
	}
}

function populateSizePresetsForTopology(doc) {
	const sel = $("select-size-preset");
	let presets;
	if (doc.topology === "ribbon") {
		presets = doc.ribbon_mode === "seamless-tile"
			? [
				["512×640", 512, 640, "1周期 標準タイル (512×640)"],
				["1024×1280", 1024, 1280, "1周期 高精細タイル (1024×1280)"],
				["1024×256", 1024, 256, "衣装UV帯 1K (1024×256)"],
				["2048×256", 2048, 256, "衣装UV帯 2K細帯 (2048×256)"],
				["2048×512", 2048, 512, "衣装UV帯 2K広帯 (2048×512)"],
			]
			: [
				["2048×512", 2048, 512, "章区切り標準 (2048×512)"],
				["3840×960", 3840, 960, "章区切り4K (3840×960)"],
			];
	} else if (doc.topology === "frame") {
		const aspectMap = {
			square: [["2048×2048", 2048, 2048, "正方形 2K (2048×2048)"], ["1024×1024", 1024, 1024, "正方形 1K (1024×1024)"]],
			card4x3: [["2400×1800", 2400, 1800, "4:3 カード 2.4K (2400×1800)"], ["1200×900", 1200, 900, "4:3 標準 (1200×900)"]],
			wide16x9: [["1920×1080", 1920, 1080, "16:9 FHD (1920×1080)"], ["3840×2160", 3840, 2160, "16:9 4K (3840×2160)"]],
			"book-portrait": [["1800×2544", 1800, 2544, "装丁A判縦 (1800×2544)"]],
		};
		presets = aspectMap[doc.frame_aspect] || aspectMap.card4x3;
	} else {
		presets = [
			["2048×2048", 2048, 2048, "2K 標準テクスチャー (2048×2048)"],
			["1024×1024", 1024, 1024, "1K 軽量デカール (1024×1024)"],
			["4096×4096", 4096, 4096, "4K 印刷・高精細 (4096×4096)"],
		];
	}

	const prevKey = `${state.exportWidth}×${state.exportHeight}`;
	sel.innerHTML = "";
	let matched = false;
	for (const [key, w, h, label] of presets) {
		const opt = document.createElement("option");
		opt.value = `${w}x${h}`;
		opt.textContent = label;
		if (key === prevKey) {
			opt.selected = true;
			matched = true;
		}
		sel.appendChild(opt);
	}
	const customOpt = document.createElement("option");
	customOpt.value = "custom";
	customOpt.textContent = state.lang === "ja" ? "カスタム寸法…" : "Custom Dimensions…";
	sel.appendChild(customOpt);

	if (!matched && state.lastAutoTopology !== `${doc.topology}:${doc.ribbon_mode}:${doc.frame_aspect}`) {
		const [, w0, h0] = presets[0];
		state.exportWidth = w0;
		state.exportHeight = h0;
		$("num-export-w").value = String(w0);
		$("num-export-h").value = String(h0);
		sel.value = `${w0}x${h0}`;
	} else if (!matched) {
		sel.value = "custom";
	}
	state.lastAutoTopology = `${doc.topology}:${doc.ribbon_mode}:${doc.frame_aspect}`;
}

function slugifyTitle(title) {
	return (title || "lace-design")
		.toLowerCase()
		.replace(/[^a-z0-9]+/g, "-")
		.replace(/^-+|-+$/g, "") || "lace-design";
}

function triggerDownload(blob, filename) {
	const url = URL.createObjectURL(blob);
	const a = document.createElement("a");
	a.href = url;
	a.download = filename;
	document.body.appendChild(a);
	a.click();
	a.remove();
	setTimeout(() => URL.revokeObjectURL(url), 1500);
}

async function rasterizeSvgToCanvas(opts, w, h) {
	const svgStr = state.engine.renderExportSvg(JSON.stringify(activeDoc()), JSON.stringify(opts));
	const svgBlob = new Blob([svgStr], { type: "image/svg+xml;charset=utf-8" });
	const svgUrl = URL.createObjectURL(svgBlob);
	try {
		const img = new Image();
		img.decoding = "async";
		await new Promise((resolve, reject) => {
			img.onload = resolve;
			img.onerror = reject;
			img.src = svgUrl;
		});
		const canvas = document.createElement("canvas");
		canvas.width = w;
		canvas.height = h;
		const ctx = canvas.getContext("2d");
		ctx.clearRect(0, 0, w, h);
		ctx.drawImage(img, 0, 0, w, h);
		return canvas;
	} finally {
		URL.revokeObjectURL(svgUrl);
	}
}

function confirmExportIfMissingAssets() {
	if (!state.lastMissingAssets || state.lastMissingAssets.length === 0) return true;
	const names = state.lastMissingAssets.map((m) => m.layer_name).join(", ");
	return window.confirm(I18N[state.lang].export_missing_confirm(names));
}

async function downloadRasterImage() {
	if (!state.engine || !activeDoc()) return;
	if (!confirmExportIfMissingAssets()) return;
	const w = Math.max(64, Math.min(8192, Math.round(Number($("num-export-w").value) || 2048)));
	const h = Math.max(64, Math.min(8192, Math.round(Number($("num-export-h").value) || 2048)));
	if (w * h > MAX_RASTER_PIXELS) {
		alert("Pixel count exceeds 32 MP browser Canvas limit.");
		return;
	}
	state.exportWidth = w;
	state.exportHeight = h;

	const opts = {
		color_mode: state.rasterChannel,
		background_hex: state.exportBgMode === "solid" ? state.exportBgHex : null,
		ribbon_three_periods: Number(state.exportRibbonPeriods) === 3,
		pixel_size: [w, h],
	};
	const canvas = await rasterizeSvgToCanvas(opts, w, h);
	const mime = state.rasterFormat === "webp" ? "image/webp" : "image/png";
	const blob = await new Promise((resolve) => canvas.toBlob(resolve, mime, 0.95));
	if (blob) {
		const slug = slugifyTitle(activeDoc().title);
		triggerDownload(blob, `${slug}-${w}x${h}.${state.rasterFormat}`);
	}
}

async function downloadUnityPackage() {
	if (!state.engine || !activeDoc()) return;
	if (!confirmExportIfMissingAssets()) return;
	const t = I18N[state.lang];
	const btn = $("btn-download-unity");
	const statusEl = $("unity-export-status");
	statusEl.classList.remove("is-error");
	statusEl.textContent = t.unity_building;
	btn.disabled = true;

	try {
		const w = Math.max(64, Math.min(4096, Math.round(Number($("num-export-w").value) || 2048)));
		const h = Math.max(64, Math.min(4096, Math.round(Number($("num-export-h").value) || 2048)));
		if (w * h > MAX_RASTER_PIXELS) {
			throw new Error("Pixel count exceeds 32 MP browser Canvas limit.");
		}
		state.exportWidth = w;
		state.exportHeight = h;

		// Always export exact 1-period transparent RGBA for Unity package textures
		const svgOpts = {
			color_mode: state.unityAlbedoMode,
			background_hex: null,
			ribbon_three_periods: false,
			pixel_size: [w, h],
		};
		const canvas = await rasterizeSvgToCanvas(svgOpts, w, h);
		const ctx = canvas.getContext("2d");
		const imgData = ctx.getImageData(0, 0, w, h);
		const rgbaBytes = new Uint8Array(imgData.data.buffer);

		const doc = activeDoc();
		const slug = slugifyTitle(doc.title);
		const unityOpts = {
			slug,
			material_preset: state.unityMaterialPreset,
			include_normal_map: state.unityIncludeNormal,
			normal_strength: state.unityNormalStrength,
		};
		const pkgBytes = await runPackageBuildInWorker("unity", JSON.stringify(doc), JSON.stringify(unityOpts), rgbaBytes, w, h);
		const fileName = `Lace_${slug}.unitypackage`;
		triggerDownload(new Blob([pkgBytes], { type: "application/gzip" }), fileName);

		const isSeamless = doc.topology === "ribbon" && doc.ribbon_mode === "seamless-tile";
		const wrapText = isSeamless ? "U:Repeat / V:Clamp" : "U/V:Clamp";
		const assetCount = state.unityIncludeNormal ? 6 : 4;
		const kb = Math.max(1, Math.round(pkgBytes.byteLength / 1024));
		statusEl.textContent = t.unity_done(fileName, kb, assetCount, wrapText);
	} catch (err) {
		statusEl.classList.add("is-error");
		statusEl.textContent = t.unity_error(String(err));
	} finally {
		btn.disabled = false;
	}
}

async function downloadVroidCustomItem() {
	if (!state.engine || !activeDoc()) return;
	if (!confirmExportIfMissingAssets()) return;
	const t = I18N[state.lang];
	const btn = $("btn-download-vroid");
	const statusEl = $("vroid-export-status");
	statusEl.classList.remove("is-error");
	statusEl.textContent = t.vroid_building;
	btn.disabled = true;

	try {
		const doc = activeDoc();
		const isRibbon = doc.topology === "ribbon" && doc.ribbon_mode === "seamless-tile";
		const srcW = isRibbon ? 512 : 768;
		const srcH = isRibbon ? 640 : 768;

		const svgOpts = {
			color_mode: "fixed-colors",
			background_hex: null,
			ribbon_three_periods: false,
			pixel_size: [srcW, srcH],
		};
		const canvas = await rasterizeSvgToCanvas(svgOpts, srcW, srcH);
		const ctx = canvas.getContext("2d");
		const imgData = ctx.getImageData(0, 0, srcW, srcH);
		const rgbaBytes = new Uint8Array(imgData.data.buffer);

		const slug = slugifyTitle(doc.title);
		const placement = state.vroidPlacement || "socks-thigh";
		const vroidOpts = {
			slug,
			display_name: doc.title || "U.N. Lace",
			placement,
			repeat_x: state.vroidRepeats,
			y_offset_px: state.vroidYOffset,
			x_offset_px: state.vroidXOffset,
			band_scale: state.vroidBandScale,
		};
		const bytes = await runPackageBuildInWorker("vroid", JSON.stringify(doc), JSON.stringify(vroidOpts), rgbaBytes, srcW, srcH);
		const fileName = `Lace_${slug}_${placement}.vroidcustomitem`;
		triggerDownload(new Blob([bytes], { type: "application/octet-stream" }), fileName);

		const slotLabel = placement.startsWith("innertop-")
			? "InnerTop / N00"
			: placement.startsWith("innerbottom-")
				? "InnerBottom / N00"
				: "Socks / N00";
		const kb = Math.max(1, Math.round(bytes.byteLength / 1024));
		statusEl.textContent = t.vroid_done(fileName, kb, slotLabel);
	} catch (err) {
		statusEl.classList.add("is-error");
		statusEl.textContent = t.vroid_error(String(err));
	} finally {
		btn.disabled = false;
	}
}

/* --- 8. Event Wiring & Initialization --- */

function populatePresetDropdown() {
	const sel = $("select-preset");
	if (!state.engine) return;
	const prev = sel.value;
	const list = JSON.parse(LaceEngine.presetListJson());
	sel.innerHTML = "";
	for (const p of list) {
		const opt = document.createElement("option");
		opt.value = p.id;
		opt.textContent = state.lang === "ja" ? p.title_ja : p.title_en;
		sel.appendChild(opt);
	}
	if (prev && [...sel.options].some((o) => o.value === prev)) {
		sel.value = prev;
	}
}

function wirePairedNumeric(baseId, applyToLayerFn) {
	const rng = $(`rng-${baseId}`);
	const num = $(`num-${baseId}`);

	const onInput = (rawVal, sourceEl) => {
		const parsed = Number(rawVal);
		if (!Number.isFinite(parsed)) return;
		if (sourceEl === rng && num) num.value = String(parsed);
		if (sourceEl === num && rng) rng.value = String(parsed);
		updateDraft((doc) => {
			const layer = activeLayer(doc);
			if (layer) applyToLayerFn(layer, parsed, doc);
		});
	};

	for (const el of [rng, num]) {
		if (!el) continue;
		el.addEventListener("pointerdown", beginScrub);
		el.addEventListener("focus", beginScrub);
		el.addEventListener("input", () => onInput(el.value, el));
		el.addEventListener("change", commitScrub);
		el.addEventListener("pointercancel", cancelScrub);
	}
}

async function loadLocalFontFile(file) {
	if (!file || !state.engine) return;
	const buf = new Uint8Array(await file.arrayBuffer());
	const cleanLabel = file.name.replace(/\.[^.]+$/, "").slice(0, 32) || `LocalFont-${state.localFontCounter}`;
	const fontId = `local:user-${state.localFontCounter++}`;
	try {
		state.engine.registerFont(fontId, cleanLabel, true, buf);
		const sel = $("select-font");
		const opt = document.createElement("option");
		opt.value = fontId;
		opt.textContent = `${cleanLabel} (Local)`;
		sel.appendChild(opt);

		commitMutation((doc) => {
			const current = activeLayer(doc);
			const advanceToNextAwaiting = () => {
				const nextWait = doc.layers.find(
					(l) => l.motif.engine === "typography" && String(l.motif.font_id).startsWith("local:awaiting"),
				);
				if (nextWait) {
					state.selectedLayerId = nextWait.id;
				}
			};
			// Case 1: Selected layer is awaiting a specific local font slot (e.g. "local:awaiting-1")
			// -> Resolve ONLY layers sharing that exact slot; keep other awaiting slots ("local:awaiting-2") waiting!
			if (current && current.motif.engine === "typography" && String(current.motif.font_id).startsWith("local:awaiting")) {
				const targetSlot = current.motif.font_id;
				for (const l of doc.layers) {
					if (l.motif.engine === "typography" && l.motif.font_id === targetSlot) {
						l.motif.font_id = fontId;
					}
				}
				advanceToNextAwaiting();
				return;
			}
			// Case 2: Selected layer is non-typography (or already has a font), while another layer is awaiting a local font
			// -> Never overwrite a non-typography layer into typography!
			if (current && current.motif.engine === "typography") {
				current.motif.font_id = fontId;
				return;
			}
			const firstAwaiting = doc.layers.find(
				(l) => l.motif.engine === "typography" && String(l.motif.font_id).startsWith("local:awaiting"),
			);
			if (firstAwaiting) {
				const targetSlot = firstAwaiting.motif.font_id;
				for (const l of doc.layers) {
					if (l.motif.engine === "typography" && l.motif.font_id === targetSlot) {
						l.motif.font_id = fontId;
					}
				}
				advanceToNextAwaiting();
			}
		});
	} catch (err) {
		alert(`Font parse error: ${err}`);
	}
}

function setRightTab(tab) {
	state.rightTab = tab === "export" ? "export" : "tune";
	$("tab-btn-tune").setAttribute("aria-selected", String(state.rightTab === "tune"));
	$("tab-btn-export").setAttribute("aria-selected", String(state.rightTab === "export"));
	$("panel-tune").hidden = state.rightTab !== "tune";
	$("panel-export").hidden = state.rightTab !== "export";
	if (state.rightTab === "export") {
		updateSeparationPillAndExportPreview();
	}
}

function setMobileTab(tab) {
	state.mobileTab = tab;
	$("workspace").dataset.mobileTab = tab;
	for (const btn of document.querySelectorAll(".dock-tab")) {
		btn.setAttribute("aria-pressed", String(btn.dataset.mobileTab === tab));
	}
	if (tab === "tune" || tab === "export") {
		setRightTab(tab);
	}
}

function wireEvents() {
	// Theme buttons with preserveThemeEdit on mousedown
	for (const btn of document.querySelectorAll("#theme-group > button")) {
		btn.addEventListener("mousedown", preserveThemeEdit);
		btn.addEventListener("click", () => applyAppearance(btn.dataset.themePref, true));
	}
	if (window.matchMedia) {
		const onSchemeChange = () => {
			if (state.themePref === null || state.themePref === "system") {
				applyAppearance(state.themePref, false);
			}
		};
		window.matchMedia("(prefers-color-scheme: light)").addEventListener("change", onSchemeChange);
		window.matchMedia("(prefers-color-scheme: dark)").addEventListener("change", onSchemeChange);
	}

	// Language toggle
	$("btn-lang").addEventListener("click", () => {
		applyLanguage(state.lang === "ja" ? "en" : "ja", true);
		rebuildLayerList();
	});

	// Topology switcher (transforms active design across Doily / Ribbon / Frame!)
	for (const btn of document.querySelectorAll("#topology-group > button")) {
		btn.addEventListener("click", () => {
			const topo = btn.dataset.topology;
			commitMutation((doc) => {
				if (doc.topology === topo) return;
				const prevTopo = doc.topology;
				doc.topology = topo;
				// Gently adapt radii when jumping between centered Doily (0..420) and Ribbon/Frame offsets (-100..100)
				doc.layers.forEach((l, idx) => {
					if (prevTopo === "doily" && topo !== "doily" && l.radius > 130) {
						const span = doc.layers.length > 1 ? idx / (doc.layers.length - 1) : 0.5;
						l.radius = Math.round(-75 + span * 150);
						if (topo === "ribbon") l.divisions = Math.max(1, Math.min(4, Math.round(l.divisions / 6)));
						if (topo === "frame") l.divisions = Math.max(4, Math.min(10, Math.round(l.divisions / 2)));
					} else if (prevTopo !== "doily" && topo === "doily" && l.radius < 35) {
						const span = doc.layers.length > 1 ? idx / (doc.layers.length - 1) : 0.5;
						l.radius = Math.round(85 + span * 295);
						l.divisions = Math.max(8, l.divisions * 4);
					}
				});
			});
			applyDefault3dShapeForDoc(activeDoc());
		});
	}

	// Preset load (pushState history for distinct preset navigation)
	$("select-preset").addEventListener("change", (ev) => {
		const id = ev.target.value;
		const nextDoc = JSON.parse(LaceEngine.presetDocJson(id));
		const beforeJson = JSON.stringify(state.committedDoc);
		state.committedDoc = nextDoc;
		state.draftDoc = null;
		state.bootNotice = null;
		state.selectedLayerId = nextDoc.layers[0]?.id ?? null;
		pushUndoSnapshot(beforeJson);
		if (window.location.hash) {
			window.history.pushState(null, "", window.location.pathname);
		}
		applyDefault3dShapeForDoc(nextDoc);
		syncControlsFromDoc();
		rebuildLayerList();
		scheduleRender(true);
	});

	// Borrow menu
	const borrowBtn = $("btn-borrow-toggle");
	const borrowMenu = $("borrow-menu");
	borrowBtn.addEventListener("click", () => {
		const open = borrowMenu.hidden;
		borrowMenu.hidden = !open;
		borrowBtn.setAttribute("aria-expanded", String(open));
	});
	document.addEventListener("click", (ev) => {
		if (!borrowMenu.hidden && !ev.target.closest(".dropdown-wrap")) {
			borrowMenu.hidden = true;
			borrowBtn.setAttribute("aria-expanded", "false");
		}
	});
	$("btn-borrow-palette").addEventListener("click", () => {
		borrowMenu.hidden = true;
		const pid = $("select-preset").value;
		const mixed = JSON.parse(LaceEngine.borrowPresetJson(JSON.stringify(state.committedDoc), pid, "palette"));
		commitMutation((d) => Object.assign(d, mixed));
	});
	$("btn-borrow-border").addEventListener("click", () => {
		borrowMenu.hidden = true;
		const pid = $("select-preset").value;
		const mixed = JSON.parse(LaceEngine.borrowPresetJson(JSON.stringify(state.committedDoc), pid, "border"));
		commitMutation((d) => Object.assign(d, mixed));
	});

	// Randomize unlocked layers
	$("btn-randomize").addEventListener("click", () => {
		const seed = Math.floor(Date.now() % 1_000_000_000) + Math.floor(Math.random() * 9999);
		const rolled = JSON.parse(LaceEngine.randomizeDocJson(JSON.stringify(state.committedDoc), seed));
		commitMutation((d) => Object.assign(d, rolled));
	});

	// Undo / Redo + global Escape & Ctrl+Z/Y
	$("btn-undo").addEventListener("click", performUndo);
	$("btn-redo").addEventListener("click", performRedo);
	document.addEventListener("keydown", (ev) => {
		if (state.isComposing || ev.isComposing) return;
		if (ev.key === "Escape") {
			if (!borrowMenu.hidden) {
				borrowMenu.hidden = true;
				borrowBtn.setAttribute("aria-expanded", "false");
				borrowBtn.focus();
				return;
			}
			if (cancelScrub()) {
				ev.preventDefault();
			}
			return;
		}
		const mod = ev.ctrlKey || ev.metaKey;
		if (mod && !ev.target.matches("input[type='text'], textarea")) {
			if (ev.key.toLowerCase() === "z" && !ev.shiftKey) {
				ev.preventDefault();
				performUndo();
			} else if (ev.key.toLowerCase() === "y" || (ev.key.toLowerCase() === "z" && ev.shiftKey)) {
				ev.preventDefault();
				performRedo();
			}
		}
	});

	// Layer Add / Duplicate / Delete
	$("btn-add-layer").addEventListener("click", () => {
		commitMutation((d) => {
			if (d.layers.length >= 24) return;
			const id = d.next_layer_id++;
			d.layers.push({
				id,
				name: `Layer ${d.layers.length + 1}`,
				visible: true,
				locked: false,
				motif: { engine: "tatting", kind: "tatting-ring", picots: 7, openness: 0.9 },
				divisions: d.topology === "doily" ? 12 : 2,
				mirror: true,
				frieze: "hop",
				orientation: "follow-symmetry",
				radius: d.topology === "doily" ? 240 : 0,
				tangential_shift: 0,
				phase_deg: 0,
				local_rotate_deg: 0,
				scale: 0.95,
				aspect: 1.0,
				skew_x_deg: 0,
				style: "stroked",
				stroke_width: 1.8,
				color: "#FFFFFF",
				opacity: 0.95,
			});
			state.selectedLayerId = id;
		});
	});
	$("btn-dup-layer").addEventListener("click", () => {
		commitMutation((d) => {
			if (d.layers.length >= 24) return;
			const src = activeLayer(d);
			if (!src) return;
			const copy = JSON.parse(JSON.stringify(src));
			copy.id = d.next_layer_id++;
			copy.name = `${src.name} Copy`;
			copy.locked = false;
			if (d.topology === "doily") copy.radius = Math.min(430, copy.radius + 36);
			const idx = d.layers.findIndex((l) => l.id === src.id);
			d.layers.splice(idx + 1, 0, copy);
			state.selectedLayerId = copy.id;
		});
	});
	$("btn-del-layer").addEventListener("click", () => {
		commitMutation((d) => {
			if (d.layers.length <= 1) return;
			const idx = d.layers.findIndex((l) => l.id === state.selectedLayerId);
			if (idx >= 0) {
				d.layers.splice(idx, 1);
				state.selectedLayerId = d.layers[Math.max(0, idx - 1)].id;
			}
		});
	});

	// SVG Canvas Click Selection (syncs selection WITHOUT stealing keyboard focus!)
	$("lace-svg").addEventListener("click", (ev) => {
		const pathEl = ev.target.closest(".lace-layer-path");
		if (!pathEl) return;
		const lid = Number(pathEl.dataset.layerId);
		if (Number.isFinite(lid) && lid !== state.selectedLayerId) {
			selectLayer(lid, false);
		}
	});

	// Preview Backing Chips (Display Only!) + 1-tap restore to Navy when viewing white thread on light cloth
	const setPreviewBacking = (backingKey) => {
		state.backing = backingKey;
		$("stage-viewport").dataset.backing = state.backing;
		for (const c of document.querySelectorAll(".backing-chip")) {
			c.setAttribute("aria-pressed", String(c.dataset.backing === backingKey));
		}
		if (preview3d) {
			const info = BACKING_INFO[backingKey];
			preview3d.setBackingHex(info && info.hex ? info.hex : "#101829");
			renderPreview3dFrame();
		}
		updateSeparationPillAndExportPreview();
	};
	for (const chip of document.querySelectorAll(".backing-chip")) {
		chip.addEventListener("click", () => setPreviewBacking(chip.dataset.backing));
	}
	$("btn-restore-navy-backing").addEventListener("click", () => setPreviewBacking("navy"));

	// 2D Design / 3D Try-On Mode Switcher (Pure Safe Rust wgpu 31 + WGSL WebGPU, zero WebGL fallback)
	const ensurePreview3d = async () => {
		if (preview3d) return preview3d;
		if (preview3dFailed) return null;
		const fb = $("stage-3d-fallback");
		if (typeof navigator === "undefined" || !navigator.gpu) {
			preview3dFailed = true;
			showPreview3dFallback(I18N[state.lang].webgpu_unavailable, false);
			return null;
		}
		if (!preview3dInitPromise) {
			const canvas = $("lace-3d-canvas");
			const rect = canvas.getBoundingClientRect();
			const dpr = Math.min(window.devicePixelRatio || 1, 2);
			canvas.width = Math.max(1, Math.round((rect.width || 600) * dpr));
			canvas.height = Math.max(1, Math.round((rect.height || 360) * dpr));
			preview3dInitPromise = LacePreview3d.create(canvas)
				.then((renderer) => {
					preview3d = renderer;
					fb.hidden = true;
					const info = BACKING_INFO[state.backing];
					preview3d.setBackingHex(info && info.hex ? info.hex : "#101829");
					preview3d.setShape(state.preview3dShape);
					preview3d.setLightDeg(state.preview3dLightDeg);
					preview3d.setMannequinOpacity(state.preview3dMannequinOpacity);
					preview3d.setMannequinTone(state.preview3dMannequinTone);
					const gpuDevice = canvas.getContext("webgpu")?.getConfiguration?.()?.device;
					if (gpuDevice?.lost) {
						gpuDevice.lost.then((lostInfo) => {
							if (preview3d !== renderer) return;
							if (lostInfo?.reason === "destroyed") return;
							handlePreview3dFault(lostInfo?.message || lostInfo?.reason || "lost");
						});
					}
					return renderer;
				})
				.catch((err) => {
					preview3dFailed = true;
					preview3dInitPromise = null;
					showPreview3dFallback(`${I18N[state.lang].webgpu_unavailable} (${String(err)})`, true);
					return null;
				});
		}
		return preview3dInitPromise;
	};
	retryPreview3d = async () => {
		preview3dFailed = false;
		const r = await ensurePreview3d();
		if (r) {
			resizePreview3dCanvas();
			schedulePreview3dTextureUpdate();
		}
	};
	const setPreviewMode = async (mode) => {
		state.previewMode = mode === "3d" ? "3d" : "2d";
		const is3d = state.previewMode === "3d";
		for (const btn of document.querySelectorAll("#stage-mode-group > button")) {
			btn.setAttribute("aria-pressed", String(btn.dataset.stageMode === state.previewMode));
		}
		$("stage-canvas-wrap").hidden = is3d;
		$("stage-3d-wrap").hidden = !is3d;
		$("wrap-unit-guide").hidden = is3d;
		if (is3d) {
			applyDefault3dShapeForDoc(activeDoc());
			const r = await ensurePreview3d();
			if (r) {
				resizePreview3dCanvas();
				preview3d.setShape(state.preview3dShape);
				preview3d.setLightDeg(state.preview3dLightDeg);
				preview3d.setMannequinOpacity(state.preview3dMannequinOpacity);
				preview3d.setMannequinTone(state.preview3dMannequinTone);
				syncPreview3dShapeButtons();
				syncLightAngleDisplay(state.preview3dLightDeg);
				syncMannequinControls();
				schedulePreview3dTextureUpdate();
			}
		}
	};
	for (const btn of document.querySelectorAll("#stage-mode-group > button")) {
		btn.addEventListener("click", () => { void setPreviewMode(btn.dataset.stageMode); });
	}
	const c3d = $("lace-3d-canvas");
	const updateDraggingClass = () => {
		c3d.classList.toggle("is-dragging", active3dPointers.size > 0);
	};
	c3d.addEventListener("contextmenu", (ev) => {
		ev.preventDefault();
	});
	c3d.addEventListener("auxclick", (ev) => {
		if (ev.button === 1) ev.preventDefault();
	});
	c3d.addEventListener("pointerdown", (ev) => {
		if (ev.button === 1 || ev.button === 2) ev.preventDefault();
		if (ev.button === 1 && preview3d) {
			const now = performance.now();
			if (now - last3dMiddlePress <= 300) {
				last3dMiddlePress = 0;
				preview3d.resetPan();
				renderPreview3dFrame();
				return;
			}
			last3dMiddlePress = now;
		}
		active3dPointers.set(ev.pointerId, {
			x: ev.clientX,
			y: ev.clientY,
			button: ev.button,
			shiftKey: ev.shiftKey,
		});
		updateDraggingClass();
		try { c3d.setPointerCapture(ev.pointerId); } catch {}
	});
	c3d.addEventListener("pointermove", (ev) => {
		const prev = active3dPointers.get(ev.pointerId);
		if (!prev || !preview3d) return;
		if (active3dPointers.size === 1) {
			const dx = ev.clientX - prev.x;
			const dy = ev.clientY - prev.y;
			prev.x = ev.clientX;
			prev.y = ev.clientY;
			if (prev.button === 1 || (prev.button === 0 && prev.shiftKey)) {
				preview3d.panBy(dx, dy);
			} else {
				preview3d.dragBy(dx, dy);
			}
			renderPreview3dFrame();
		} else if (active3dPointers.size === 2) {
			const entries = [...active3dPointers.entries()];
			const other = entries.find(([id]) => id !== ev.pointerId)?.[1];
			if (!other) return;
			const prevDist = Math.hypot(prev.x - other.x, prev.y - other.y);
			const prevMidX = (prev.x + other.x) * 0.5;
			const prevMidY = (prev.y + other.y) * 0.5;
			prev.x = ev.clientX;
			prev.y = ev.clientY;
			const currDist = Math.hypot(prev.x - other.x, prev.y - other.y);
			const currMidX = (prev.x + other.x) * 0.5;
			const currMidY = (prev.y + other.y) * 0.5;
			if (prevDist > 1 && currDist > 1) {
				preview3d.zoomScale(prevDist / currDist);
			}
			preview3d.panBy(currMidX - prevMidX, currMidY - prevMidY);
			renderPreview3dFrame();
		}
	});
	const endDrag3d = (ev) => {
		active3dPointers.delete(ev.pointerId);
		updateDraggingClass();
	};
	c3d.addEventListener("pointerup", endDrag3d);
	c3d.addEventListener("pointercancel", endDrag3d);
	c3d.addEventListener("lostpointercapture", endDrag3d);
	c3d.addEventListener("wheel", (ev) => {
		ev.preventDefault();
		if (!preview3d) return;
		const mult = ev.deltaMode === 1 ? 16 : ev.deltaMode === 2 ? 120 : 1;
		preview3d.zoomBy(ev.deltaY * mult);
		renderPreview3dFrame();
	}, { passive: false });
	c3d.addEventListener("dblclick", () => {
		state.preview3dLightDeg = 42;
		syncLightAngleDisplay(42);
		if (preview3d) {
			preview3d.resetView();
			renderPreview3dFrame();
		}
	});
	for (const btn of document.querySelectorAll("#shape-3d-group > button")) {
		btn.addEventListener("click", () => {
			state.preview3dManualShapeTopology = activeDoc()?.topology || null;
			state.preview3dShape = btn.getAttribute("data-shape-3d") || "cylinder";
			syncPreview3dShapeButtons();
			if (preview3d) {
				resizePreview3dCanvas();
				preview3d.setShape(state.preview3dShape);
				renderPreview3dFrame();
			}
		});
	}
	$("rng-3d-light").addEventListener("input", (ev) => {
		state.preview3dLightDeg = Number(ev.target.value) || 0;
		syncLightAngleDisplay(state.preview3dLightDeg);
		if (preview3d) {
			preview3d.setLightDeg(state.preview3dLightDeg);
			renderPreview3dFrame();
		}
	});
	$("rng-3d-mannequin").addEventListener("input", (ev) => {
		const pct = Math.max(0, Math.min(100, Math.round(Number(ev.target.value) || 0)));
		state.preview3dMannequinOpacity = pct / 100;
		syncMannequinControls();
		if (preview3d) {
			preview3d.setMannequinOpacity(state.preview3dMannequinOpacity);
			renderPreview3dFrame();
		}
	});
	for (const btn of document.querySelectorAll("#tone-3d-group > button")) {
		btn.addEventListener("click", () => {
			const tone = btn.getAttribute("data-mannequin-tone") === "skin" ? "skin" : "torso";
			state.preview3dMannequinTone = tone;
			syncMannequinControls();
			if (preview3d) {
				preview3d.setMannequinTone(tone);
				renderPreview3dFrame();
			}
		});
	}
	$("btn-3d-reset").addEventListener("click", () => {
		state.preview3dLightDeg = 42;
		syncLightAngleDisplay(42);
		if (preview3d) {
			preview3d.resetView();
			renderPreview3dFrame();
		}
	});
	window.addEventListener("resize", () => {
		if (preview3d && state.previewMode === "3d") {
			resizePreview3dCanvas();
			renderPreview3dFrame();
		}
	});

	// Stage Guides & Fixed-Position Zoom
	$("chk-unit-guide").addEventListener("change", (ev) => {
		state.showUnitGuide = ev.target.checked;
		scheduleRender(false);
	});
	$("chk-three-periods").addEventListener("change", (ev) => {
		state.ribbonThreePeriodsPreview = ev.target.checked;
		scheduleRender(false);
	});
	const setZoom = (z) => {
		state.zoom = Math.max(0.5, Math.min(3.0, Math.round(z * 100) / 100));
		$("btn-zoom-reset").textContent = `${Math.round(state.zoom * 100)}%`;
		scheduleRender(false);
	};
	$("btn-zoom-out").addEventListener("click", () => setZoom(state.zoom - 0.25));
	$("btn-zoom-in").addEventListener("click", () => setZoom(state.zoom + 0.25));
	$("btn-zoom-reset").addEventListener("click", () => setZoom(1.0));

	// Right & Mobile Tabs
	$("tab-btn-tune").addEventListener("click", () => setRightTab("tune"));
	$("tab-btn-export").addEventListener("click", () => setRightTab("export"));
	for (const mBtn of document.querySelectorAll(".dock-tab")) {
		mBtn.addEventListener("click", () => setMobileTab(mBtn.dataset.mobileTab));
	}

	// IME-safe text inputs
	for (const txtId of ["input-layer-name", "input-typo-text"]) {
		const el = $(txtId);
		el.addEventListener("compositionstart", () => { state.isComposing = true; });
		el.addEventListener("compositionend", () => {
			state.isComposing = false;
			el.dispatchEvent(new Event("input"));
		});
	}
	$("input-layer-name").addEventListener("focus", beginScrub);
	$("input-layer-name").addEventListener("input", (ev) => {
		if (state.isComposing) return;
		updateDraft((d) => {
			const l = activeLayer(d);
			if (l) l.name = ev.target.value;
		});
	});
	$("input-layer-name").addEventListener("change", commitScrub);

	// Topology sub-options
	$("select-ribbon-mode").addEventListener("change", (ev) => {
		commitMutation((d) => { d.ribbon_mode = ev.target.value; });
	});
	wirePairedNumeric("ribbon-span", (_l, val, doc) => { doc.ribbon_span_periods = Math.round(val); });
	$("select-frame-aspect").addEventListener("change", (ev) => {
		commitMutation((d) => { d.frame_aspect = ev.target.value; });
	});

	// Primary & Transform Paired Numerics
	wirePairedNumeric("divisions", (l, v) => { l.divisions = Math.round(v); });
	wirePairedNumeric("radius", (l, v) => { l.radius = v; });
	wirePairedNumeric("scale", (l, v) => { l.scale = v; });
	wirePairedNumeric("picots", (l, v) => { if (l.motif.engine === "tatting") l.motif.picots = Math.round(v); });
	wirePairedNumeric("openness", (l, v) => { if (l.motif.engine === "tatting") l.motif.openness = v; });
	wirePairedNumeric("lobes", (l, v) => { if (l.motif.engine === "guilloche") l.motif.lobes = Math.round(v); });
	wirePairedNumeric("modulation", (l, v) => { if (l.motif.engine === "guilloche") l.motif.modulation = v; });
	wirePairedNumeric("harmonic", (l, v) => { if (l.motif.engine === "guilloche") l.motif.harmonic = Math.round(v); });
	wirePairedNumeric("stroke-width", (l, v) => { l.stroke_width = v; });
	wirePairedNumeric("opacity", (l, v) => { l.opacity = v; });
	wirePairedNumeric("rotate", (l, v) => { l.local_rotate_deg = v; });
	wirePairedNumeric("shift", (l, v) => { l.tangential_shift = v; });
	wirePairedNumeric("phase", (l, v) => { l.phase_deg = v; });
	wirePairedNumeric("aspect", (l, v) => { l.aspect = v; });
	wirePairedNumeric("skew", (l, v) => { l.skew_x_deg = v; });

	$("chk-mirror").addEventListener("change", (ev) => {
		commitMutation((d) => {
			const l = activeLayer(d);
			if (l) l.mirror = ev.target.checked;
		});
	});
	$("select-frieze").addEventListener("change", (ev) => {
		commitMutation((d) => {
			const l = activeLayer(d);
			if (l) l.frieze = ev.target.value;
		});
	});
	$("select-orientation").addEventListener("change", (ev) => {
		commitMutation((d) => {
			const l = activeLayer(d);
			if (l) l.orientation = ev.target.value;
		});
	});

	// Motif Engine Switcher
	$("select-engine").addEventListener("change", (ev) => {
		const nextEng = ev.target.value;
		commitMutation((d) => {
			const l = activeLayer(d);
			if (!l) return;
			if (nextEng === "typography") {
				l.motif = { engine: "typography", font_id: "elsie-swash", text: "Q" };
				l.style = "filled";
			} else if (nextEng === "tatting") {
				l.motif = { engine: "tatting", kind: "tatting-ring", picots: 7, openness: 0.95 };
				l.style = "stroked";
			} else if (nextEng === "guilloche") {
				l.motif = { engine: "guilloche", kind: "rhodonea", lobes: 12, modulation: 0.4, harmonic: 2 };
				l.style = "stroked";
			} else if (nextEng === "emblem") {
				l.motif = { engine: "emblem", primary: "rabbit-upright", alternate: "moon-phase" };
				l.style = "filled";
				l.orientation = "keep-chirality";
			} else if (nextEng === "custom-path") {
				l.motif = {
					engine: "custom-path",
					path_d: "M 0 -42 C 24 -22 24 18 0 42 C -24 18 -24 -22 0 -42 Z M 0 -16 C 8 -8 8 8 0 16 C -8 8 -8 -8 0 -16 Z",
				};
				l.style = "filled";
			}
		});
	});

	// Typography controls
	$("input-typo-text").addEventListener("focus", beginScrub);
	$("input-typo-text").addEventListener("input", (ev) => {
		if (state.isComposing) return;
		const val = ev.target.value || "a";
		updateDraft((d) => {
			const l = activeLayer(d);
			if (l && l.motif.engine === "typography") l.motif.text = val;
		});
	});
	$("input-typo-text").addEventListener("change", commitScrub);
	for (const chip of document.querySelectorAll(".chip-btn[data-glyph]")) {
		chip.addEventListener("click", () => {
			const g = chip.dataset.glyph;
			commitMutation((d) => {
				const l = activeLayer(d);
				if (l && l.motif.engine === "typography") l.motif.text = g;
			});
		});
	}
	$("select-font").addEventListener("change", (ev) => {
		commitMutation((d) => {
			const l = activeLayer(d);
			if (l && l.motif.engine === "typography") l.motif.font_id = ev.target.value;
		});
	});
	$("file-local-font").addEventListener("change", async (ev) => {
		const f = ev.target.files?.[0];
		if (f) await loadLocalFontFile(f);
		ev.target.value = "";
	});
	// Drag & drop local .ttf/.otf anywhere on window
	window.addEventListener("dragover", (ev) => ev.preventDefault());
	window.addEventListener("drop", async (ev) => {
		const f = ev.dataTransfer?.files?.[0];
		if (f && /\.(ttf|otf)$/i.test(f.name)) {
			ev.preventDefault();
			await loadLocalFontFile(f);
		}
	});

	// Tatting / Guilloche / Emblem / Custom Path controls
	$("select-tatting-kind").addEventListener("change", (ev) => {
		commitMutation((d) => {
			const l = activeLayer(d);
			if (l && l.motif.engine === "tatting") l.motif.kind = ev.target.value;
		});
	});
	$("select-guilloche-kind").addEventListener("change", (ev) => {
		commitMutation((d) => {
			const l = activeLayer(d);
			if (l && l.motif.engine === "guilloche") l.motif.kind = ev.target.value;
		});
	});
	$("select-emblem-primary").addEventListener("change", (ev) => {
		commitMutation((d) => {
			const l = activeLayer(d);
			if (l && l.motif.engine === "emblem") l.motif.primary = ev.target.value;
		});
	});
	$("select-emblem-alt").addEventListener("change", (ev) => {
		commitMutation((d) => {
			const l = activeLayer(d);
			if (l && l.motif.engine === "emblem") l.motif.alternate = ev.target.value || null;
		});
	});
	$("btn-apply-custom-d").addEventListener("click", () => {
		const raw = $("textarea-custom-d").value;
		const errEl = $("err-custom-d");
		try {
			const normalized = LaceEngine.validateCustomPath(raw);
			errEl.hidden = true;
			commitMutation((d) => {
				const l = activeLayer(d);
				if (l && l.motif.engine === "custom-path") l.motif.path_d = normalized;
			});
		} catch (err) {
			errEl.textContent = String(err);
			errEl.hidden = false;
		}
	});

	// Thread Style & Color
	$("select-style").addEventListener("change", (ev) => {
		commitMutation((d) => {
			const l = activeLayer(d);
			if (l) l.style = ev.target.value;
		});
	});
	const applyThreadHex = (hex, commit) => {
		if (!/^#[0-9a-fA-F]{6}$/.test(hex)) return;
		const up = hex.toUpperCase();
		$("picker-thread-color").value = up;
		$("input-thread-color").value = up;
		if (commit) {
			commitMutation((d) => {
				const l = activeLayer(d);
				if (l) l.color = up;
			});
		} else {
			updateDraft((d) => {
				const l = activeLayer(d);
				if (l) l.color = up;
			});
		}
	};
	$("picker-thread-color").addEventListener("pointerdown", beginScrub);
	$("picker-thread-color").addEventListener("input", (ev) => applyThreadHex(ev.target.value, false));
	$("picker-thread-color").addEventListener("change", commitScrub);
	$("input-thread-color").addEventListener("change", (ev) => {
		let v = ev.target.value.trim();
		if (!v.startsWith("#")) v = `#${v}`;
		applyThreadHex(v, true);
	});
	for (const dot of document.querySelectorAll(".swatch-dot")) {
		dot.addEventListener("click", () => applyThreadHex(dot.dataset.color, true));
	}

	// Export Controls
	$("select-export-bg-mode").addEventListener("change", (ev) => {
		state.exportBgMode = ev.target.value;
		$("row-export-solid-color").hidden = state.exportBgMode !== "solid";
		updateSeparationPillAndExportPreview();
	});
	$("picker-export-bg").addEventListener("input", (ev) => {
		state.exportBgHex = ev.target.value.toUpperCase();
		$("input-export-bg").value = state.exportBgHex;
		updateSeparationPillAndExportPreview();
	});
	$("input-export-bg").addEventListener("change", (ev) => {
		let v = ev.target.value.trim();
		if (!v.startsWith("#")) v = `#${v}`;
		if (/^#[0-9a-fA-F]{6}$/.test(v)) {
			state.exportBgHex = v.toUpperCase();
			$("picker-export-bg").value = state.exportBgHex;
			updateSeparationPillAndExportPreview();
		}
	});
	// Explicit 1-shot copy from current solid preview backing!
	$("btn-copy-backing-color").addEventListener("click", () => {
		const bHex = BACKING_INFO[state.backing]?.hex || "#101829";
		state.exportBgMode = "solid";
		state.exportBgHex = bHex;
		$("select-export-bg-mode").value = "solid";
		$("row-export-solid-color").hidden = false;
		$("picker-export-bg").value = bHex;
		$("input-export-bg").value = bHex;
		updateSeparationPillAndExportPreview();
	});
	$("select-export-ribbon-periods").addEventListener("change", (ev) => {
		state.exportRibbonPeriods = Number(ev.target.value) || 1;
		updateSeparationPillAndExportPreview();
	});
	$("select-svg-mode").addEventListener("change", (ev) => {
		state.svgColorMode = ev.target.value;
		updateSeparationPillAndExportPreview();
	});
	$("select-raster-format").addEventListener("change", (ev) => {
		state.rasterFormat = ev.target.value;
		updateSeparationPillAndExportPreview();
	});
	$("select-raster-channel").addEventListener("change", (ev) => {
		state.rasterChannel = ev.target.value;
		updateSeparationPillAndExportPreview();
	});
	$("select-size-preset").addEventListener("change", (ev) => {
		if (ev.target.value === "custom") return;
		const [w, h] = ev.target.value.split("x").map(Number);
		if (w && h) {
			state.exportWidth = w;
			state.exportHeight = h;
			$("num-export-w").value = String(w);
			$("num-export-h").value = String(h);
			updateSeparationPillAndExportPreview();
		}
	});
	for (const dimEl of [$("num-export-w"), $("num-export-h")]) {
		dimEl.addEventListener("change", () => {
			state.exportWidth = Math.max(64, Math.min(8192, Math.round(Number($("num-export-w").value) || 2048)));
			state.exportHeight = Math.max(64, Math.min(8192, Math.round(Number($("num-export-h").value) || 2048)));
			$("select-size-preset").value = "custom";
			updateSeparationPillAndExportPreview();
		});
	}

	// Download & Copy Actions
	$("btn-download-svg").addEventListener("click", () => {
		if (!confirmExportIfMissingAssets()) return;
		const svg = state.engine.renderExportSvg(JSON.stringify(activeDoc()), JSON.stringify(currentExportOptions()));
		const slug = slugifyTitle(activeDoc().title);
		triggerDownload(new Blob([svg], { type: "image/svg+xml;charset=utf-8" }), `${slug}.svg`);
	});
	$("btn-copy-svg").addEventListener("click", async (ev) => {
		if (!confirmExportIfMissingAssets()) return;
		const svg = state.engine.renderExportSvg(JSON.stringify(activeDoc()), JSON.stringify(currentExportOptions()));
		await copyWithFeedback(ev.currentTarget, svg);
	});
	$("btn-copy-snippet").addEventListener("click", async (ev) => {
		await copyWithFeedback(ev.currentTarget, $("code-web-snippet").textContent);
	});
	$("btn-download-raster").addEventListener("click", downloadRasterImage);
	$("select-unity-material").addEventListener("change", (ev) => {
		state.unityMaterialPreset = ev.target.value;
		saveExportPrefs();
	});
	$("select-unity-albedo").addEventListener("change", (ev) => {
		state.unityAlbedoMode = ev.target.value;
		saveExportPrefs();
	});
	$("chk-unity-normal").addEventListener("change", (ev) => {
		state.unityIncludeNormal = ev.target.checked;
		$("row-unity-normal-strength").hidden = !state.unityIncludeNormal;
		saveExportPrefs();
	});
	for (const el of [$("rng-unity-normal-strength"), $("num-unity-normal-strength")]) {
		el.addEventListener("input", () => {
			const val = Math.max(0.2, Math.min(6.0, Number(el.value) || 1.8));
			state.unityNormalStrength = val;
			$("rng-unity-normal-strength").value = String(val);
			$("num-unity-normal-strength").value = String(val);
			saveExportPrefs();
		});
	}
	$("btn-download-unity").addEventListener("click", downloadUnityPackage);
	$("select-vroid-preset").addEventListener("change", (ev) => {
		state.vroidPlacement = ev.target.value;
		saveExportPrefs();
		updateSeparationPillAndExportPreview();
	});
	for (const el of [$("rng-vroid-repeats"), $("num-vroid-repeats")]) {
		el.addEventListener("input", () => {
			const val = Math.max(2, Math.min(12, Math.round(Number(el.value) || 6)));
			state.vroidRepeats = val;
			$("rng-vroid-repeats").value = String(val);
			$("num-vroid-repeats").value = String(val);
			saveExportPrefs();
			scheduleVroidUvPreviewUpdate();
		});
	}
	for (const el of [$("rng-vroid-band-scale"), $("num-vroid-band-scale")]) {
		el.addEventListener("input", () => {
			const val = Math.max(0.4, Math.min(2.2, Math.round((Number(el.value) || 1.0) * 100) / 100));
			state.vroidBandScale = val;
			$("rng-vroid-band-scale").value = String(val);
			$("num-vroid-band-scale").value = String(val);
			saveExportPrefs();
			scheduleVroidUvPreviewUpdate();
		});
	}
	for (const el of [$("rng-vroid-y-offset"), $("num-vroid-y-offset")]) {
		el.addEventListener("input", () => {
			const val = Math.max(-240, Math.min(240, Math.round(Number(el.value) || 0)));
			state.vroidYOffset = val;
			$("rng-vroid-y-offset").value = String(val);
			$("num-vroid-y-offset").value = String(val);
			saveExportPrefs();
			scheduleVroidUvPreviewUpdate();
		});
	}
	for (const el of [$("rng-vroid-x-offset"), $("num-vroid-x-offset")]) {
		el.addEventListener("input", () => {
			const val = Math.max(-512, Math.min(512, Math.round(Number(el.value) || 0)));
			state.vroidXOffset = val;
			$("rng-vroid-x-offset").value = String(val);
			$("num-vroid-x-offset").value = String(val);
			saveExportPrefs();
			scheduleVroidUvPreviewUpdate();
		});
	}
	$("btn-download-vroid").addEventListener("click", downloadVroidCustomItem);
	$("btn-print-pattern").addEventListener("click", () => window.print());

	$("btn-copy-share-url").addEventListener("click", async (ev) => {
		const hash = LaceEngine.encodeUrlHash(JSON.stringify(activeDoc()));
		const url = `${window.location.origin}${window.location.pathname}#${hash}`;
		window.history.replaceState(null, "", `#${hash}`);
		await copyWithFeedback(ev.currentTarget, url);
	});

	$("btn-save-recipe").addEventListener("click", () => {
		const pretty = LaceEngine.encodeRecipeJson(JSON.stringify(activeDoc()));
		const slug = slugifyTitle(activeDoc().title);
		triggerDownload(new Blob([pretty], { type: "application/json;charset=utf-8" }), `${slug}.lace.json`);
	});
	$("file-load-recipe").addEventListener("change", async (ev) => {
		const f = ev.target.files?.[0];
		if (!f) return;
		try {
			const txt = await f.text();
			const parsed = JSON.parse(LaceEngine.decodeRecipeJson(txt));
			const beforeJson = JSON.stringify(state.committedDoc);
			state.committedDoc = parsed;
			state.draftDoc = null;
			state.bootNotice = null;
			const firstWait = parsed.layers.find(
				(l) => l.motif.engine === "typography" && String(l.motif.font_id).startsWith("local:awaiting"),
			);
			if (firstWait) {
				state.selectedLayerId = firstWait.id;
			} else {
				ensureValidSelection();
			}
			pushUndoSnapshot(beforeJson);
			syncControlsFromDoc();
			rebuildLayerList();
			scheduleRender(true);
		} catch (err) {
			alert(`Failed to load recipe JSON: ${err}`);
		}
		ev.target.value = "";
	});

	// Browser popstate (Back/Forward between presets & shared recipe hashes, keeping undo history intact)
	window.addEventListener("hashchange", () => {
		if (!window.location.hash) return;
		try {
			const decoded = JSON.parse(LaceEngine.decodeUrlHash(window.location.hash));
			const beforeJson = JSON.stringify(state.committedDoc);
			state.committedDoc = decoded;
			state.draftDoc = null;
			state.bootNotice = null;
			pushUndoSnapshot(beforeJson);
			ensureValidSelection();
			syncControlsFromDoc();
			rebuildLayerList();
			scheduleRender(true);
		} catch (err) {
			if (window.location.hash.includes("v=")) {
				state.bootNotice = I18N[state.lang].boot_hash_error(String(err));
				scheduleRender(false);
			}
		}
	});
}

async function copyWithFeedback(btn, text) {
	const orig = btn.textContent;
	try {
		await navigator.clipboard.writeText(text);
		btn.textContent = I18N[state.lang].copied;
		setTimeout(() => { btn.textContent = orig; }, 1500);
	} catch {
		// Ignore clipboard rejection
	}
}

function syncExportControlsFromState() {
	$("select-unity-material").value = state.unityMaterialPreset;
	$("select-unity-albedo").value = state.unityAlbedoMode;
	$("chk-unity-normal").checked = state.unityIncludeNormal;
	$("row-unity-normal-strength").hidden = !state.unityIncludeNormal;
	$("rng-unity-normal-strength").value = String(state.unityNormalStrength);
	$("num-unity-normal-strength").value = String(state.unityNormalStrength);
	$("select-vroid-preset").value = state.vroidPlacement;
	$("rng-vroid-repeats").value = String(state.vroidRepeats);
	$("num-vroid-repeats").value = String(state.vroidRepeats);
	$("rng-vroid-band-scale").value = String(state.vroidBandScale);
	$("num-vroid-band-scale").value = String(state.vroidBandScale);
	$("rng-vroid-y-offset").value = String(state.vroidYOffset);
	$("num-vroid-y-offset").value = String(state.vroidYOffset);
	$("rng-vroid-x-offset").value = String(state.vroidXOffset);
	$("num-vroid-x-offset").value = String(state.vroidXOffset);
}

async function boot() {
	// 1. Restore local UI appearance, language & avatar export preferences without overwriting unknown future keys
	const storedTheme = safeStorageGet(APPEARANCE_KEY);
	applyAppearance(storedTheme, false);
	loadExportPrefs();

	const storedLang = safeStorageGet(LANG_KEY);
	const navJa = (navigator.language || "").toLowerCase().startsWith("ja");
	state.lang = storedLang ? (storedLang === "en" ? "en" : "ja") : (navJa ? "ja" : "en");

	// 2. Initialize Rust + WebAssembly engine & bundled SIL OFL 1.1 fonts
	await init();
	const engine = new LaceEngine();
	await Promise.all(
		BUNDLED_FONTS.map(async (f) => {
			const resp = await fetch(f.url);
			if (resp.ok) {
				const bytes = new Uint8Array(await resp.arrayBuffer());
				engine.registerFont(f.id, f.name, false, bytes);
			}
		}),
	);
	state.engine = engine;
	// Re-resolve appearance authoritatively through unuit in WASM (never mutating storage)
	applyAppearance(state.themePref, false);

	// 3. Load initial artwork from `#v=2&r=...` recipe hash or default preset
	let initialDoc = null;
	if (window.location.hash && window.location.hash.includes("v=")) {
		try {
			initialDoc = JSON.parse(LaceEngine.decodeUrlHash(window.location.hash));
		} catch (err) {
			state.bootNotice = I18N[state.lang].boot_hash_error(String(err));
		}
	}
	if (!initialDoc) {
		initialDoc = JSON.parse(LaceEngine.presetDocJson("royal-swash-doily"));
	}
	state.committedDoc = initialDoc;
	state.selectedLayerId = initialDoc.layers[0]?.id ?? null;

	$("workspace").dataset.mobileTab = state.mobileTab;
	wireEvents();
	syncExportControlsFromState();
	applyLanguage(state.lang, false);
	syncControlsFromDoc();
	rebuildLayerList();
	renderStageNow();
	updateSeparationPillAndExportPreview();
}

boot();
