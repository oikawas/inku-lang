import assert from 'node:assert/strict';
import { test } from 'node:test';
import { createApiFetch } from '../../transport/api-fetch.ts';
import type { GrabMove, GrabPiece, GrabUnit } from './moves.ts';

const identity = <T>(value: T): T => value;
(globalThis as unknown as Record<string, unknown>).$state = Object.assign(identity, { raw: identity });

const { GrabSession } = await import('./session.svelte.ts');

const piece = (lines: number[], range = 0.5): GrabPiece => ({ lines, instructions: lines.map((line) => line - 1), box: [0.282, 0.282, 0.482, 0.482], dx: [-range, range], dy: [-range, range] });
const unit = (id: number, over: number[] = []): GrabUnit => ({ id, title: `物${id}`, thing: id, text: '', alone: piece([id]), together: piece([id, ...over]), reason: null });
const MOON = unit(1), BOAT = unit(2, [3]), SEA: GrabUnit = { ...unit(9), alone: null, together: null, reason: 'too_large' };

type Sent = { path: string; body: { moves?: (GrabMove & { at?: string; about?: number[] })[]; point?: number[]; reach?: number; draw?: unknown }; key: string | null; signal: AbortSignal | null; answer: (body?: unknown, status?: number) => void; fail: () => void };
const settled = async () => { for (let turn = 0; turn < 12; turn += 1) await Promise.resolve(); await new Promise((resolve) => setImmediate(resolve)); };

/** A session whose questions wait until the test answers them. */
function open(options: { units?: GrabUnit[] } = {}) {
	const units = options.units ?? [MOON, BOAT, SEA];
	const sent: Sent[] = [], shown: string[] = [], released: string[] = [], saved: unknown[] = [], away: string[] = [];
	const timers: { run: () => void; ms: number }[] = [];
	let keys = 0;
	const session = new GrabSession({
		apiFetch: createApiFetch({ sleep: async () => {}, fetch: (path, init) => new Promise((resolve, reject) => {
			if (path.endsWith('/save')) init?.signal?.addEventListener('abort', () => reject(new DOMException('aborted', 'AbortError')));
			sent.push({
				path, body: JSON.parse(String(init?.body)), key: new Headers(init?.headers).get('Idempotency-Key'), signal: init?.signal ?? null,
				answer: (body, status = 200) => resolve(new Response(JSON.stringify(body), { status })),
				fail: () => reject(new TypeError('failed to fetch')),
			});
		}) }),
		loadPicture: async (svg) => { shown.push(svg); return { url: svg, release: () => { released.push(svg); } }; },
		onSaved: (item) => { saved.push(item); },
		onSavedAway: () => { away.push('saved'); },
		onKeepLost: (notice) => { away.push(notice.kind); },
		newKey: () => `key-${++keys}`,
		after: (ms, run) => { const timer = { run, ms }; timers.push(timer); return () => { const at = timers.indexOf(timer); if (at >= 0) timers.splice(at, 1); }; },
	});
	const last = () => sent.at(-1)!;
	/** Answers the last question as the Server would: the moves it was sent, in numbers. */
	const reply = async (over: Record<string, unknown> = {}) => {
		const { body } = last();
		const moves = (body.moves ?? []).map((move) => move.at ? { lines: move.lines, dx: 0.1, dy: 0.1 } : move);
		last().answer({ moves, units, picked: null, layers: null, svg: body.draw === 'whole' ? `whole ${JSON.stringify(moves)}` : null,
			...(body.draw && typeof body.draw === 'object' ? { layers: { below: 'below', held: 'held', above: null } } : {}), ...over });
		await settled();
	};
	const refuse = async (reason: string) => { last().answer({ detail: { code: 'grab_refused', reason, move: 0, message: '日本語 or English' } }, 422); await settled(); };
	const enter = async () => { void session.begin('work'); await settled(); await reply(); };
	let nothing: boolean[] = [];
	const press = async (id: number | null, at = { x: 0.3, y: 0.3 }) => {
		assert.ok(session.down(at, 0.02, (down) => { nothing.push(down); return false; }));
		await settled();
		await reply({ picked: id });
	};
	/** Takes a thing, moves it and lets go; the picture with the move is answered. */
	const move = async (id: number, dx: number, dy: number, at = { x: Math.random(), y: Math.random() }) => {
		await press(id, at);
		await reply();
		session.drag({ dx, dy });
		session.lift();
		await settled();
		await reply();
	};
	const run = async (ms: number) => { for (const timer of timers.filter((entry) => entry.ms === ms)) { timers.splice(timers.indexOf(timer), 1); timer.run(); } await settled(); };
	return { session, sent, shown, released, saved, away, timers, last, reply, refuse, enter, press, move, run, nothing };
}

