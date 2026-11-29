import assert from 'node:assert/strict';
import { test } from 'node:test';
import { readExportTemplates, writeExportTemplates } from './exportTemplates';

test('export templates use the Server response on read and save', async () => {
	const sent = [{ id: 'custom', name: ' Poster ', description: ' x ', y_px: 1200 }];
	const normalized = [{ id: 'custom', name: 'Poster', description: 'x', y_px: 1200 }];
	const requests: Array<{ path: string; init?: RequestInit }> = [];
	const api = async (path: string, init?: RequestInit) => {
		requests.push({ path, init });
		return Response.json({ templates: normalized });
	};
	assert.deepEqual(await readExportTemplates(api), normalized);
	assert.deepEqual(await writeExportTemplates(api, sent, () => ''), normalized);
	assert.deepEqual(JSON.parse(String(requests[1].init?.body)), { templates: sent });
});
