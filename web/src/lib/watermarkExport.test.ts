import assert from 'node:assert/strict';
import { describe, it } from 'node:test';
import {
	DEFAULT_WATERMARK_SETTINGS,
	fetchWatermarkedSvg,
	normalizeWatermarkSettings,
	parseWatermarkSettings,
	splicePngChunksAfterIhdr,
	stampPngWithWatermark
} from './watermarkExport';

describe('watermarkExport', () => {
	it('defaults keep instance-identifying fields off', () => {
		assert.deepEqual(DEFAULT_WATERMARK_SETTINGS, {
			enabled: true,
			include_render_hash: true,
			include_work_id: false,
			include_created_at: false,
			include_export_kind: false,
			author: '',
			visible: false
		});
	});

	it('normalizes partial and malformed settings safely', () => {
		assert.deepEqual(parseWatermarkSettings(null), DEFAULT_WATERMARK_SETTINGS);
		assert.deepEqual(parseWatermarkSettings('{bad json'), DEFAULT_WATERMARK_SETTINGS);
		assert.deepEqual(
			normalizeWatermarkSettings({
				enabled: false,
				include_work_id: true,
				author: 'Taro',
				visible: true
			}),
			{
				enabled: false,
				include_render_hash: true,
				include_work_id: true,
				include_created_at: false,
				include_export_kind: false,
				author: 'Taro',
				visible: true
			}
		);
	});

	it('sends only work id for saved SVG and splices core PNG chunks without uploading PNG', async () => {
		const requests: Array<{ path: string; body: Record<string, unknown> }> = [];
		const apiFetch = async (path: string, init?: RequestInit) => {
			requests.push({ path, body: JSON.parse(String(init?.body ?? '{}')) });
			if (path === '/api/history/export-svg') {
				return new Response('<svg/>', { status: 200, headers: { 'Content-Type': 'image/svg+xml' } });
			}
			return Response.json({
				applied: true,
				chunks_base64: Buffer.from([1, 2, 3, 4]).toString('base64')
			});
		};

		const svg = await fetchWatermarkedSvg(apiFetch, {
			id: 'work-1',
			svg: '<svg>should-not-be-sent</svg>',
			profile: 'display',
			watermark: DEFAULT_WATERMARK_SETTINGS
		});
		assert.equal(svg, '<svg/>');
		assert.equal('svg' in requests[0].body, false);
		assert.equal(requests[0].body.id, 'work-1');

		// Minimal valid PNG header + 13-byte IHDR + 12-byte IEND
		const ihdr = new Uint8Array(8 + 12 + 13 + 12);
		ihdr.set([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a], 0);
		new DataView(ihdr.buffer).setUint32(8, 13);
		ihdr.set([0x49, 0x48, 0x44, 0x52], 12); // "IHDR"
		ihdr.set([0x49, 0x45, 0x4e, 0x44], 8 + 12 + 13 + 4); // "IEND"
		const pngBlob = new Blob([ihdr], { type: 'image/png' });

		const stamped = await stampPngWithWatermark(apiFetch, pngBlob, {
			id: 'work-1',
			export_kind: 'png',
			watermark: DEFAULT_WATERMARK_SETTINGS
		});
		assert.equal(requests[1].path, '/api/history/watermark-chunks');
		assert.equal('png_base64' in requests[1].body, false);
		const stampedBytes = new Uint8Array(await stamped.arrayBuffer());
		assert.equal(stampedBytes.length, ihdr.length + 4);
		assert.deepEqual(Array.from(stampedBytes.slice(33, 37)), [1, 2, 3, 4]);

		// Disabled watermark makes zero requests
		const skipped = await stampPngWithWatermark(apiFetch, pngBlob, {
			id: 'work-1',
			watermark: { ...DEFAULT_WATERMARK_SETTINGS, enabled: false }
		});
		assert.equal(skipped, pngBlob);
		assert.equal(requests.length, 2);

		// Non-PNG blob passes through untouched
		const nonPng = new Blob(['not-a-png']);
		assert.equal(await splicePngChunksAfterIhdr(nonPng, new Uint8Array([1, 2])), nonPng);
	});
});
