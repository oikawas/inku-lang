import assert from 'node:assert/strict';
import { test } from 'node:test';
import type { GrabSession } from './session.svelte.ts';

const identity = <T>(value: T): T => value;
(globalThis as unknown as Record<string, unknown>).$state = Object.assign(identity, { raw: identity });

const { GrabPointer } = await import('./pointer.svelte.ts');
const { CanvasViewportState } = await import('../canvas/viewport-state.svelte.ts');

type Nothing = (down: boolean) => boolean;
/** The pointer over a zoomed picture, and what the session was told. `known` says that there is nothing here before the press returns. */
function over(options: { zoom?: number; known?: boolean; takes?: boolean } = {}) {
	const told: unknown[] = [], captured = new Set<number>();
	let nothing: Nothing | null = null, answer: boolean | null = null;
	const session = {
		phase: 'on', canMove: true,
		down: (at: unknown, _reach: number, onNothing: Nothing) => {
			if (options.takes === false) return false;
			told.push(['down', at]);
			nothing = onNothing;
			if (options.known) answer = onNothing(true);
			return true;
		},
		drag: (way: { dx: number; dy: number }) => told.push(['drag', way]),
		lift: (cancelled = false) => told.push(['lift', cancelled]),
		hover: (at: unknown) => told.push(['hover', at !== null]),
	} as unknown as GrabSession;
	const viewport = new CanvasViewportState();
	viewport.zoom = options.zoom ?? 2;
	const layer = {
		getBoundingClientRect: () => ({ left: 0, top: 0, width: 1000, height: 500 }) as DOMRect,
		setPointerCapture: (id: number) => { captured.add(id); },
		hasPointerCapture: (id: number) => captured.has(id),
		releasePointerCapture: (id: number) => { captured.delete(id); },
	};
	const pointer = new GrabPointer(session, viewport, () => layer);
	const at = (x: number, y: number, more: Partial<PointerEvent> = {}) => ({ clientX: x, clientY: y, button: 0, isPrimary: true, pointerId: 1, pointerType: 'mouse', currentTarget: layer, stopPropagation: () => {}, preventDefault: () => {}, ...more }) as unknown as PointerEvent;
	return { pointer, viewport, told, captured, at, answered: () => answer, tellNothing: () => { answer = nothing!(true); } };
}

test('where nothing is known to be, a press moves the paper from there, each time', () => {
	const it = over({ known: true });
	it.pointer.down(it.at(400, 200));
	assert.deepEqual([it.answered(), it.pointer.panning, it.captured.has(1)], [true, true, true]);
	it.pointer.move(it.at(405, 205));
	assert.deepEqual([it.viewport.panX, it.viewport.panY], [5, 5]);
	it.pointer.move(it.at(500, 250));
	it.pointer.up(it.at(500, 250));
	assert.deepEqual([it.viewport.panX, it.viewport.panY, it.pointer.panning, it.captured.size], [100, 50, false, 0]);
	// Nothing of the press before is left: not its place, and not its hold on the pointer.
	it.pointer.down(it.at(100, 400));
	it.pointer.move(it.at(103, 400));
	assert.deepEqual([it.viewport.panX, it.viewport.panY], [103, 50]);
	it.pointer.up(it.at(103, 400));
	it.pointer.move(it.at(200, 200));
	assert.deepEqual(it.told.at(-1), ['hover', true]);
});

test('told later that nothing is here, the paper goes on from where the pointer is now', () => {
	const it = over();
	it.pointer.down(it.at(400, 200));
	it.pointer.move(it.at(450, 200));
	it.tellNothing();
	assert.equal(it.answered(), true);
	it.pointer.move(it.at(460, 210));
	assert.deepEqual([it.viewport.panX, it.viewport.panY], [10, 10]);
	it.pointer.up(it.at(460, 210), true);
	assert.ok(!it.told.some((entry) => (entry as unknown[])[0] === 'lift'), 'the thing\'s press is over');
});

test('another finger does not move the paper, nor stop it', () => {
	const it = over({ known: true });
	const second = { pointerId: 2, isPrimary: false };
	it.pointer.down(it.at(400, 200));
	it.pointer.move(it.at(410, 210));
	it.pointer.down(it.at(700, 400, second));
	it.pointer.move(it.at(720, 420, second));
	it.pointer.up(it.at(720, 420, second));
	assert.deepEqual([it.viewport.panX, it.viewport.panY, it.pointer.panning], [10, 10, true]);
	it.pointer.move(it.at(420, 215));
	it.pointer.up(it.at(420, 215));
	assert.deepEqual([it.viewport.panX, it.viewport.panY, it.pointer.panning], [20, 15, false]);
});

test('a whole picture stays where it is, and the press is still the thing\'s', () => {
	const it = over({ zoom: 1, known: true });
	it.pointer.down(it.at(400, 200));
	assert.deepEqual([it.answered(), it.pointer.panning], [false, false]);
	it.pointer.up(it.at(400, 200));
	it.pointer.move(it.at(410, 200));
	assert.deepEqual(it.told.at(-1), ['hover', true]);
});

test('a press that is not taken leaves the pointer free; less than a pull moves nothing', () => {
	const busy = over({ takes: false });
	busy.pointer.down(busy.at(400, 200));
	assert.equal(busy.captured.size, 0);
	busy.pointer.move(busy.at(410, 200));
	assert.deepEqual(busy.told, [['hover', true]]);
	const it = over();
	it.pointer.down(it.at(250, 125));
	it.pointer.move(it.at(252, 125));
	assert.equal(it.told.length, 1);
	it.pointer.move(it.at(500, 250));
	assert.deepEqual(it.told.at(-1), ['drag', { dx: 0.25, dy: 0.25 }]);
	it.pointer.up(it.at(500, 250, { pointerId: 2 }));
	it.pointer.up(it.at(500, 250));
	assert.deepEqual(it.told.at(-1), ['lift', false]);
});
