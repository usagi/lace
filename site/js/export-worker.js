// U.N. Lace Design Studio 2.2.1 — Background WASM Package Export Worker (MIT License)

import init, { LaceEngine } from "../pkg/lace_wasm.js";

let readyPromise = null;

function ensureInit() {
	if (!readyPromise) {
		readyPromise = init();
	}
	return readyPromise;
}

self.addEventListener("message", async (ev) => {
	const { id, kind, docJson, optsJson, rgbaBuffer, width, height } = ev.data || {};
	try {
		await ensureInit();
		const rgba = new Uint8Array(rgbaBuffer);
		let bytes;
		if (kind === "unity") {
			bytes = LaceEngine.buildUnityPackage(docJson, optsJson, rgba, width, height);
		} else if (kind === "vroid") {
			bytes = LaceEngine.buildVroidCustomItem(docJson, optsJson, rgba, width, height);
		} else {
			throw new Error(`Unknown export worker task: ${String(kind)}`);
		}
		const outBuf = bytes.buffer.slice(bytes.byteOffset, bytes.byteOffset + bytes.byteLength);
		self.postMessage({ id, ok: true, bytesBuffer: outBuf }, [outBuf]);
	} catch (err) {
		self.postMessage({ id, ok: false, error: err instanceof Error ? err.message : String(err) });
	}
});
