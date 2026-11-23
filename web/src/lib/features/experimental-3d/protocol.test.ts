import assert from 'node:assert/strict';
import test from 'node:test';
import { recall, remember, validViewState, type ViewState } from './protocol';

test('the bridge accepts both presentations and older states without a mode', () => {
	const state: ViewState = {
		position: [0, 0, 20], target: [0, 0, 0], zoom: 1,
		projection: 'orthographic', depth: 1, orthoHeight: 2
	};
	assert.ok(validViewState(state));
	assert.ok(validViewState({ ...state, viewMode: 'glass' }));
	assert.ok(validViewState({ ...state, viewMode: 'solids' }));
	assert.equal(validViewState({ ...state, viewMode: 'mirror' }), false);
});

test('camera and presentation state from one work are not recalled for another', () => {
	const state: ViewState = {
		position: [0, 0, 20], target: [0, 0, 0], zoom: 2,
		projection: 'orthographic', depth: 1, orthoHeight: 2, viewMode: 'glass'
	};
	remember('work A', state);
	assert.equal(recall('work A'), state);
	assert.equal(recall('work B'), undefined);
});
