import { describeApiErrorDetail } from '../../apiError.ts';
import type { LangPack } from '../../i18n/types.ts';
import type { GrabNotice } from './api.ts';

/** A reason in the page's words. The sentence the Server wrote for its records is not shown. */
export function grabNoticeText(notice: GrabNotice, labels: LangPack): string {
	if (notice.kind !== 'failed') return labels.grabNotice(notice.kind);
	if (!notice.detail || typeof notice.detail !== 'object') return labels.grabNotice('failed');
	const text = describeApiErrorDetail({ ...notice.detail, message: undefined }, notice.status, labels);
	return /^HTTP \d+$/.test(text) ? labels.grabNotice('failed') : text;
}