test('a thing is pointed at, taken, moved and let go, and each picture is let go of in its turn', async () => {
	const it = open();
	await it.enter();
	assert.deepEqual(it.sent[0].body, {});
	it.session.hover({ x: 0.3, y: 0.3 }, 0.02);
	assert.equal(it.sent.length, 1, 'the pointer has not stopped yet');
	await it.run(120);
	assert.deepEqual(it.last().body, { moves: [], reach: 0.02, point: [0.3, 0.3] });
	await it.reply({ picked: 1 });
	assert.equal(it.session.pointed?.id, 1);
	it.session.down({ x: 0.3, y: 0.3 }, 0.02, () => false);
	await settled();
	assert.deepEqual(it.last().body, { moves: [], draw: { layers: [0] } }, 'what is here was known already');
	it.session.drag({ dx: 0.1, dy: 0 });
	assert.equal(it.session.layers, null, 'only the frame moves until the three are here');
	await it.reply();
	assert.deepEqual(it.session.layers?.drawnAt, { dx: 0, dy: 0 });
	const before = it.sent.length;
	it.session.drag({ dx: 0.2, dy: 9 });
	assert.deepEqual(it.session.total, { dx: 0.2, dy: 0.5 }, 'stopped at the paper\'s edge');
	assert.equal(it.sent.length, before, 'nothing is asked while it moves');
	it.session.lift();
	await settled();
	assert.deepEqual(it.last().body, { moves: [{ lines: [1], dx: 0.2, dy: 0.5 }], draw: 'whole' });
	assert.ok(it.session.layers, 'the three stay where they are until the one is ready');
	assert.equal(it.session.down({ x: 0, y: 0 }, 0.02, () => false), false, 'the next waits for it');
	await it.reply();
	assert.equal(it.session.layers, null);
	assert.ok(it.session.whole);
	assert.ok(it.session.canKeep);
	assert.deepEqual(it.released, ['below', 'held']);
	it.session.end();
	assert.equal(it.shown.length, it.released.length, 'nothing is kept');
});

test('the moves: one thing keeps one, going on from the lines it was taken with; another adds one; back at the start leaves none', async () => {
	const it = open();
	await it.enter();
	await it.move(2, 0.1, 0);
	assert.deepEqual(it.session.moves, [{ lines: [2, 3], dx: 0.1, dy: 0 }]);
	// What lies over it is another set now; the lines are still those of the first hold.
	await it.press(2, { x: 0.9, y: 0.1 });
	const changed = [MOON, unit(2, [5]), SEA];
	assert.deepEqual(it.last().body, { moves: it.session.moves, draw: { layers: [1, 2] } });
	await it.reply({ units: changed });
	assert.deepEqual(it.session.layers?.drawnAt, { dx: 0.1, dy: 0 });
	it.session.drag({ dx: 0.1, dy: 0.2 });
	it.session.lift();
	await settled();
	await it.reply({ units: changed });
	assert.deepEqual(it.session.moves, [{ lines: [2, 3], dx: 0.2, dy: 0.2 }]);
	await it.move(1, 0, 0.3);
	assert.deepEqual(it.session.moves, [{ lines: [2, 3], dx: 0.2, dy: 0.2 }, { lines: [1], dx: 0, dy: 0.3 }]);
	await it.move(1, 0, -0.3);
	assert.deepEqual(it.session.moves, [{ lines: [2, 3], dx: 0.2, dy: 0.2 }]);
	await it.move(2, 0.1, 0);
	assert.equal(it.session.moves.length, 2, 'another thing was held in between');
});

test('back where it was, the saved picture shows again without a question, and nothing can be kept', async () => {
	const it = open();
	await it.enter();
	await it.move(1, 0.1, 0);
	await it.press(1, { x: 0.8, y: 0.8 });
	await it.reply();
	it.session.drag({ dx: -0.1, dy: 0 });
	const asked = it.sent.length;
	it.session.lift();
	await settled();
	assert.equal(it.sent.length, asked);
	assert.deepEqual([it.session.moves, it.session.whole, it.session.layers, it.session.canKeep], [[], null, null, false]);
	assert.equal(it.shown.length, it.released.length);
});

