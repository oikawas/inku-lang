import { copyText } from './clipboardText.ts';
import { t } from './i18n/index.svelte.ts';

const COPIED_MS = 1200;
const FAILED_MS = 5000;

/** What the last press of a copy button came to, shown at that button for a moment. */
export class CopyOutcome {
	done = $state<string | null>(null);
	failed = $state<string | null>(null);
	private timer: ReturnType<typeof setTimeout> | null = null;
	private presses = 0;

	async copy(key: string, text: string): Promise<void> {
		const press = ++this.presses;
		let copied = true;
		try { await copyText(text); }
		catch { copied = false; }
		if (press !== this.presses) return;
		this.clear();
		if (copied) this.done = key;
		else this.failed = key;
		this.timer = setTimeout(() => this.clear(), copied ? COPIED_MS : FAILED_MS);
	}

	/** The button's words: the outcome while it is shown, `idle` otherwise. */
	label(key: string, idle: string): string {
		return this.done === key ? t().promptCopied : this.failed === key ? t().promptCopyFailed : idle;
	}

	clear(): void {
		if (this.timer !== null) clearTimeout(this.timer);
		this.timer = null;
		this.done = this.failed = null;
	}
}
