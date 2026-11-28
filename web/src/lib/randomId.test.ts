import assert from 'node:assert/strict';
import { test } from 'node:test';

import { randomId } from './randomId';

const UUID_V4 = /^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/;

test('an id is a version 4 UUID, also where randomUUID is missing (11-28 review F)', () => {
	assert.match(randomId(), UUID_V4);
	const real = globalThis.crypto;
	// A page over plain HTTP: getRandomValues, but no randomUUID.
	Object.defineProperty(globalThis, 'crypto', {
		configurable: true,
		value: { getRandomValues: (bytes: Uint8Array) => real.getRandomValues(bytes) }
	});
	try {
		const ids = new Set(Array.from({ length: 100 }, () => randomId()));
		assert.equal(ids.size, 100);
		for (const id of ids) assert.match(id, UUID_V4);
	} finally {
		Object.defineProperty(globalThis, 'crypto', { configurable: true, value: real });
	}
});
