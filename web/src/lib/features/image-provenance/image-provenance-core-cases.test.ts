// Run with: node --import ./scripts/ts-extensionless-resolve.mjs --test src/lib/features/image-provenance/image-provenance-core-cases.test.ts
// The Web reads Exif in the browser so a note appears the moment a file is chosen; the
// core's rule (fixtures/image-provenance-cases.json, checked by
// core/crates/inku-app-logic/tests/image_provenance.rs) is what it must agree with.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';

import { readExifFacts, type ExifFacts } from './exif.ts';
import { imageProvenanceText } from './provenance.ts';

type Facts = Record<string, string | number>;
const fixture = JSON.parse(readFileSync(new URL('../../../../../fixtures/image-provenance-cases.json', import.meta.url), 'utf8')) as {
	schema: string;
	facts_cases: { name: string; image_base64: string; facts: Facts | null }[];
	line_cases: { name: string; facts: Facts; first: string[]; second: string[] }[];
};

const camel = (key: string) => key.replace(/_([a-z])/g, (_, c: string) => c.toUpperCase());
const snake = (key: string) => key.replace(/[A-Z]/g, (c) => `_${c.toLowerCase()}`);
const toWeb = (facts: Facts): ExifFacts | null =>
	Object.keys(facts).length ? (Object.fromEntries(Object.entries(facts).map(([k, v]) => [camel(k), v])) as ExifFacts) : null;

test('the Web reads the same shooting facts as the core', () => {
	assert.equal(fixture.schema, 'inku.image-provenance-cases.v1');
	assert.ok(fixture.facts_cases.length >= 10);
	for (const row of fixture.facts_cases) {
		const bytes = Buffer.from(row.image_base64, 'base64');
		const facts = readExifFacts(bytes.buffer.slice(bytes.byteOffset, bytes.byteOffset + bytes.byteLength));
		const snaked = facts && Object.fromEntries(Object.entries(facts).map(([k, v]) => [snake(k), v]));
		assert.deepEqual(snaked, row.facts, row.name);
	}
});

test('the Web makes the same note parts as the core', () => {
	assert.ok(fixture.line_cases.length >= 20);
	const labels = { fileName: 'F', takenAt: '', camera: '', lens: '', exposure: '' };
	for (const row of fixture.line_cases) {
		const text = imageProvenanceText('', toWeb(row.facts), { includeFileName: false, includeExif: true }, labels);
		const lines = text ? text.split('\n') : [];
		const first = row.first.length ? lines.shift()!.split(' · ') : [];
		const second = lines.length ? lines[0].split(' · ') : [];
		assert.deepEqual({ first, second }, { first: row.first, second: row.second }, row.name);
	}
});
