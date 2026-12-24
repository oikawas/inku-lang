// Copy text to the clipboard, falling back to a hidden textarea and
// `execCommand('copy')` where the Clipboard API is missing or refuses (a page
// opened over plain HTTP on a LAN address has no `navigator.clipboard`).
//
// The page, the library and the lineage panel each carried their own copy of
// the fallback, and only the lineage panel fell back when the API refused
// (11-28 review F, W2-13).

export async function copyText(text: string): Promise<void> {
	if (navigator.clipboard?.writeText) {
		try {
			await navigator.clipboard.writeText(text);
			return;
		} catch {
			/* refused (no focus, no permission): try the older way */
		}
	}
	copyTextByCommand(text);
}

function copyTextByCommand(text: string): void {
	const textarea = document.createElement('textarea');
	textarea.value = text;
	textarea.setAttribute('readonly', '');
	textarea.style.position = 'fixed';
	textarea.style.left = '-9999px';
	textarea.style.top = '0';
	document.body.appendChild(textarea);
	textarea.select();
	try {
		// A refusal is an answer here, not an exception.
		if (!document.execCommand('copy')) throw new Error('copy refused');
	} finally {
		document.body.removeChild(textarea);
	}
}