test('with or without what lies over it: the same way, with the other lines of the same hold', async () => {
	const it = open();
	await it.enter();
	await it.move(2, 0.1, 0.2);
	assert.ok(it.session.showsScope);
	it.session.setTogether(false);
	await settled();
	assert.deepEqual(it.last().body.moves, [{ lines: [2], dx: 0.1, dy: 0.2 }]);
	await it.refuse('undrawable');
	assert.equal(it.session.held?.together, true, 'refused, it stays as it was');
	assert.deepEqual(it.session.notice, { kind: 'cannotPlace' });
	assert.deepEqual(it.session.moves, [{ lines: [2, 3], dx: 0.1, dy: 0.2 }]);
	it.session.setTogether(false);
	await settled();
	await it.reply();
	assert.deepEqual(it.session.moves, [{ lines: [2], dx: 0.1, dy: 0.2 }]);
	await it.move(1, 0.1, 0);
	assert.equal(it.session.showsScope, false, 'nothing lies over the moon');
});

test('a press without a move changes nothing, however early the pointer is let go', async () => {
	const it = open();
	await it.enter();
	it.session.down({ x: 0.3, y: 0.3 }, 0.02, () => false);
	it.session.lift();
	await settled();
	const asked = it.sent.length;
	await it.reply({ picked: 1 });
	assert.equal(it.sent.length, asked, 'no picture is asked for');
	assert.deepEqual([it.session.moves, it.session.canKeep, it.session.held?.unit.id, it.session.ready], [[], false, 1, true]);
});

test('let go before the thing is known, or before the three are here, the move still counts', async () => {
	const it = open();
	await it.enter();
	it.session.down({ x: 0.3, y: 0.3 }, 0.02, () => false);
	it.session.drag({ dx: 0.1, dy: 0.1 });
	it.session.lift();
	await settled();
	await it.reply({ picked: 1 });
	assert.deepEqual(it.last().body, { moves: [{ lines: [1], dx: 0.1, dy: 0.1 }], draw: 'whole' });
	await it.reply();
	await it.press(1, { x: 0.7, y: 0.7 });
	const three = it.last();
	it.session.drag({ dx: 0.1, dy: 0 });
	it.session.lift();
	await settled();
	assert.ok(three.signal?.aborted);
	three.answer({ moves: [], units: [], picked: null, svg: null, layers: { below: 'late', held: 'late', above: 'late' } });
	await it.reply();
	assert.deepEqual(it.session.moves, [{ lines: [1], dx: 0.2, dy: 0.1 }]);
	assert.equal(it.session.layers, null);
	assert.ok(!it.shown.includes('late'));
});

test('a cancelled move goes back, and what was held before is held again', async () => {
	const it = open();
	await it.enter();
	await it.move(2, 0.1, 0);
	await it.press(1, { x: 0.8, y: 0.1 });
	await it.reply();
	it.session.drag({ dx: 0.3, dy: 0 });
	it.session.lift(true);
	assert.ok(it.session.goingBack);
	assert.deepEqual(it.session.total, { dx: 0, dy: 0 });
	await it.run(200);
	assert.deepEqual([it.session.goingBack, it.session.layers, it.session.held?.unit.id, it.session.total], [false, null, 2, { dx: 0.1, dy: 0 }]);
	assert.equal(it.session.moves.length, 1);
	// Cancelled before the thing was known: nothing at all.
	it.session.down({ x: 0.1, y: 0.9 }, 0.02, () => assert.fail());
	it.session.lift(true);
	await settled();
	await it.reply({ picked: 1 });
	assert.deepEqual([it.session.held?.unit.id, it.session.ready], [2, true]);
});

test('the next thing may be taken while the last one is still on its way back', async () => {
	const it = open();
	await it.enter();
	await it.press(1);
	await it.reply();
	it.session.drag({ dx: 0.3, dy: 0 });
	it.session.lift(true);
	await it.press(2, { x: 0.8, y: 0.8 });
	await it.run(200);
	assert.equal(it.session.held?.unit.id, 2);
	assert.deepEqual(it.timers, []);
});

test('nothing to hold here: said, or the picture is moved instead', async () => {
	const it = open();
	await it.enter();
	await it.press(null);
	await it.press(9);
	it.session.down({ x: 0.9, y: 0.9 }, 0.02, (down) => { it.nothing.push(down); return true; });
	it.session.lift();
	await settled();
	await it.reply();
	assert.deepEqual(it.nothing, [true, true, false]);
	assert.equal(it.session.held, null);
});

test('a refused move goes back to where the thing was and says why in the page\'s words', async () => {
	const it = open();
	await it.enter();
	await it.move(1, 0.1, 0);
	const whole = it.session.whole;
	await it.press(1, { x: 0.8, y: 0.8 });
	await it.reply();
	it.session.drag({ dx: 0.2, dy: 0 });
	it.session.lift();
	await settled();
	await it.refuse('trashed');
	assert.deepEqual(it.session.notice, { kind: 'unrecorded' });
	assert.deepEqual(it.session.total, { dx: 0.1, dy: 0 });
	await it.run(200);
	assert.equal(it.session.whole, whole);
	assert.deepEqual(it.session.moves, [{ lines: [1], dx: 0.1, dy: 0 }]);
	assert.ok(it.session.canKeep);
});

