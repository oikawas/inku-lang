// Run with: npm run test:unit  (node:test, no test dependency)
import assert from 'node:assert/strict';
import test from 'node:test';
import { snapOffset } from './snapToDevicePixel';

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
