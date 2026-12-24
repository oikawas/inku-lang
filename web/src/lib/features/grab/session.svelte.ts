import type { HistoryItem } from '../../historyManagerState.svelte.ts';
import type { ApiFetch } from '../../transport/api-fetch.ts';
import type { PlaceId } from '../canvas/place.ts';
import type { WritingBox } from '../work/unfinished-writing.ts';
import { askGrab, GrabRefused, saveGrab, type GrabAnswer, type GrabNotice, type GrabQuestion } from './api.ts';
import {
	bounded, heldAfter, isStill, movesWith, overlaps, pieceOf, sameWay, STILL,
	type GrabHeld, type GrabMove, type GrabPoint, type GrabUnit, type GrabWay,
} from './moves.ts';
import type { GrabPicture } from './picture.ts';

type Deps = {
	apiFetch: ApiFetch;
	/** The drawing, read and ready to be shown. */
	loadPicture: (svg: string) => Promise<GrabPicture>;
	/** Puts the saved work on the canvas. */
	onSaved: (item: HistoryItem) => void;
	newKey?: () => string;
	/** Runs later; the answer takes it back. */
	after?: (ms: number, run: () => void) => () => void;
};

/** `saved` lasts until the new work's own picture stands on the canvas. */
type Phase = 'off' | 'entering' | 'on' | 'saving' | 'saved';
export type GrabResult = { unit: GrabUnit; place: PlaceId | null };
export type GrabLayers = { below: GrabPicture | null; held: GrabPicture | null; above: GrabPicture | null; /** The move they were drawn with. */ drawnAt: GrabWay };

/** One press of the pointer, from down until what it did is settled. */
type Press = {
	way: GrabWay;
	/** Where the thing stood when it was taken; null until the thing is known. */
	start: GrabWay | null;
	/** What was held before, to go back to. */
	before: { held: GrabHeld | null; total: GrabWay } | null;
	lifted: 'no' | 'dropped' | 'cancelled';
	/** Nothing to hold is here. `down` says whether the pointer is still pressed. */
	onNothing: (down: boolean) => void;
};

const HOVER_REST = 120;
const GO_BACK = 200;
const SAVE_WAITS = [500, 1500];
const SHOWN_AT_LATEST = 8000;
/** As many moves as one work takes (the Server's limit). */
export const MOST_MOVES = 32;

/**
 * Holding things of the saved picture and moving them, until the picture is
 * kept or put back. Only the moves are held here; the Server draws them over
 * the saved work each time. An answer that comes after the session, the press
 * or the pointed place has changed is dropped.
 */
export class GrabSession {
	phase = $state<Phase>('off');
	workId = $state<string | null>(null);
	moves = $state.raw<readonly GrabMove[]>([]);
	units = $state.raw<readonly GrabUnit[]>([]);
	held = $state.raw<GrabHeld | null>(null);
	/** The held thing's whole move, on top of `held.base`. */
	total = $state.raw<GrabWay>(STILL);
	pointed = $state.raw<GrabUnit | null>(null);
	/** The picture in three while a thing is moved, else the one with every move; neither is the saved picture as it is. */
	layers = $state.raw<GrabLayers | null>(null);
	whole = $state.raw<GrabPicture | null>(null);
	notice = $state.raw<GrabNotice | null>(null);
	/** What the last step came to, to be said. */
	result = $state.raw<GrabResult | null>(null);
	/** The thing goes back by itself, so its way there is shown. */
	goingBack = $state(false);
	dragging = $state(false);
	/** A move is being drawn; the next waits for it. */
	settling = $state(false);
	/** The list of things and places is open. */
	listOpen = $state(false);
	/** The thing chosen in it. */
	chosen = $state.raw<GrabUnit | null>(null);