test('the places: the thing\'s own middle goes there; one it is at, or came from, is told apart', async () => {
	const it = open();
	await it.enter();
	it.session.place(BOAT, 'center');
	await settled();
	assert.deepEqual(it.last().body, { moves: [{ lines: [2, 3], at: 'center', about: [2] }], draw: 'whole' });
	await it.reply();
	assert.deepEqual(it.session.moves, [{ lines: [2, 3], dx: 0.1, dy: 0.1 }]);
	assert.equal(it.session.result?.place, 'center');
	it.session.place(BOAT, 'center');
	await settled();
	assert.equal(it.last().body.moves?.length, 1, 'the same thing is placed from where it began');
	await it.reply();
	assert.deepEqual(it.session.notice, { kind: 'alreadyThere' });
	it.session.place(BOAT, 'golden_ul');
	await settled();
	await it.refuse('unchanged');
	assert.deepEqual([it.session.moves, it.session.whole, it.session.notice], [[], null, null], 'its first place is a move back');
	it.session.place(BOAT, 'golden_ul');
	await settled();
	await it.refuse('unchanged');
	assert.deepEqual(it.session.notice, { kind: 'alreadyThere' });
	assert.ok(it.session.ready);
	it.session.place(SEA, 'center');
	assert.ok(it.session.ready, 'what cannot be held is not placed');
});

test('answers that come after the work has changed do nothing, and their pictures are let go of', async () => {
	const it = open();
	await it.enter();
	await it.press(1);
	it.session.drag({ dx: 0.2, dy: 0 });
	it.session.lift();
	await settled();
	it.session.follow('work');
	assert.ok(it.session.open);
	it.session.follow('another');
	assert.equal(it.session.open, false);
	await it.reply();
	assert.deepEqual([it.session.moves, it.session.whole, it.session.phase, it.session.workId], [[], null, 'off', null]);
	assert.equal(it.shown.length, it.released.length);
	// Entering that is given up.
	void it.session.begin('work');
	await settled();
	it.session.end();
	await it.reply();
	assert.equal(it.session.phase, 'off');
});

test('a work nothing can be moved in says so in the band', async () => {
	for (const [reason, kind] of [['fitted', 'fitted'], ['old_score', 'tooOld'], ['something_new', 'unrecorded']] as const) {
		const it = open();
		void it.session.begin('work');
		await settled();
		await it.refuse(reason);
		assert.deepEqual([it.session.phase, it.session.notice?.kind], ['on', kind]);
		assert.equal(it.session.down({ x: 0.5, y: 0.5 }, 0.02, () => false), false);
	}
	const it = open({ units: [SEA] });
	await it.enter();
	assert.deepEqual(it.session.notice, { kind: 'nothingToMove' });
});

test('a full Server is asked again with the same words, a few times', async () => {
	const it = open();
	await it.enter();
	it.session.place(MOON, 'center');
	const first = it.sent.length;
	for (let time = 0; time < 4; time += 1) {
		await settled();
		assert.equal(it.sent.length, first + time);
		it.last().answer({ detail: { code: 'render_capacity_full', message: 'render capacity is full' } }, 503);
	}
	await settled();
	assert.equal(it.sent.length, first + 3);
	assert.ok(it.sent.slice(first - 1).every((entry) => JSON.stringify(entry.body) === JSON.stringify(it.last().body)));
	assert.deepEqual(it.session.notice, { kind: 'busy' });
	it.session.place(MOON, 'center');
	await settled();
	it.last().answer({ detail: { code: 'db_writes_locked' } }, 503);
	await settled();
	assert.deepEqual(it.session.notice, { kind: 'failed', detail: { code: 'db_writes_locked' }, status: 503 }, 'said as the other screens say it');
});

