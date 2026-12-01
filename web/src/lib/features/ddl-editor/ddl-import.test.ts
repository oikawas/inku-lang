import assert from 'node:assert/strict';
import test from 'node:test';
import { importDdl } from './ddl-import.ts';

test('all input is sent unchanged to the shared import boundary', async () => {
	const text = '{"schema":"inku.ddl-export.v2","saijiki":"inku.saijiki.v4","ddl":"x","plugins":[]}';
	const result = await importDdl(text, 'ja', async (path, init) => {
		assert.equal(path, '/api/ddl-export/import');
		assert.deepEqual(JSON.parse(String(init?.body)), { text, language: 'ja' });
		return Response.json({ outcome: 'ok', ddl: 'x', plugins: [], names: [], migrated_edits: null });
	});
	assert.deepEqual(result, { ddl: 'x', plugins: [], names: [], edits: null });
});

test('core refusal leaves the input unapplied and preserves the v1 reason', async () => {
	await assert.rejects(importDdl('invalid', 'en', async () => Response.json({ detail: 'ddl_export_invalid_plugin' }, { status: 422 })), /ddl_export_invalid_plugin/);
	await assert.rejects(importDdl('v1', 'ja', async () => Response.json({ detail: 'ddl_export_requires_v2' }, { status: 422 })), /ddl_export_requires_v2/);
});

test('the core migration count and names reach the editor unchanged', async () => {
	const result = await importDdl('legacy', 'ja', async () => Response.json({
		outcome: 'ok', ddl: '新しい DDL', plugins: [{ definition: { id: 'leaf' }, note: '' }],
		names: ['｛若葉｝'], migrated_edits: 2
	}));
	assert.equal(result.edits, 2);
	assert.deepEqual(result.names, ['｛若葉｝']);
	assert.equal(result.plugins[0].note, '');
});

test('uses the core names for an ambiguous DDL even when the UI language differs', async () => {
	const result = await importDdl('123', 'ja', async () => Response.json({
		outcome: 'ok', ddl: '123', plugins: [], names: ['{young leaves}'], migrated_edits: null
	}));
	assert.deepEqual(result.names, ['{young leaves}']);
});

test('a file with no DDL opens as an empty editor', async () => {
	const result = await importDdl('null', 'en', async () => Response.json({
		outcome: 'ok', ddl: null, plugins: [], names: [], migrated_edits: null
	}));
	assert.equal(result.ddl, '');
});