	private epoch = 0;
	private savedId: string | null = null;
	private entered: readonly GrabUnit[] = [];
	private press: Press | null = null;
	private hit: { at: GrabPoint; reach: number; unit: GrabUnit | null } | null = null;
	/** Where things are asked for: one question at a time, and only the last of those that wait for it. */
	private asking: AbortController | null = null;
	private waiting: { at: GrabPoint; reach: number; tell: (unit: GrabUnit | null | undefined) => void; fail: (cause: unknown) => void } | null = null;
	private resting: object | null = null;
	private drawing: AbortController | null = null;
	private rest: (() => void) | null = null;
	private back: (() => void) | null = null;
	private isBack: (() => void) | null = null;
	private saveKey: { of: string; key: string } | null = null;
	private readonly deps: Required<Deps>;

	constructor(deps: Deps) {
		this.deps = {
			newKey: () => globalThis.crypto.randomUUID?.() ?? `${Date.now()}-${Math.random()}`,
			after: (ms, run) => { const timer = setTimeout(run, ms); return () => clearTimeout(timer); },
			...deps,
		};
	}

	get open(): boolean { return this.phase !== 'off'; }
	/** Things can be taken, moved and changed now. */
	get ready(): boolean { return this.phase === 'on' && !this.settling && !this.press; }
	get canMove(): boolean { return this.units.some((unit) => unit.alone); }
	get showsScope(): boolean { return !!this.held && overlaps(this.held.unit); }
	get canKeep(): boolean { return this.ready && this.moves.length > 0; }
	/** The moves the author has not kept, as unsaved writing. */
	get writing(): WritingBox {
		return { text: this.phase !== 'saved' && this.moves.length > 0 ? String(this.moves.length) : null, settled: null };
	}

	// ── In and out ──────────────────────────────────────────

	async begin(workId: string, moves: readonly GrabMove[] = []): Promise<void> {
		if (this.open) return;
		const epoch = ++this.epoch;
		this.workId = workId;
		this.phase = 'entering';
		this.moves = moves;
		try {
			const answer = await this.ask(moves.length ? { moves, draw: 'whole' } : {});
			const whole = answer.svg ? await this.deps.loadPicture(answer.svg) : null;
			if (epoch !== this.epoch) { whole?.release(); return; }
			this.adopt(answer, whole);
			if (!this.canMove) this.notice = { kind: 'nothingToMove' };
		} catch (cause) {
			if (epoch !== this.epoch) return;
			this.moves = [];
			this.notice = this.said(cause);
		}
		this.phase = 'on';
	}

	/** Puts the saved picture back. A save already sent still completes, but opens nothing. */
	end(): void {
		this.epoch += 1;
		this.asking?.abort();
		this.drawing?.abort();
		this.rest?.();
		this.back?.();
		this.waiting?.tell(undefined);
		this.waiting = this.resting = null;
		this.asking = this.drawing = this.rest = this.back = null;
		this.press = null;
		this.hit = null;
		this.saveKey = null;
		this.savedId = this.workId = null;
		this.moves = this.units = this.entered = [];
		this.held = this.pointed = this.chosen = this.notice = this.result = null;
		this.total = STILL;
		this.dragging = this.settling = this.listOpen = this.goingBack = false;
		this.dropLayers();
		this.show(null);
		this.phase = 'off';
	}

	/** The work on the canvas is this one now, or none that can be moved. */
	follow(workId: string | null): void {
		if (!this.open || workId === this.workId || (this.phase === 'saved' && workId === this.savedId)) return;
		this.end();
	}

	/** The picture of this work stands on the canvas. */
	pictureShown(workId: string | null): void {
		if (this.phase === 'saved' && workId === this.savedId) this.end();
	}

	toKeep(): { workId: string; moves: readonly GrabMove[] } | null {
		return this.workId && this.phase !== 'saved' && this.moves.length ? { workId: this.workId, moves: this.moves } : null;
	}

	// ── The pointer ─────────────────────────────────────────

	/** The pointer stopped over the picture, or left it. */
	hover(at: GrabPoint | null, reach = 0): void {
		if (this.press) return;
		this.rest?.();
		this.rest = null;
		const resting = this.resting = {};
		if (!at) { this.pointed = null; return; }
		if (!this.ready) return;
		if (this.fresh(at)) { this.pointed = this.hit!.unit; return; }
		this.rest = this.deps.after(HOVER_REST, () => {
			if (this.ready) void this.pick(at, reach).then((unit) => { if (unit !== undefined && this.ready && this.resting === resting) this.pointed = unit; }, () => {});
		});
	}