test('keeping: an answer that never came is asked for again under the same key; other moves take another', async () => {
	const it = open();
	await it.enter();
	await it.move(1, 0.1, 0);
	const keep = it.session.keep();
	void it.session.keep();
	await settled();
	assert.equal(it.last().path, '/api/history/work/grab/save');
	assert.deepEqual(it.last().body, { moves: [{ lines: [1], dx: 0.1, dy: 0 }] });
	it.last().fail();
	await settled();
	await it.run(500);
	it.last().answer('gateway', 502);
	await settled();
	await it.run(1500);
	it.last().fail();
	await keep;
	const saves = () => it.sent.filter((entry) => entry.path.endsWith('/save'));
	assert.deepEqual(saves().map((entry) => entry.key), ['key-1', 'key-1', 'key-1']);
	assert.equal(it.session.notice?.kind, 'failed');
	assert.ok(it.session.canKeep, 'the moves are still there');
	const again = it.session.keep();
	await settled();
	assert.equal(it.last().key, 'key-1', 'the same moves are the same work');
	it.last().answer({ detail: { code: 'grab_refused', reason: 'undrawable' } }, 422);
	await again;
	assert.equal(saves().length, 4, 'a refusal is not asked again');
	await it.move(1, 0.1, 0);
	const other = it.session.keep();
	await settled();
	assert.equal(it.last().key, 'key-2');
	it.last().answer({ detail: { code: 'idempotency_conflict', message: '' } }, 409);
	await settled();
	assert.equal(it.last().key, 'key-3');
	it.last().answer({ id: 'child', svg: 'child' });
	await other;
	assert.deepEqual(it.saved, [{ id: 'child', svg: 'child' }]);
	assert.equal(it.session.writing.text, null, 'nothing is left to lose');
	it.session.follow('child');
	assert.ok(it.session.whole, 'the moved picture stays until the saved one is on the canvas');
	it.session.pictureShown('work');
	assert.ok(it.session.open);
	it.session.pictureShown('child');
	assert.equal(it.session.open, false);
	assert.equal(it.shown.length, it.released.length);
});

test('the author may go on while it is saved: nothing is asked, nothing opens, and only a failure is told', async () => {
	const leave = async () => {
		const it = open();
		await it.enter();
		await it.move(1, 0.1, 0);
		assert.ok(it.session.writing.text);
		void it.session.keep();
		await settled();
		assert.deepEqual([it.session.writing.text, it.session.keeping], [null, true]);
		it.session.follow('other');
		assert.deepEqual([it.session.phase, it.session.keeping], ['off', true], 'the browser still asks before the page is closed');
		return it;
	};
	const it = await leave();
	// Moving things in the other work is not disturbed by the answer.
	await it.enter();
	it.sent.find((entry) => entry.path.endsWith('/save'))!.answer({ id: 'child' });
	await settled();
	assert.deepEqual([it.saved, it.away, it.session.phase, it.session.keeping], [[], ['saved'], 'on', false]);

	const lost = await leave();
	for (const wait of [500, 1500]) { lost.last().fail(); await settled(); await lost.run(wait); }
	assert.deepEqual([lost.last().key, lost.away], ['key-1', []], 'asked again under the same key, as when the author waits');
	lost.last().fail();
	await settled();
	assert.deepEqual([lost.away, lost.session.phase, lost.session.notice, lost.session.keeping], [['failed'], 'off', null, false]);

	for (const answer of ['saved', 'lost']) {
		const out = await leave();
		out.session.forget();
		assert.equal(out.session.keeping, false);
		if (answer === 'saved') out.last().answer({ id: 'child' });
		else out.last().fail();
		await settled();
		assert.deepEqual([out.saved, out.away, out.timers], [[], [], []], 'the next author hears nothing of it');
	}
});

test('the moves are held over an expired sign-in and laid on the work again', async () => {
	const it = open();
	assert.equal(it.session.toKeep(), null);
	await it.enter();
	assert.equal(it.session.toKeep(), null);
	assert.equal(it.session.writing.text, null);
	await it.move(1, 0.1, 0);
	const kept = it.session.toKeep()!;
	const moves = [{ lines: [1], dx: 0.1, dy: 0 }];
	assert.deepEqual(kept, { workId: 'work', laid: { moves, before: moves } });
	assert.ok(it.session.writing.text);
	it.session.end();
	void it.session.begin(kept.workId, kept.laid);
	await settled();
	assert.deepEqual(it.last().body, { moves, draw: 'whole' });
	await it.reply();
	assert.ok(it.session.canKeep);
	assert.ok(it.session.whole);
});

