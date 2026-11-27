import type { LangPack } from '../../i18n/types.ts';

export function batchClockTime(milliseconds: number): string {
	const total = Math.max(0, Math.floor(milliseconds / 1000));
	const seconds = String(total % 60).padStart(2, '0');
	const minutes = Math.floor(total / 60);
	if (total < 3600) return `${minutes}:${seconds}`;
	return `${Math.floor(minutes / 60)}:${String(minutes % 60).padStart(2, '0')}:${seconds}`;
}

export interface BatchForecast {
	remainingMs: number;
	endsAt: number;
}

/**
 * Forecast from the mean time of the works finished so far: the works after the
 * one being drawn take one mean each, and the one being drawn takes what is
 * left of its mean (none once it has run past the mean).
 */
export function batchForecast(averageWorkMs: number | null, current: number, total: number,
	workStartedAt: number | null, now: number): BatchForecast | null {
	if (averageWorkMs === null || current <= 0 || total <= 0) return null;
	const after = Math.max(0, total - current);
	const left = workStartedAt === null ? averageWorkMs : Math.max(0, averageWorkMs - Math.max(0, now - workStartedAt));
	const remainingMs = after * averageWorkMs + left;
	return { remainingMs, endsAt: now + remainingMs };
}

export function batchRemainingMinutes(milliseconds: number): string {
	return String(Math.ceil(Math.max(0, milliseconds) / 60_000));
}

/** Local wall-clock time; a date in front only when the end falls on another day. */
export function batchEndClock(endsAt: number, now: number): string {
	const end = new Date(endsAt);
	const clock = `${end.getHours()}:${String(end.getMinutes()).padStart(2, '0')}`;
	return end.toDateString() === new Date(now).toDateString() ? clock : `${end.getMonth() + 1}/${end.getDate()} ${clock}`;
}

export function batchElapsedTime(milliseconds: number, strings: LangPack): string {
	const total = Math.max(0, Math.floor(milliseconds / 1000));
	const seconds = String(total % 60).padStart(2, '0');
	const minutes = Math.floor(total / 60);
	if (total < 60) return strings.elapsedSeconds(String(total));
	if (total < 3600) return strings.elapsedMinutes(String(minutes), seconds);
	return strings.elapsedHours(String(Math.floor(minutes / 60)), String(minutes % 60).padStart(2, '0'), seconds);
}