	down(at: GrabPoint, reach: number, onNothing: (down: boolean) => void): boolean {
		if (!this.ready || !this.canMove) return false;
		this.arrive();
		this.rest?.();
		this.rest = null;
		const press: Press = this.press = { way: STILL, start: null, before: null, lifted: 'no', onNothing };
		this.notice = this.result = null;
		if (this.fresh(at)) this.take(press, this.hit!.unit);
		else void this.pick(at, reach).then((unit) => {
			if (unit !== undefined) this.take(press, unit);
			else if (this.press === press) this.press = null;
		}, (cause) => {
			if (this.press !== press) return;
			this.press = null;
			this.notice = this.said(cause);
		});
		return true;
	}

	/** How far the pointer is from where it went down. */
	drag(way: GrabWay): void {
		if (!this.press || this.press.lifted !== 'no') return;
		this.press.way = way;
		this.pull();
	}

	lift(cancelled = false): void {
		const press = this.press;
		if (!press || press.lifted !== 'no') return;
		press.lifted = cancelled ? 'cancelled' : 'dropped';
		// Before the thing is known, taking it settles this too.
		if (press.start) this.settlePress(press);
	}

	/** The way out of a pull, by the keyboard: true when there was one. */
	cancelPull(): boolean {
		const pulling = !!this.press;
		this.lift(true);
		return pulling;
	}

	private take(press: Press, unit: GrabUnit | null): void {
		if (this.press !== press) return;
		if (!unit?.alone) {
			this.press = null;
			this.pointed = null;
			if (press.lifted !== 'cancelled') press.onNothing(press.lifted === 'no');
			return;
		}
		if (press.lifted === 'cancelled') { this.press = null; return; }
		const held = heldAfter(this.held, unit, this.moves);
		if (this.isFull(held)) { this.press = null; return; }
		press.before = { held: this.held, total: this.total };
		if (held !== this.held) this.total = STILL;
		this.held = held;
		this.pointed = null;
		press.start = this.total;
		this.pull();
		if (press.lifted === 'dropped') this.settlePress(press);
		else { this.dragging = true; void this.split(press, held); }
	}

	/** Another thing would be one move more than a work takes. The same thing's go on being one. */
	private isFull(next: GrabHeld): boolean {
		if (next === this.held || this.moves.length < MOST_MOVES) return false;
		this.notice = { kind: 'full' };
		return true;
	}

	private pull(): void {
		const press = this.press;
		if (!press?.start || !this.held) return;
		this.total = bounded({ dx: press.start.dx + press.way.dx, dy: press.start.dy + press.way.dy }, pieceOf(this.held));
	}

	/** The picture in three. Until it comes, and if it does not, only a frame moves. */
	private async split(press: Press, held: GrabHeld): Promise<void> {
		const drawnAt = press.start!;
		const controller = this.drawing = new AbortController();
		const current = () => this.press === press && !controller.signal.aborted;
		try {
			const { layers } = await this.ask({ moves: this.moves, draw: { layers: pieceOf(held).instructions } }, controller.signal);
			if (!layers || !current()) return;
			const read = await Promise.allSettled([layers.below, layers.held, layers.above].map((svg) => svg ? this.deps.loadPicture(svg) : null));
			const pictures = read.map((entry) => entry.status === 'fulfilled' ? entry.value : null);
			if (!current() || read.some((entry) => entry.status === 'rejected')) { for (const picture of pictures) picture?.release(); return; }
			const [below, middle, above] = pictures;
			this.layers = { below, held: middle, above, drawnAt };
		} catch { /* The frame goes on alone; letting go says what is wrong. */ }
	}