test('one question at a time about what is under the pointer, and only the last of those that wait', async () => {
	const it = open();
	await it.enter();
	const stop = async (x: number) => { it.session.hover({ x, y: 0.5 }, 0.02); await it.run(120); };
	const asked = () => it.sent.filter((entry) => entry.body.point).map((entry) => entry.body.point![0]);
	await stop(0.1);
	await stop(0.2);
	await stop(0.3);
	assert.deepEqual(asked(), [0.1], 'the first has not been answered yet');
	await it.reply({ picked: 1 });
	assert.deepEqual(asked(), [0.1, 0.3]);
	assert.equal(it.session.pointed, null, 'the pointer is no longer where the moon is');
	// A press waits in the same place, and takes the last hover's with it.
	it.session.down({ x: 0.7, y: 0.5 }, 0.02, () => false);
	await settled();
	assert.deepEqual(asked(), [0.1, 0.3]);
	await it.reply({ picked: 2 });
	assert.deepEqual([asked(), it.session.held], [[0.1, 0.3, 0.7], null]);
	await it.reply({ picked: 1 });
	assert.equal(it.session.held?.unit.id, 1);
	it.session.end();
	// A new work does not wait for the answers of the last one.
	await it.enter();
	await stop(0.4);
	assert.equal(asked().at(-1), 0.4);
	it.session.hover(null);
	await it.reply({ picked: 1 });
	assert.equal(it.session.pointed, null, 'the pointer has left the picture');
});

test('one work takes so many moves: the next thing is not taken, and the same one still goes on', async () => {
	const units = Array.from({ length: 33 }, (_, id) => unit(id));
	const it = open({ units });
	await it.enter();
	for (let id = 0; id < 32; id += 1) await it.move(id, 0.1, 0);
	assert.equal(it.session.moves.length, 32);
	await it.press(32, { x: 0.01, y: 0.01 });
	assert.deepEqual([it.session.notice, it.session.held?.unit.id, it.session.ready], [{ kind: 'full' }, 31, true]);
	const asked = it.sent.length;
	it.session.place(units[32], 'center');
	assert.equal(it.sent.length, asked);
	await it.move(31, 0.1, 0);
	assert.equal(it.session.moves.length, 32);
	assert.deepEqual(it.session.moves.at(-1), { lines: [31], dx: 0.2, dy: 0 });
	assert.ok(it.session.canKeep);
});

const LINE = (at: Partial<GrabPiece>): GrabUnit => { const only = { ...piece([1]), ...at }; return { ...MOON, alone: only, together: only }; };

test('the words about a step go: in a while, with another thing, with the list; those about the picture stay', async () => {
	const it = open();
	await it.enter();
	const refused = async () => { it.session.place(MOON, 'center'); await settled(); await it.refuse('undrawable'); assert.equal(it.session.notice?.kind, 'cannotPlace'); };
	await refused();
	await it.run(7000);
	assert.equal(it.session.notice, null);
	await refused();
	it.session.choose(BOAT);
	assert.equal(it.session.notice, null);
	await refused();
	it.session.showList(true, MOON);
	assert.equal(it.session.notice, null);
	await refused();
	const over = async (id: number, x: number) => { it.session.hover({ x, y: 0.3 }, 0.02); await it.run(120); await it.reply({ picked: id }); };
	await over(1, 0.3);
	assert.equal(it.session.notice?.kind, 'cannotPlace', 'the pointer is over the refused thing itself');
	await over(2, 0.4);
	assert.equal(it.session.notice, null);
	await it.press(null, { x: 0.9, y: 0.9 });
	assert.equal(it.session.notice?.kind, 'nothingHere');
	await over(1, 0.3);
	assert.equal(it.session.notice, null);
	const none = open({ units: [SEA] });
	await none.enter();
	none.session.choose(null);
	none.session.hover({ x: 0.5, y: 0.5 }, 0.02);
	assert.deepEqual([none.session.notice?.kind, none.timers.some((timer) => timer.ms === 7000)], ['nothingToMove', false]);
});

test('a place it cannot go toward is told apart from the one it is at, before asking and after', async () => {
	// Up and down only as far as nothing at all.
	const wide = LINE({ box: [0.1, 0.7, 0.5, 0.9], dx: [-0.1, 0.5], dy: [0, 0] });
	const it = open({ units: [wide] });
	await it.enter();
	assert.deepEqual((['third_top', 'third_left', 'center'] as const).map((at) => it.session.reach(wide, at)), ['stuck', 'ok', 'short']);
	const asked = it.sent.length;
	it.session.place(wide, 'third_top');
	assert.deepEqual([it.sent.length, it.session.notice], [asked, { kind: 'cannotPlace' }]);
	// The Server says it does not move at all: that is not being there.
	it.session.place(wide, 'center');
	await settled();
	await it.refuse('unchanged');
	assert.deepEqual(it.session.notice, { kind: 'cannotPlace' });
	// Stopped short, it has moved, but not to the place.
	it.session.place(wide, 'center');
	await settled();
	await it.reply({ moves: [{ lines: [1], dx: 0.2, dy: 0 }] });
	assert.deepEqual([it.session.result?.unit.id, it.session.result?.place], [1, null]);
	assert.equal(it.session.reach(wide, 'center'), 'stuck', 'it is as near as it gets');
	const there = LINE({ box: [0.4, 0.4, 0.6, 0.6] });
	const at = open({ units: [there] });
	await at.enter();
	at.session.place(there, 'center');
	await settled();
	await at.refuse('unchanged');
	assert.deepEqual(at.session.notice, { kind: 'alreadyThere' });
});

