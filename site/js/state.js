// U.N. Lace Design Studio 2.2.0 — State & Safe Persistence Module (MIT License)

export const APPEARANCE_KEY = "usagi.lace.appearance";
export const LANG_KEY = "usagi.lace.lang";
export const EXPORT_PREFS_KEY = "usagi.lace.exportPrefs";
export const MAX_UNDO = 64;
export const MAX_RASTER_PIXELS = 33_554_432; // 32 MP browser canvas safety cap

export const BUNDLED_FONTS = [
	{ id: "elsie-swash", name: "Elsie Swash Caps", url: "./fonts/ElsieSwashCaps-Regular.ttf" },
	{ id: "parisienne", name: "Parisienne Script", url: "./fonts/Parisienne-Regular.ttf" },
	{ id: "cinzel-decorative", name: "Cinzel Decorative", url: "./fonts/CinzelDecorative-Regular.ttf" },
];

export const BACKING_INFO = {
	navy: { hex: "#101829", ja: "濃紺", en: "Navy" },
	ecru: { hex: "#F3ECE0", ja: "生成り", en: "Ecru" },
	obsidian: { hex: "#080A0F", ja: "黒曜", en: "Obsidian" },
	porcelain: { hex: "#FFFFFF", ja: "白磁", en: "White" },
	plum: { hex: "#1D152B", ja: "宵紫", en: "Plum" },
	checker: { hex: null, ja: "透過確認", en: "Checker" },
};

const VALID_UNITY_MATERIALS = new Set([
	"standard-cutout",
	"standard-fade",
	"lil-toon-cutout",
	"lil-toon-transparent",
]);
const VALID_UNITY_ALBEDO = new Set(["white-thread-alpha", "fixed-colors"]);
const VALID_VROID_PLACEMENTS = new Set([
	"socks-thigh",
	"socks-knee",
	"socks-calf",
	"socks-ankle",
	"innertop-collar",
	"innertop-waist",
	"innertop-chest-medallion",
	"innerbottom-waist",
]);

export const state = {
	engine: null,
	lang: "ja",
	themePref: "system",
	lastDailyTheme: "nocturne",
	backing: "navy",
	zoom: 1.0,
	showUnitGuide: true,
	ribbonThreePeriodsPreview: true,
	previewMode: "2d",
	preview3dShape: "plane",
	preview3dManualShapeTopology: null,
	preview3dLightDeg: 42,
	preview3dMannequinOpacity: 0.55,
	preview3dMannequinTone: "torso",
	rightTab: "tune",
	mobileTab: "tune",

	// Strictly independent document & selection state (UNUIT architecture)
	committedDoc: null,
	draftDoc: null,
	scrubBaselineJson: null,
	selectedLayerId: null,
	hoverLayerId: null,
	dragState: null,
	isComposing: false,

	undoStack: [],
	redoStack: [],
	rafPending: false,
	localFontCounter: 1,
	lastMissingAssets: [],
	bootNotice: null,

	// Export state (strictly decoupled from preview backing!)
	exportBgMode: "transparent",
	exportBgHex: "#101829",
	exportRibbonPeriods: 1,
	svgColorMode: "fixed-colors",
	rasterFormat: "png",
	rasterChannel: "fixed-colors",
	exportWidth: 2048,
	exportHeight: 2048,
	unityMaterialPreset: "standard-cutout",
	unityAlbedoMode: "white-thread-alpha",
	unityIncludeNormal: true,
	unityNormalStrength: 1.8,
	vroidPlacement: "socks-thigh",
	vroidRepeats: 6,
	vroidYOffset: 0,
	vroidXOffset: 0,
	vroidBandScale: 1.0,
};

export function safeStorageGet(key) {
	try {
		return window.localStorage.getItem(key);
	} catch {
		return null;
	}
}

export function safeStorageSet(key, val) {
	try {
		window.localStorage.setItem(key, val);
	} catch {
		// Works seamlessly even when storage is blocked
	}
}

export function loadExportPrefs() {
	const raw = safeStorageGet(EXPORT_PREFS_KEY);
	if (!raw) return;
	try {
		const parsed = JSON.parse(raw);
		if (!parsed || typeof parsed !== "object") return;
		if (VALID_UNITY_MATERIALS.has(parsed.unityMaterialPreset)) {
			state.unityMaterialPreset = parsed.unityMaterialPreset;
		}
		if (VALID_UNITY_ALBEDO.has(parsed.unityAlbedoMode)) {
			state.unityAlbedoMode = parsed.unityAlbedoMode;
		}
		if (typeof parsed.unityIncludeNormal === "boolean") {
			state.unityIncludeNormal = parsed.unityIncludeNormal;
		}
		if (Number.isFinite(parsed.unityNormalStrength)) {
			state.unityNormalStrength = Math.max(0.2, Math.min(6.0, Number(parsed.unityNormalStrength)));
		}
		if (VALID_VROID_PLACEMENTS.has(parsed.vroidPlacement)) {
			state.vroidPlacement = parsed.vroidPlacement;
		}
		if (Number.isFinite(parsed.vroidRepeats)) {
			state.vroidRepeats = Math.max(2, Math.min(12, Math.round(Number(parsed.vroidRepeats))));
		}
		if (Number.isFinite(parsed.vroidYOffset)) {
			state.vroidYOffset = Math.max(-240, Math.min(240, Math.round(Number(parsed.vroidYOffset))));
		}
		if (Number.isFinite(parsed.vroidXOffset)) {
			state.vroidXOffset = Math.max(-512, Math.min(512, Math.round(Number(parsed.vroidXOffset))));
		}
		if (Number.isFinite(parsed.vroidBandScale)) {
			state.vroidBandScale = Math.max(0.4, Math.min(2.2, Math.round(Number(parsed.vroidBandScale) * 100) / 100));
		}
	} catch {
		// Ignore malformed saved preferences
	}
}

export function saveExportPrefs() {
	let merged = {};
	const raw = safeStorageGet(EXPORT_PREFS_KEY);
	if (raw) {
		try {
			const parsed = JSON.parse(raw);
			if (parsed && typeof parsed === "object") merged = parsed;
		} catch {
			merged = {};
		}
	}
	Object.assign(merged, {
		unityMaterialPreset: state.unityMaterialPreset,
		unityAlbedoMode: state.unityAlbedoMode,
		unityIncludeNormal: state.unityIncludeNormal,
		unityNormalStrength: state.unityNormalStrength,
		vroidPlacement: state.vroidPlacement,
		vroidRepeats: state.vroidRepeats,
		vroidYOffset: state.vroidYOffset,
		vroidXOffset: state.vroidXOffset,
		vroidBandScale: state.vroidBandScale,
	});
	safeStorageSet(EXPORT_PREFS_KEY, JSON.stringify(merged));
}
