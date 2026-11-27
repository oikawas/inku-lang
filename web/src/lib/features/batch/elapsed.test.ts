import assert from 'node:assert/strict';
import { test } from 'node:test';
import { ja } from '../../i18n/ja.ts';
import { en } from '../../i18n/en.ts';
import { batchClockTime, batchElapsedTime, batchEndClock, batchForecast, batchRemainingMinutes } from './elapsed.ts';

test('batch forecast counts the works after the current one and what is left of the current one', () => {
	const now = new Date(2026, 10, 27, 14, 0, 0).getTime();
	assert.equal(batchForecast(null, 2, 10, now, now), null);
	assert.equal(batchForecast(60_000, 0, 10, null, now), null);
	// line 3 of 10, 20 s into a 60 s mean: 7 more works plus 40 s.
	assert.deepEqual(batchForecast(60_000, 3, 10, now - 20_000, now), { remainingMs: 7 * 60_000 + 40_000, endsAt: now + 460_000 });
	// past the mean, the current work adds nothing.
	assert.equal(batchForecast(60_000, 10, 10, now - 90_000, now)?.remainingMs, 0);
	assert.equal(batchForecast(60_000, 9, 10, null, now)?.remainingMs, 120_000);
});

test('batch forecast shows whole minutes rounded up and the local end time', () => {
	assert.deepEqual([0, 1, 60_000, 60_001, 460_000].map(batchRemainingMinutes), ['0', '1', '1', '2', '8']);
	const now = new Date(2026, 10, 27, 14, 0, 0).getTime();
	assert.equal(batchEndClock(new Date(2026, 10, 27, 15, 7).getTime(), now), '15:07');
	assert.equal(batchEndClock(new Date(2026, 10, 28, 1, 5).getTime(), now), '11/28 1:05');
	assert.deepEqual([ja.batchTileRemaining, ja.batchTileEndsAt, ja.batchRemainingMinutes('8')], ['残りの予測', '終了の予測', '8 分']);
	assert.deepEqual([en.batchTileRemaining, en.batchTileEndsAt, en.batchRemainingMinutes('8')], ['Est. left', 'Est. end', '8 min']);
	assert.deepEqual([ja.batchStopResumable, en.batchStopResumable], ['中断時点から再開可能', 'Can resume from here']);
});

test('batch clock uses compact minutes and hours, flooring and clamping', () => {
	assert.deepEqual([45, 60, 723, 3723].map((s) => batchClockTime(s * 1000)), ['0:45', '1:00', '12:03', '1:02:03']);
	assert.equal(batchClockTime(-10), '0:00');
	assert.equal(batchClockTime(59_999), '0:59');
});

test('batch tiles have Japanese and English headings', () => {
	assert.deepEqual([ja.batchTileLine, ja.batchTileElapsed, ja.batchTileAverage], ['行', '開始から', '1 枚の平均']);
	assert.deepEqual([en.batchTileLine, en.batchTileElapsed, en.batchTileAverage], ['Line', 'Since start', 'Avg / work']);
});

test('batch time and row labels follow the Japanese and English boundaries', () => {
	assert.deepEqual([45, 60, 723, 3723].map((s) => batchElapsedTime(s * 1000, ja)),
		['45 秒', '1 分 00 秒', '12 分 03 秒', '1 時間 02 分 03 秒']);
	assert.deepEqual([45, 60, 723, 3723].map((s) => batchElapsedTime(s * 1000, en)),
		['45 s', '1 min 00 s', '12 min 03 s', '1 h 02 min 03 s']);
	assert.equal(ja.batchRowOfTotal(3, 8), '8 行中 3 行目');
	assert.equal(en.batchRowOfTotal(3, 8), 'line 3 of 8');
	assert.equal(ja.batchElapsed('45 秒'), 'バッチ開始から 45 秒');
	assert.equal(en.batchElapsed('45 s'), '45 s since the batch started');
});
