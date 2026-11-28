import assert from 'node:assert/strict';
import { test } from 'node:test';
import { readDeclaredCanvasRatio } from './canvas-ratio-api';

test('reads the declared ratio with the source and resolved language', async () => {
	const requests: unknown[] = [];
	const api = async (path: string, init?: RequestInit) => {
		assert.equal(path, '/api/ddl/declared-canvas-ratio');
		assert.equal(init?.method, 'POST');
		requests.push(JSON.parse(String(init?.body)));
		return Response.json({ declared: { width_units: 16, height_units: 9 } });
	};
	assert.deepEqual(await readDeclaredCanvasRatio(api, '画面比１６：９。', 'ja', () => ''), { width: 16, height: 9 });
	assert.deepEqual(requests, [{ source: '画面比１６：９。', language: 'ja' }]);
});

test('null and API failures are not mistaken for a ratio', async () => {
	assert.equal(await readDeclaredCanvasRatio(async () => Response.json({ declared: null }), 'sea', 'en', () => ''), null);
	await assert.rejects(readDeclaredCanvasRatio(
		async () => Response.json({ detail: 'unavailable' }, { status: 503 }), 'sea', 'en',
		(detail, status) => `${detail}:${status}`), /unavailable:503/);
});