test('a move that takes its time is called drawing, a quick one is not', async () => {
	const it = open();
	await it.enter();
	it.session.place(MOON, 'center');
	assert.equal(it.session.slow, false);
	await it.run(300);
	assert.equal(it.session.slow, true);
	await it.reply();
	assert.equal(it.session.slow, false);
	it.session.place(BOAT, 'center');
	await settled();
	await it.reply();
	assert.deepEqual([it.session.slow, it.timers], [false, []]);
});

test('a first move still being drawn is unsaved like the drawn ones, and waits over a sign-in too', async () => {
	const it = open();
	await it.enter();
	it.session.place(MOON, 'center');
	assert.ok(it.session.writing.text);
	assert.deepEqual(it.session.toKeep(), { workId: 'work', laid: { moves: [{ lines: [1], at: 'center', about: [1] }], before: [] } });
	await settled();
	await it.refuse('undrawable');
	assert.deepEqual([it.session.writing.text, it.session.toKeep()], [null, null]);
	it.session.down({ x: 0.1, y: 0.1 }, 0.02, () => false);
	it.session.drag({ dx: 0.1, dy: 0 });
	it.session.lift();
	assert.ok(it.session.writing.text, 'let go before the thing is known');
	it.session.end();
	assert.equal(it.session.writing.text, null);
});

test('entering again after a sign-in: what may pass keeps the moves and is tried again; what will not lets them go', async () => {
	const moves = [{ lines: [1], dx: 0.1, dy: 0 }], laid = { moves, before: moves };
	const it = open();
	void it.session.begin('work', laid);
	await settled();
	it.last().fail();
	await settled();
	assert.deepEqual([it.session.phase, it.session.stalled, it.session.notice?.kind, it.session.canKeep], ['on', true, 'failed', false]);
	assert.ok(it.session.writing.text);
	assert.deepEqual(it.session.toKeep(), { workId: 'work', laid });
	assert.ok(!it.timers.some((timer) => timer.ms === 7000), 'said until it is tried again');
	void it.session.again();
	await settled();
	assert.deepEqual(it.last().body, { moves, draw: 'whole' });
	await it.reply();
	assert.deepEqual([it.session.stalled, it.session.notice, it.session.canKeep, it.session.moves], [false, null, true, moves]);
	it.session.end();
	void it.session.begin('work', laid);
	await settled();
	await it.refuse('trashed');
	assert.deepEqual([it.session.stalled, it.session.toKeep()], [false, null]);
});

test('entering again with a last place that is refused: only that step goes, and is told', async () => {
	const boat = { lines: [2, 3], dx: 0.2, dy: 0 }, moon = { lines: [1], dx: 0.1, dy: 0 };
	const sentTo = (at: string) => ({ lines: [1], at, about: [1] });
	const it = open();
	// The moon had been moved before: a place it cannot take leaves it there.
	void it.session.begin('work', { moves: [boat, sentTo('third_top')], before: [boat, moon] });
	await settled();
	await it.refuse('no_numeric_place');
	assert.deepEqual(it.last().body, { moves: [boat, moon], draw: 'whole' });
	await it.reply();
	assert.deepEqual([it.session.moves, it.session.notice?.kind, it.session.canKeep, it.session.stalled], [[boat, moon], 'cannotPlace', true, false]);
	it.session.end();
	// Where it stood before it was moved: without its own move it is there.
	void it.session.begin('work', { moves: [boat, sentTo('center')], before: [boat, moon] });
	await settled();
	await it.refuse('unchanged');
	const there = { ...MOON, alone: { ...MOON.alone!, box: [0.4, 0.4, 0.6, 0.6] as GrabPiece['box'] } };
	await it.reply({ units: [there, BOAT] });
	assert.deepEqual([it.session.moves, it.session.notice?.kind], [[boat], 'alreadyThere']);
	it.session.end();
	// Refused for another reason, nothing is tried again.
	void it.session.begin('work', { moves: [boat, sentTo('center')], before: [boat] });
	await settled();
	const asked = it.sent.length;
	await it.refuse('trashed');
	assert.deepEqual([it.sent.length, it.session.toKeep()], [asked, null]);
});

