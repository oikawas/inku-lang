// Run with: npm run test:unit  (node:test, no test dependency)
//
// `build-onpu-wasm.mjs --check-current` reads of core/Cargo.lock only the
// entries of the crates that build the wasm (provenance.json's
// `lock_packages`), so another role's dependency change elsewhere in core does
// not fail the Web job, while a change inside the wasm's tree still does.
//
// B-1: the served build is current.
// B-2: an entry outside the wasm's tree changes: still current.
// B-3: an entry inside it changes (its checksum, its version, a new
//      dependency of it): not current.
import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import { test } from 'node:test';
import { checkProblems, lockEntries } from '../../../../scripts/build-onpu-wasm.mjs';

const here = path.dirname(new URL(import.meta.url).pathname);
const web = path.resolve(here, '../../../..');
const lock = fs.readFileSync(path.resolve(web, '../core/Cargo.lock'), 'utf8');
const served = fs.readdirSync(path.join(web, 'static/onpu'));
const provenance = JSON.parse(fs.readFileSync(path.join(web, 'static/onpu', served[0], 'provenance.json'), 'utf8'));
const inTree: string[] = provenance.lock_packages;
const entries: Map<string, string> = lockEntries(lock);

/** The lock with one entry's text rewritten. */
function edited(key: string, change: (entry: string) => string): string {
	const entry = entries.get(key);
	assert.ok(entry, `${key} is not in core/Cargo.lock`);
	const changed = change(entry);
	assert.notEqual(changed, entry);
	return lock.replace(entry, changed);
}

const serdeJson = inTree.find((key) => key.startsWith('serde_json@'))!;

test('B-1: the served build is current', () => {
	assert.ok(inTree.includes('inku-onpu@0.1.0') && serdeJson, 'the tree names the Onpu crate and serde_json');
	assert.deepEqual(checkProblems(lock), []);
});

test('B-2: a dependency outside the wasm does not make it stale', () => {
	const outside = [...entries.keys()].filter((key) => !inTree.includes(key) && /^checksum = /m.test(entries.get(key)!));
	assert.ok(outside.length > 100, 'most of core is outside the wasm');
	for (const key of [outside[0], outside.at(-1)!]) {
		const lockText = edited(key, (entry) => entry.replace(/^checksum = "[0-9a-f]+"$/m, `checksum = "${'0'.repeat(64)}"`));
		assert.deepEqual(checkProblems(lockText), [], key);
	}
});

test('B-3: a change inside the wasm makes it stale', () => {
	const checksum = edited(serdeJson, (entry) => entry.replace(/^checksum = "[0-9a-f]+"$/m, `checksum = "${'0'.repeat(64)}"`));
	assert.match(checkProblems(checksum).join('\n'), /was built from other sources/);

	const version = edited(serdeJson, (entry) => entry.replace(/^version = "([^"]+)"$/m, 'version = "9.9.9"'));
	assert.match(checkProblems(version).join('\n'), /has no serde_json@.*the wasm's dependencies changed/);

	const added = edited(serdeJson, (entry) => entry.replace(/^dependencies = \[$/m, 'dependencies = [\n "ahash",'));
	assert.match(checkProblems(added).join('\n'), /was built from other sources/);
});
