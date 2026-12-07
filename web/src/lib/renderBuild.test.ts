// Run with: npm run test:unit  (node:test, no test dependency)
//
// A build number is read with the device that drew the work (2026-12-07):
// each device numbers its builds separately.
import assert from 'node:assert/strict';
import { test } from 'node:test';

import { buildWithPlatform } from './renderBuild.ts';

test('a build number is shown with the device that drew the work', () => {
	assert.equal(buildWithPlatform('server', '1490'), '1490 (server)');
	assert.equal(buildWithPlatform('android', '312'), '312 (android)');
});

test('a work saved before the device was recorded shows its number alone', () => {
	assert.equal(buildWithPlatform(null, '1490'), '1490');
	assert.equal(buildWithPlatform(undefined, '1490'), '1490');
});

test('a work without a build shows the device, or nothing', () => {
	assert.equal(buildWithPlatform(null, null), '');
	assert.equal(buildWithPlatform(undefined, ''), '');
	assert.equal(buildWithPlatform('apple-ios', null), 'apple-ios');
});
