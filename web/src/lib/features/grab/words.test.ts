import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import { en } from '../../i18n/en.ts';
import { ja } from '../../i18n/ja.ts';
import { noticeOf } from './api.ts';
import { grabNoticeText } from './words.ts';

const said = (status: number, detail: unknown, labels = ja) => grabNoticeText(noticeOf(status, detail), labels);
const refused = (reason: string) => ({ code: 'grab_refused', reason, move: null, message: 'INTERNAL WORDS' });

test('every refusal is said in the page\'s words, whatever the Server wrote', () => {
	assert.equal(said(422, refused('fitted')), '別の紙にはめ込んだ作品では、物を動かせません。');
	assert.equal(said(422, refused('unchanged')), 'もうそこにあります。');
	assert.equal(said(422, refused('old_score')), '古い形で描いた作品なので、物を動かせません。');
	for (const reason of ['no_numeric_place', 'undrawable', 'unknown_place']) assert.equal(said(422, refused(reason)), 'そこには置けません。', reason);
	const unrecorded = 'この作品では、物を動かせません。';
	for (const reason of ['trashed', 'no_ddl', 'no_seed', 'binding_unavailable', 'invalid_request', 'invalid_layers', 'not known yet']) assert.equal(said(422, refused(reason)), unrecorded, reason);
	for (const code of ['unknown_color_catalog', 'unknown_canvas_format', 'linked_history_context_unavailable']) assert.equal(said(422, { code, message: 'INTERNAL WORDS' }), unrecorded, code);
	assert.equal(said(404, 'history item not found'), unrecorded);
	assert.equal(said(422, [{ type: 'too_long', loc: ['body', 'moves'], msg: 'INTERNAL WORDS' }]), unrecorded);
	assert.equal(said(422, 'only the last move may name a place'), unrecorded);
});

test('what the other screens have words for is said with them, and the rest without a code', () => {
	assert.equal(said(503, { code: 'render_capacity_full', message: '' }), ja.grabNotice('busy'));
	assert.equal(said(503, { code: 'db_writes_locked', message: 'INTERNAL WORDS' }), ja.errorDbWriteLocked);
	assert.equal(said(422, { code: 'generated_svg_too_large', limit_mib: 32 }), ja.errorGeneratedSvgTooLarge(32));
	assert.equal(said(503, { code: 'svg_limit_binding_unavailable' }), ja.errorSvgLimitBindingUnavailable);
	// The Server's own failure is an answer; only silence, or a gateway's word for it, is none.
	for (const [kind, status, detail] of [
		['wentWrong', 500, 'Internal Server Error'], ['wentWrong', 500, undefined], ['wentWrong', 500, { code: 'invalid_render_boundary', message: 'INTERNAL WORDS' }],
		['wentWrong', 500, { code: 'internal_invariant' }], ['wentWrong', 422, { code: 'some_core_name', message: 'INTERNAL WORDS' }], ['wentWrong', 413, 'too large'], ['failed', 0, null], ['failed', 502, undefined], ['failed', 504, 'gateway'],
	] as const) {
		assert.equal(said(status, detail), ja.grabNotice(kind), String(status));
		assert.equal(said(status, detail, en), en.grabNotice(kind), String(status));
	}
	const keeping = (status: number, detail: unknown) => grabNoticeText(noticeOf(status, detail, true), ja);
	assert.equal(keeping(422, refused('saved_trashed')), ja.grabNotice('keptInTrash'));
	for (const detail of ['lineage parent not found', 'history item not found']) assert.equal(keeping(404, detail), '元の作品が見つかりません。');
});

test('the words the phones have too are theirs, letter for letter', () => {
	const phone = readFileSync(new URL('../../../../../android/app/src/main/java/app/inku/mobile/ui/i18n/PhoneGrabStrings.kt', import.meta.url), 'utf8');
	for (const labels of [ja, en]) {
		for (const words of [labels.grabMoveThing, labels.grabWithOverlaps, labels.grabOnlyThis, labels.grabCancel, labels.grabKeep,
			...(['nothingHere', 'fitted', 'unrecorded', 'cannotPlace', 'alreadyThere', 'busy', 'nothingToMove'] as const).map(labels.grabNotice)]) {
			assert.ok(phone.includes(`"${words}"`), words);
		}
	}
});

test('a thing without a title is not named by its sentence of instructions', () => {
	assert.deepEqual([ja.grabMoved('月'), ja.grabMoved(''), ja.grabMovedTo('', '中心')], ['「月」を動かしました。', '動かしました。', '中心へ動かしました。']);
	assert.deepEqual([en.grabMoved('moon'), en.grabMoved(''), en.grabMovedTo('', 'Center')], ['Moved moon.', 'Moved.', 'Moved to Center.']);
});