test('a save that says nothing is given back to the author, under the same key', async () => {
	const it = open();
	await it.enter();
	await it.move(1, 0.1, 0);
	const keep = it.session.keep();
	await settled();
	await it.run(30_000);
	await it.run(500);
	assert.equal(it.last().key, 'key-1');
	await it.run(30_000);
	await keep;
	const saves = it.sent.filter((entry) => entry.path.endsWith('/save'));
	assert.deepEqual([saves.length, saves.every((entry) => entry.signal?.aborted)], [2, true]);
	assert.deepEqual([it.session.phase, it.session.notice?.kind, it.session.canKeep], ['on', 'failed', true]);
	const again = it.session.keep();
	await settled();
	assert.equal(it.last().key, 'key-1');
	it.last().answer({ id: 'child' });
	await again;
	assert.equal(it.session.phase, 'saved');
	assert.ok(!it.timers.some((timer) => timer.ms === 30_000));
});

test('the work kept before is in the trash: said, and the next press keeps another', async () => {
	const it = open();
	await it.enter();
	await it.move(1, 0.1, 0);
	let keep = it.session.keep();
	await settled();
	await it.refuse('saved_trashed');
	await keep;
	assert.deepEqual([it.session.notice?.kind, it.last().key], ['keptInTrash', 'key-1']);
	keep = it.session.keep();
	await settled();
	assert.equal(it.last().key, 'key-2');
	it.last().answer({ detail: 'lineage parent not found' }, 404);
	await keep;
	assert.equal(it.session.notice?.kind, 'gone');
	assert.ok(it.session.canKeep);
});

test('the glow does not stay behind where the pointer was', async () => {
	const it = open();
	await it.enter();
	const over = async (x: number) => { it.session.hover({ x, y: 0.4 }, 0.02); await it.run(120); };
	await over(0.4);
	await it.reply({ picked: 1 });
	it.session.hover({ x: 0.45, y: 0.4 }, 0.02);
	assert.equal(it.session.pointed?.id, 1, 'still within the thing');
	it.session.hover({ x: 0.6, y: 0.4 }, 0.02);
	assert.equal(it.session.pointed, null, 'gone before the next answer');
});

/** Chooses the first thing in the list and moves it over the picture. */
async function chosenAndMoved() {
	const units = [MOON, BOAT, SEA], it = open({ units });
	await it.enter();
	it.session.showList(true, MOON);
	const moved: GrabPiece = { ...piece([1]), box: [0.482, 0.282, 0.682, 0.482] };
	await it.press(1);
	units[0] = { ...MOON, alone: moved, together: moved };
	await it.reply({ units: [MOON, BOAT, SEA] });
	it.session.drag({ dx: 0.2, dy: 0 });
	assert.deepEqual(it.session.frame, { box: MOON.alone!.box, way: { dx: 0.2, dy: 0 }, rest: false });
	it.session.lift();
	await settled();
	await it.reply();
	return { ...it, units, moved };
}

test('the thing chosen in the list is framed where it is now, also once another has been moved', async () => {
	const it = await chosenAndMoved();
	assert.equal(it.session.frame, null, 'it was put down, and nothing lies over it');
	await it.press(2, { x: 0.9, y: 0.9 });
	assert.deepEqual(it.session.frame, { box: BOAT.together!.box, way: { dx: 0, dy: 0 }, rest: false }, 'the one in hand');
	await it.reply();
	it.session.drag({ dx: 0, dy: 0.1 });
	it.session.lift();
	await settled();
	await it.reply();
	assert.equal(it.session.chosen?.id, 1);
	assert.deepEqual(it.session.frame, { box: it.moved.box, way: { dx: 0, dy: 0 }, rest: false });
	// A thing no longer there, or not to be held any more, has no frame of its own.
	for (const units of [[BOAT, SEA], [{ ...MOON, alone: null, together: null }, BOAT, SEA]]) {
		it.session.units = units;
		assert.deepEqual(it.session.frame, { box: BOAT.together!.box, way: { dx: 0, dy: 0.1 }, rest: true });
	}
});

test('with the list closed, the thing chosen in it is not framed; opened again, it is', async () => {
	const it = await chosenAndMoved();
	await it.move(2, 0, 0.1, { x: 0.9, y: 0.9 });
	it.session.showList(false);
	assert.deepEqual(it.session.frame, { box: BOAT.together!.box, way: { dx: 0, dy: 0.1 }, rest: true }, 'the thing moved last, which the band\'s two choices act on');
	it.session.showList(true);
	assert.deepEqual(it.session.frame, { box: it.moved.box, way: { dx: 0, dy: 0 }, rest: false });
});
