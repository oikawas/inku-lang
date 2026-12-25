import { describeApiErrorDetail, RENDER_REFUSAL_CODES } from '../../apiError.ts';
import type { LangPack } from '../../i18n/types.ts';
import { isUnheard, type GrabNotice } from './api.ts';

/** Why the things of a saved work cannot be moved; null when they can. */
export function grabBlockedBy(work: { id?: string | null; trashed?: boolean; shared?: boolean } | null | undefined, drawing: boolean, labels: LangPack): string | null {
	if (drawing) return labels.grabBlockedDrawing;
	if (!work?.id) return labels.grabBlockedUnsaved;
	return work.trashed ? labels.grabBlockedTrashed : work.shared ? labels.grabBlockedShared : null;
}

/** What to do about moves that could not be kept, said when the author is at something else already. */
export function grabLostText(notice: GrabNotice, labels: LangPack): string {
	return notice.kind === 'gone' ? labels.grabNotice('gone') : isUnheard(notice) ? labels.grabLostUnheard : labels.grabLostMessage;
}

/** A reason in the page's words. The sentence the Server wrote for its records is not shown. */
export function grabNoticeText(notice: GrabNotice, labels: LangPack): string {
	if (notice.kind !== 'failed') return labels.grabNotice(notice.kind);
	if (isUnheard(notice)) return labels.grabNotice('failed');
	const detail = notice.detail as { code?: unknown } | null | undefined;
	// The render core's own reasons are said in words of its workings, which nothing here explains.
	const text = detail && typeof detail === 'object' && !RENDER_REFUSAL_CODES.includes(String(detail.code))
		? describeApiErrorDetail({ ...detail, message: undefined }, notice.status, labels) : '';
	return !text || /^HTTP \d+$/.test(text) ? labels.grabNotice('wentWrong') : text;
}
