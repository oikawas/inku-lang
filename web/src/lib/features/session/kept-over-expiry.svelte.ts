/**
 * What an author had unfinished when their session ended by itself. It stays in
 * this page's memory only, for that author alone: another account's sign-in, or
 * the author's own sign-out, drops it.
 */
export class KeptOverExpiry<T> {
	private held = $state.raw<{ owner: string; value: T; writing: boolean } | null>(null);

	/** Writing waits for its author to sign in again. What is not writing comes back unannounced. */
	get waiting(): boolean {
		return this.held?.writing === true;
	}

	/** Null when nothing is unfinished. Writing that still waits to be put back for
	 *  the same author stays, unless there is newer writing. */
	keep(owner: string, value: T | null, writing = true): void {
		if (this.held?.owner !== owner) this.held = null;
		if (value !== null && (writing || !this.held?.writing)) this.held = { owner, value, writing };
	}

	/** What waits for the account that signed in. For any other account it is dropped. */
	of(owner: string | undefined): T | null {
		if (this.held && this.held.owner !== owner) this.held = null;
		return this.held?.value ?? null;
	}

	drop(): void {
		this.held = null;
	}
}
