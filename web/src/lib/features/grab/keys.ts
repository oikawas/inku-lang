/** Whether a key pressed here belongs to what has the focus: a button, a field, a choice. */
export function isTextOrControl(target: EventTarget | null): boolean {
	return target instanceof HTMLElement && (target.isContentEditable || !!target.closest('button, a, input, textarea, select, summary, dialog, [role="menu"]'));
}
