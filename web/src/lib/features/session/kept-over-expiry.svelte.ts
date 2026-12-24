/**
 * What an author had unfinished when their session ended by itself. It stays in
 * this page's memory only, for that author alone: another account's sign-in, or
 * the author's own sign-out, drops it.
 */
export class KeptOverExpiry<T> {
	private held = $state.raw<{ owner: string; value: T } | null>(null);

	/** Something waits for its author to sign in again. */
	get waiting(): boolean {
		return this.held !== null;
	}

	/** Null when nothing is unfinished. What still waits to be put back for the same author stays. */
	keep(owner: string, value: T | null): void {
		if (value !== null) this.held = { owner, value };
		else if (this.held?.owner !== owner) this.held = null;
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
