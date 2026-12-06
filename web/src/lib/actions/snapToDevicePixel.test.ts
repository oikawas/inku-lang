// Run with: npm run test:unit  (node:test, no test dependency)
import assert from 'node:assert/strict';
import test from 'node:test';
import { collectWatchTargets, snapOffset } from './snapToDevicePixel';

const near = (a: number, b: number) => assert.ok(Math.abs(a - b) < 1e-6, `${a} != ${b}`);

test('snapOffset puts a coordinate on a device pixel', () => {
	near(snapOffset(693.08, 1), -0.08);
	near(snapOffset(10.51, 1), 0.49);
	near(snapOffset(9.85, 2), 0.15);
	near(snapOffset(766.88, 1), 0.12);
});

test('snapOffset is zero on a pixel and under one device pixel', () => {
	assert.equal(snapOffset(12, 1), 0);
	assert.equal(snapOffset(12.5, 2), 0);
	for (const v of [0.1, 3.49, 100.77, 1234.567]) for (const dpr of [1, 2, 3]) assert.ok(Math.abs(snapOffset(v, dpr)) <= 0.5 / dpr + 1e-9);
	assert.equal(snapOffset(5.3, 0), 0);
	assert.equal(snapOffset(NaN, 1), 0);
});

type Fake = { name: string; parentElement: Fake | null; children: Fake[]; scrolls?: boolean };
function fake(name: string, parent: Fake | null, scrolls = false): Fake {
	const node: Fake = { name, parentElement: parent, children: [], scrolls };
	parent?.children.push(node);
	return node;
}

test('collectWatchTargets walks up to the scrolling box and takes the children of each ancestor', () => {
	const root = fake('root', null);
	const scroller = fake('scroller', root, true);
	const above = fake('above', scroller);
	const content = fake('content', scroller);
	const row = fake('row', content);
	const label = fake('label', row);
	const svg = fake('svg', label);
	fake('after', row);
	const names = collectWatchTargets(svg, (el) => !!el.scrolls).map((el) => el.name);
	// The label (parent), the row, the content and the scroller are all watched, with their children.
	for (const n of ['label', 'row', 'content', 'scroller', 'above', 'after', 'svg']) assert.ok(names.includes(n), `${n} is not watched`);
	// It stops at the scroller: the root is not reached.
	assert.ok(!names.includes('root'));
	void above;
});

test('collectWatchTargets without a scrolling ancestor goes up to the root', () => {
	const root = fake('root', null);
	const a = fake('a', root);
	const svg = fake('svg', a);
	const names = collectWatchTargets(svg, () => false).map((el) => el.name);
	assert.ok(names.includes('root') && names.includes('a'));
	assert.deepEqual(collectWatchTargets(root, () => false), []);
});
