import assert from 'node:assert/strict';
import { describe, it } from 'node:test';
import {
	DEFAULT_WATERMARK_SETTINGS,
	fetchWatermarkedPng,
	fetchWatermarkedSvg,
	normalizeWatermarkSettings,
	parseWatermarkSettings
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

	it('calls server export-svg and export-png endpoints', async () => {
		const calls: string[] = [];
		const apiFetch = async (path: string) => {
			calls.push(path);
			if (path === '/api/history/export-svg') {
				return new Response('<svg/>', { status: 200, headers: { 'Content-Type': 'image/svg+xml' } });
			}
			return new Response(new Uint8Array([0x89, 0x50, 0x4e, 0x47]), {
				status: 200,
				headers: { 'Content-Type': 'image/png' }
			});
		};

		const svg = await fetchWatermarkedSvg(apiFetch, {
			id: 'work-1',
			profile: 'display',
			watermark: DEFAULT_WATERMARK_SETTINGS
		});
		assert.equal(svg, '<svg/>');

		const png = await fetchWatermarkedPng(apiFetch, {
			id: 'work-1',
			height: 1080,
			transparent: false,
			watermark: DEFAULT_WATERMARK_SETTINGS
		});
		assert.equal(png.type, 'image/png');
		assert.deepEqual(calls, ['/api/history/export-svg', '/api/history/export-png']);
	});
});
