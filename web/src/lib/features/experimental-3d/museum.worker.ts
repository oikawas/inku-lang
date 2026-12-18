// The existing viewer worker exits after preparing a work. Resolve the same
// snapshot here only while entering a show, never on the audio thread.
self.onmessage = async ({ data: { input, viewer } }) => {
	try {
		const url = new URL('wasm/score_adapter.js', new URL(viewer, self.location.origin));
		if (url.origin !== self.location.origin || !url.pathname.startsWith('/experimental/ddl-3d/')) throw Error();
		const adapter = await import(/* @vite-ignore */ url.href);
		await adapter.default();
		const result = JSON.parse(adapter.prepare_scene(input));
		if (!result.ok || result.scene.marks.length > 1024 || result.scene.recoveries.length ||
			result.scene.diagnostics.some((d: string) => /missing|process_approximated|invalid_color/.test(d))) throw Error();
		// One request per worker. The core always checks the score against
		// the music. Web Crypto adds a transport check on secure origins.
		if (crypto.subtle) {
			const hash = await crypto.subtle.digest('SHA-256', new TextEncoder().encode(input));
			if (Array.from(new Uint8Array(hash), b => b.toString(16).padStart(2, '0')).join('') !== result.inputDigest) throw Error();
		}
		self.postMessage({ canvas: result.scene.canvas, version: String(result.engineVersion),
			background: result.scene.background, presenceSvg: result.scene.presenceSvg,
			marks: result.scene.marks.flatMap((m: Mark) => [m.pairFill, m].filter(Boolean).map(p => ({
				source: p!.sourceIndex, ...p!.appearance
			}))) });
	} catch { self.postMessage(null); }
};
type Mark = { sourceIndex: number; appearance: object; pairFill?: Mark };
export {};
