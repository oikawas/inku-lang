// Run with: npm run test:unit  (node:test, no test dependency)
//
// The DDL editor's draft in this browser (2026-12-09): one key for a new DDL,
// one per edited work, each person's apart; the dialog opens with a draft that
// differs from the work's DDL; a refused storage keeps nothing and stops nothing.
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { clearDdlDraft, ddlDraftKey, openingDdl, readDdlDraft, writeDdlDraft } from './ddl-draft';

function memoryStorage() {
	const items = new Map<string, string>();
	return {
		items,
		getItem: (key: string) => items.get(key) ?? null,
		setItem: (key: string, value: string) => { items.set(key, value); },
		removeItem: (key: string) => { items.delete(key); },
	};
}

test('a new DDL has one key, an edit one per work, each account its own', () => {
	assert.equal(ddlDraftKey({ owner: 'u1', mode: 'new', historyId: 'h1' }), 'inku.ddlEditor.draft.v1:u1:new');
	assert.equal(ddlDraftKey({ owner: 'u1', mode: 'edit', historyId: 'h1' }), 'inku.ddlEditor.draft.v1:u1:edit:h1');
	assert.notEqual(ddlDraftKey({ owner: 'u1', mode: 'edit', historyId: 'h2' }), ddlDraftKey({ owner: 'u1', mode: 'edit', historyId: 'h1' }));
	assert.notEqual(ddlDraftKey({ owner: 'u2', mode: 'new' }), ddlDraftKey({ owner: 'u1', mode: 'new' }));
	assert.equal(ddlDraftKey({ owner: null, mode: 'new' }), null);
	assert.equal(ddlDraftKey({ owner: 'u1', mode: 'edit', historyId: null }), null);
});

test('a saved draft is read back, removed by clear, and a blank one is not kept', () => {
	const storage = memoryStorage();
	const key = ddlDraftKey({ owner: 'u1', mode: 'edit', historyId: 'h1' });
	assert.equal(readDdlDraft(key, storage), null);
	assert.equal(writeDdlDraft(key, '紙。\n赤い円。', storage), true);
	assert.equal(readDdlDraft(key, storage), '紙。\n赤い円。');
	clearDdlDraft(key, storage);
	assert.equal(readDdlDraft(key, storage), null);
	writeDdlDraft(key, '紙。', storage);
	writeDdlDraft(key, '  \n', storage);
	assert.equal(storage.items.size, 0);
	storage.setItem(key!, 'not json');
	assert.equal(readDdlDraft(key, storage), null);
});

test('a refused storage keeps nothing and throws nothing', () => {
	const refusing = {
		getItem: () => { throw new Error('SecurityError'); },
		setItem: () => { throw new Error('QuotaExceededError'); },
		removeItem: () => { throw new Error('SecurityError'); },
	};
	const key = ddlDraftKey({ owner: 'u1', mode: 'new' });
	assert.equal(writeDdlDraft(key, '紙。', refusing), false);
	assert.equal(readDdlDraft(key, refusing), null);
	assert.doesNotThrow(() => clearDdlDraft(key, refusing));
	assert.equal(writeDdlDraft(key, '紙。', null), false);
});

test('the dialog opens with a draft only when it differs from the work\'s DDL', () => {
	assert.deepEqual(openingDdl('紙。', '紙。\n赤い円。'), { ddl: '紙。\n赤い円。', fromDraft: true });
	assert.deepEqual(openingDdl('紙。', '紙。'), { ddl: '紙。', fromDraft: false });
	assert.deepEqual(openingDdl('紙。', null), { ddl: '紙。', fromDraft: false });
});