	private settlePress(press: Press): void {
		this.press = null;
		this.dragging = false;
		this.drawing?.abort();
		const held = this.held!, start = press.start!;
		if (press.lifted === 'cancelled') { this.goBack(press.before!); return; }
		if (sameWay(this.total, start)) { this.total = start; this.dropLayers(); return; }
		void this.settle(held, this.total, press.before!, null);
	}

	private goBack(to: { held: GrabHeld | null; total: GrabWay }): void {
		const same = this.held === to.held;
		if (!this.layers) { this.held = to.held; this.total = to.total; return; }
		// The parts belong to the thing that was held; the earlier one is named again once it is back.
		this.total = same ? to.total : STILL;
		this.goingBack = true;
		this.isBack = () => {
			this.goingBack = false;
			this.dropLayers();
			this.held = to.held;
			this.total = to.total;
		};
		this.back = this.deps.after(GO_BACK, () => this.arrive());
	}

	/** Ends the way back at once: the next step starts from where the thing belongs. */
	private arrive(): void {
		if (!this.goingBack) return;
		this.back?.();
		this.back = null;
		this.isBack?.();
	}

	/** Whether what is here has been asked already, with these moves. */
	private fresh(at: GrabPoint): boolean {
		return !!this.hit && Math.hypot(this.hit.at.x - at.x, this.hit.at.y - at.y) <= this.hit.reach / 4;
	}

	/** The thing under a point, by the shape of its marks; undefined when nothing asks any more. */
	private pick(at: GrabPoint, reach: number): Promise<GrabUnit | null | undefined> {
		return new Promise((tell, fail) => {
			this.waiting?.tell(undefined);
			this.waiting = { at, reach, tell, fail };
			if (!this.asking) void this.askWhere();
		});
	}

	/** An answer nobody waits for costs the Server as much, so the next question waits for it. */
	private async askWhere(): Promise<void> {
		const epoch = this.epoch;
		while (this.waiting && epoch === this.epoch) {
			const { at, reach, tell, fail } = this.waiting, moves = this.moves;
			this.waiting = null;
			if (this.fresh(at)) { tell(this.hit!.unit); continue; }
			const controller = this.asking = new AbortController();
			try {
				const answer = await this.ask({ moves, point: at, reach }, controller.signal);
				if (epoch !== this.epoch || moves !== this.moves) { tell(undefined); continue; }
				this.units = answer.units;
				this.hit = { at, reach, unit: answer.units.find((unit) => unit.id === answer.picked && unit.alone) ?? null };
				tell(this.hit.unit);
			} catch (cause) {
				if (epoch === this.epoch) fail(cause);
				else tell(undefined);
			}
		}
		if (epoch === this.epoch) this.asking = null;
	}

	// ── The band and the list ───────────────────────────────

	/** The same move with, or without, what lies over the thing. */
	setTogether(together: boolean): void {
		if (!this.ready) return;
		this.arrive();
		if (!this.held || this.held.together === together) return;
		const next = { ...this.held, together };
		this.notice = this.result = null;
		if (isStill(this.total)) { this.held = next; return; }
		void this.settle(next, bounded(this.total, pieceOf(next)), { held: this.held, total: this.total }, null);
	}

	/** Moves a thing to one of the nine places, without the picture. */
	place(unit: GrabUnit, at: PlaceId): void {
		if (!this.ready || !unit.alone) return;
		this.arrive();
		this.notice = this.result = null;
		const next = heldAfter(this.held, unit, this.moves);
		if (this.isFull(next)) return;
		void this.settle(next, at, { held: this.held, total: this.total }, at);
	}

