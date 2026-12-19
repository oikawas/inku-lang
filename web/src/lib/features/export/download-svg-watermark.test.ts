import assert from 'node:assert/strict';
import { existsSync } from 'node:fs';
import { registerHooks } from 'node:module';
import { test } from 'node:test';

// Keep the export and watermark request real; replace only settings and file saving.
const moduleUrl = (source: string) => `data:text/javascript,${encodeURIComponent(source)}`;
const stubs = new Map([
	['./settings.svelte', 'export const exportSettings = { watermark: { enabled: true } };'],
	['./download-folder.svelte', 'export const downloadFolderSettings = { enabled: false };'],
	['./save-target', 'export async function saveBlob() { return { kind: "browser", reason: "disabled" }; }'],
]);
const hooks = registerHooks({
	resolve(specifier, context, nextResolve) {
		const source = stubs.get(specifier);
		if (source) return { url: moduleUrl(source), shortCircuit: true };
		if (specifier.startsWith('$lib/')) {
			const base = new URL(`../../${specifier.slice(5)}`, import.meta.url);
			const url = existsSync(new URL(`${base.href}.ts`)) ? `${base.href}.ts` : `${base.href}/index.ts`;
			return nextResolve(url, context);
		}
		return nextResolve(specifier, context);
	},
});
const { createExportActions } = await import('./download.ts');
hooks.deregister();

test('watermarked unsaved SVG sends the original SVG and description to Server', async () => {
	const original = '<svg><desc>original SVG note</desc><rect/></svg>';
	let sent: Record<string, unknown> | undefined;
	const actions = createExportActions({
		result: () => ({ svg: original, score: {} }),
		input: () => 'new description',
		displayedHistoryItem: () => null,
		apiFetch: async (path, init) => {
			assert.equal(path, '/api/history/export-svg');
			sent = JSON.parse(String(init?.body)) as Record<string, unknown>;
			return new Response('<svg><desc>new description</desc><rect/></svg>');
		},
		apiError: async () => new Error('unexpected response'),
		exportFilename: () => 'test.svg',
		effectiveCanvasAspectId: () => 'square',
	});
	await actions.downloadSVG();
	assert.ok(sent);
	assert.equal(sent.svg, original);
	assert.equal(sent.description, 'new description');
	assert.equal(sent.profile, 'display');
});
