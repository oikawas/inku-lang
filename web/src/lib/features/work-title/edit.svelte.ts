import { HistoryMutationError } from '../history/mutations.ts';
import { holdsUnsavedWriting, type WritingBox } from '../work/unfinished-writing.ts';
import { titleError } from './title.ts';

export type TitleRefusal = NonNullable<ReturnType<typeof titleError>> | 'failed';

/**
 * The title being typed, and the work it is for. It belongs to that work and
 * not to the picture on the canvas: another picture (a finished drawing, a
 * work opened, a neighbour of a trashed one) leaves the text and its work as
 * they are, so it is neither lost nor saved to the wrong work.
 */
export class WorkTitleEdit {
	workId = $state<string | null>(null);
	/** What the work says, to tell it from the one on the canvas. */
	of = $state('');
	draft = $state('');
	saving = $state(false);
	error = $state<TitleRefusal | null>(null);
	/** What was saved last: the picture's own record may not carry it back. */
	saved = $state<{ id: string; title: string | null } | null>(null);
	private opened = $state('');

	/** False while another work's title is being typed: it is not replaced. */
	open(workId: string, title: string | null, of: string): boolean {
		if (this.workId) return false;
		this.workId = workId;
		this.of = of;
		this.draft = this.opened = title ?? '';
		this.error = null;
		return true;
	}

	close(): void {
		this.workId = null;
		this.of = '';
		this.draft = this.opened = '';
		this.error = null;
	}

	/** The work on the canvas is this one now. An editor with nothing typed goes with its work. */
	follow(workId: string | null): void {
		if (this.workId !== workId && !this.saving && this.draft.trim() === this.opened.trim()) this.close();
	}

	get writing(): WritingBox {
		return { text: this.workId ? this.draft : null, settled: this.opened, drawing: this.saving };
	}

	/** The title being typed, to put it back after its author signs in again. */
	toKeep(): { workId: string; of: string; draft: string; opened: string } | null {
		if (!this.workId || !holdsUnsavedWriting({ ...this.writing, drawing: false })) return null;
		return { workId: this.workId, of: this.of, draft: this.draft, opened: this.opened };
	}

	putBack(kept: { workId: string; of: string; draft: string; opened: string }): void {
		this.workId = kept.workId;
		this.of = kept.of;
		this.draft = kept.draft;
		this.opened = kept.opened;
		this.error = null;
	}

	async save(send: (workId: string, title: string) => Promise<string | null>): Promise<void> {
		const id = this.workId;
		if (!id || this.saving) return;
		this.error = titleError(this.draft);
		if (this.error) return;
		this.saving = true;
		try {
			this.saved = { id, title: await send(id, this.draft) };
			if (this.workId === id) this.close();
		} catch (failure) {
			if (this.workId !== id) return;
			const detail = failure instanceof HistoryMutationError ? failure.detail : null;
			this.error = detail === 'title_too_long' ? 'too_long' : detail === 'title_control_character' ? 'control_character' : 'failed';
		} finally {
			this.saving = false;
		}
	}
}
