// Run with: node --import ./scripts/ts-extensionless-resolve.mjs --test src/lib/pngMetadata.test.ts
//
// The PNG the Web writes carries the same capture-date bytes the core writes
// (fixtures/png-capture-date.json, checked by core/crates/inku-app-logic/tests/png_capture_date.rs).
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import { withPngCaptureDate } from './pngMetadata';

const fixture = JSON.parse(readFileSync(new URL('../../../fixtures/png-capture-date.json', import.meta.url), 'utf8')) as {
	input_png_base64: string;
	cases: { name: string; zone: string; epoch_ms: number; utc_offset_minutes: number; expected_png_base64: string }[];
	restamp_cases: {
		name: string;
		zone: string;
		epoch_ms: number;
		utc_offset_minutes: number;
		input_png_base64: string;
		expected_png_base64: string;
	}[];
};

test('the Web writes the same capture-date bytes as the core', async () => {
	const zone = process.env.TZ;
	try {
		assert.ok(fixture.cases.length >= 6);
		for (const row of fixture.cases) {
			process.env.TZ = row.zone; // the Web writes the browser's local time
			const date = new Date(row.epoch_ms);
			assert.equal(0 - date.getTimezoneOffset() + 0, row.utc_offset_minutes, row.name);
			const out = await withPngCaptureDate(new Blob([Buffer.from(fixture.input_png_base64, 'base64')]), date);
			assert.equal(Buffer.from(await out.arrayBuffer()).toString('base64'), row.expected_png_base64, row.name);
		}
	} finally {
		if (zone === undefined) delete process.env.TZ;
		else process.env.TZ = zone;
	}
});

test('stamping again replaces only the pair the writers put right after IHDR', async () => {
	const zone = process.env.TZ;
	try {
		assert.equal(fixture.restamp_cases.length, 4);
		for (const row of fixture.restamp_cases) {
			process.env.TZ = row.zone;
			const date = new Date(row.epoch_ms);
			assert.equal(0 - date.getTimezoneOffset() + 0, row.utc_offset_minutes, row.name);
			const out = await withPngCaptureDate(new Blob([Buffer.from(row.input_png_base64, 'base64')]), date);
			assert.equal(Buffer.from(await out.arrayBuffer()).toString('base64'), row.expected_png_base64, row.name);
		}
	} finally {
		if (zone === undefined) delete process.env.TZ;
		else process.env.TZ = zone;
	}
});

test('a blob that is not a PNG comes back unchanged', async () => {
	const blob = new Blob(['plain text that is long enough to pass the size check, not a PNG']);
	assert.equal(await withPngCaptureDate(blob, new Date(0)), blob);
});