	/** Draws the held thing's move and shows it, or goes back to where it was and says why. */
	private async settle(next: GrabHeld, to: GrabWay | PlaceId, before: { held: GrabHeld | null; total: GrabWay }, place: PlaceId | null): Promise<void> {
		const epoch = this.epoch;
		this.settling = true;
		this.pointed = null;
		this.hit = null;
		const at = typeof to === 'string' ? to : null;
		const moves = at ? [...next.base, { lines: pieceOf(next).lines, at, about: next.unit.alone!.lines }] : movesWith(next, to as GrabWay);
		try {
			if (moves.length === 0) {
				this.adopt({ moves: [], units: [...this.entered] }, null);
				this.held = next;
				this.total = STILL;
			} else {
				const answer = await this.ask({ moves, draw: 'whole' });
				if (epoch !== this.epoch) return;
				const last = moves.length > next.base.length ? answer.moves.at(-1)! : STILL;
				if (at && before.held?.unit.id === next.unit.id && sameWay(last, before.total) && !isStill(before.total)) {
					this.notice = { kind: 'alreadyThere' };
					return;
				}
				const whole = answer.svg ? await this.deps.loadPicture(answer.svg) : null;
				if (epoch !== this.epoch) { whole?.release(); return; }
				this.adopt(answer, whole);
				this.held = next;
				this.total = { dx: last.dx, dy: last.dy };
			}
			this.result = { unit: next.unit, place };
		} catch (cause) {
			if (epoch !== this.epoch) return;
			const notice = this.said(cause);
			// The place is where it stood before it was ever moved.
			if (at && notice.kind === 'alreadyThere' && before.held === next && !isStill(before.total)) return await this.settle(next, STILL, before, place);
			this.notice = notice;
			this.goBack(before);
		} finally {
			if (epoch === this.epoch) this.settling = false;
		}
	}

	/** One new work with every move. A question whose answer never came is asked again under the same key, so there is only one work. */
	async keep(): Promise<void> {
		if (!this.canKeep) return;
		this.arrive();
		const epoch = this.epoch, workId = this.workId!, moves = this.moves;
		this.phase = 'saving';
		this.listOpen = false;
		this.notice = this.result = null;
		const of = JSON.stringify(moves);
		if (this.saveKey?.of !== of) this.saveKey = { of, key: this.deps.newKey() };
		let renewed = false;
		for (let attempt = 0; ;) {
			try {
				const item = await saveGrab(this.deps.apiFetch, workId, moves, this.saveKey.key);
				if (epoch !== this.epoch) return;
				this.savedId = item.id ?? null;
				this.phase = 'saved';
				this.deps.onSaved(item);
				if (this.phase === 'saved') this.back = this.deps.after(SHOWN_AT_LATEST, () => this.end());
				return;
			} catch (cause) {
				if (epoch !== this.epoch) return;
				if (cause instanceof GrabRefused && cause.code === 'idempotency_conflict' && !renewed) {
					renewed = true;
					this.saveKey = { of, key: this.deps.newKey() };
					continue;
				}
				// Nothing was heard, or only from a gateway in between.
				const unheard = !(cause instanceof GrabRefused) || (cause.code === null && cause.notice.kind === 'failed' && cause.notice.status >= 502);
				if (unheard && attempt < SAVE_WAITS.length) {
					await new Promise<void>((resolve) => this.deps.after(SAVE_WAITS[attempt], resolve));
					attempt += 1;
					if (epoch !== this.epoch) return;
					continue;
				}
				this.notice = this.said(cause);
				this.phase = 'on';
				return;
			}
		}
	}

	// ── What is shown ───────────────────────────────────────

	private ask(question: GrabQuestion, signal?: AbortSignal): Promise<GrabAnswer> {
		return askGrab(this.deps.apiFetch, this.workId!, question, signal);
	}

	private adopt(answer: Pick<GrabAnswer, 'moves' | 'units'>, whole: GrabPicture | null): void {
		this.moves = answer.moves;
		this.hit = null;
		this.units = answer.units;
		if (!answer.moves.length) this.entered = answer.units;
		this.show(whole);
		this.dropLayers();
	}

	private show(whole: GrabPicture | null): void {
		const old = this.whole;
		this.whole = whole;
		old?.release();
	}

	private dropLayers(): void {
		const old = this.layers;
		this.layers = null;
		if (old) for (const picture of [old.below, old.held, old.above]) picture?.release();
	}

	private said(cause: unknown): GrabNotice {
		return cause instanceof GrabRefused ? cause.notice : { kind: 'failed', detail: null, status: 0 };
	}
}
