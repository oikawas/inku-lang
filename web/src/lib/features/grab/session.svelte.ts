import type { HistoryItem } from '../../historyManagerState.svelte.ts';
import type { ApiFetch } from '../../transport/api-fetch.ts';
import type { PlaceId } from '../canvas/place.ts';
import type { WritingBox } from '../work/unfinished-writing.ts';
import { askGrab, GrabRefused, isUnheard, saveGrab, type GrabAnswer, type GrabNotice, type GrabQuestion, type SentMove } from './api.ts';
import {
	bounded, heldAfter, isAtPlace, isStill, movesWith, overlaps, pieceOf, placeReach, sameWay, STILL,
	type GrabHeld, type GrabMove, type GrabPiece, type GrabPoint, type GrabUnit, type GrabWay,
} from './moves.ts';
import type { GrabPicture } from './picture.ts';

type Deps = {
	apiFetch: ApiFetch;
	/** The drawing, read and ready to be shown. */
	loadPicture: (svg: string) => Promise<GrabPicture>;
	/** Puts the saved work on the canvas. */
	onSaved: (item: HistoryItem) => void;
	/** The author went on to something else while it was saved: it is there, and is not opened. */
	onSavedAway: () => void;
	/** The same, and it could not be saved. */
	onKeepLost: (notice: GrabNotice) => void;
	newKey?: () => string;
	/** Runs later; the answer takes it back. */
	after?: (ms: number, run: () => void) => () => void;
};

/** `saved` lasts until the new work's own picture stands on the canvas. */
type Phase = 'off' | 'entering' | 'on' | 'saving' | 'saved';
export type GrabResult = { unit: GrabUnit; place: PlaceId | null };
export type GrabLayers = { below: GrabPicture | null; held: GrabPicture | null; above: GrabPicture | null; /** The move they were drawn with. */ drawnAt: GrabWay };

/** Where the frame is drawn: a box, and how far the thing has moved from it. `rest` is the thing put down, not the one in hand. */
export type GrabFrame = { box: GrabPiece['box']; way: GrabWay; rest: boolean };

/** One press of the pointer, from down until what it did is settled. */
type Press = {
	way: GrabWay;
	/** Where the thing stood when it was taken; null until the thing is known. */
	start: GrabWay | null;
	/** What was held before, to go back to. */
	before: { held: GrabHeld | null; total: GrabWay } | null;
	lifted: 'no' | 'dropped' | 'cancelled';
	/** Nothing to hold is here: true when the pointer does something else instead. `down` says whether it is still pressed. */
	onNothing: (down: boolean) => boolean;
};

/** A move sent as the place it goes to. */
type PlacedMove = Extract<SentMove, { at: string }>;
/** Moves to be laid over the saved picture. */
type Laid = {
	moves: readonly SentMove[];
	/** Those of the last picture that was drawn: where a place that is refused leaves it. */
	before: readonly GrabMove[];
};

const HOVER_REST = 120;
const GO_BACK = 200;
const SAVE_WAITS = [500, 1500];
/** A save that says nothing for so long is asked about once more, then given back to the author. */
const SAVE_ANSWER = 30_000;
const SHOWN_AT_LATEST = 8000;
/** A move drawn faster than this is not called drawing. */
const SLOW = 300;
/** Long enough for the longest refusal to be read out. */
const NOTICE_SHOWN = 7000;
/** What is true of the whole picture, not of the last step. */
const LASTING = new Set<GrabNotice['kind']>(['nothingToMove', 'fitted', 'tooOld', 'unrecorded', 'full']);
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
	/** That move is taking its time. */
	slow = $state(false);
	/** Entering failed for now; it can be tried again. */
	stalled = $state(false);
	/** The list of things and places is open. */
	listOpen = $state(false);
	/** The thing chosen in it. */
	chosen = $state.raw<GrabUnit | null>(null);

	/** Moves asked for and not answered yet: lost with the session like the drawn ones. */
	private pending = $state.raw<Laid | null>(null);
	private epoch = 0;
	/** Whose work it is: another after a sign-out, who hears nothing of the saves before it. */
	private owner = {};
	/** Saves not answered yet, also those the author did not wait for. */
	private saves = $state(0);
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
	private hurry: (() => void) | null = null;
	/** Takes the notice of a step away in a while; null for one that stays. */
	private fading: (() => void) | null = null;
	/** The thing the notice is about. */
	private noticeUnit: number | null = null;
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
	/** The thing pointed at, held or chosen in the list. */
	get frame(): GrabFrame | null {
		const { held, pointed, total } = this;
		if (this.dragging && held) return { box: pieceOf(held).box, way: total, rest: false };
		// The chosen thing as it is now: it may have been moved since it was chosen.
		const other = pointed ?? (this.listOpen ? this.units.find((unit) => unit.id === this.chosen?.id) : null);
		if (other?.alone && other.id !== held?.unit.id) return { box: pieceOf({ unit: other, together: true }).box, way: STILL, rest: false };
		// Put down: only while the band asks what moves together with it.
		if (!held || (!pointed && !this.settling && !this.showsScope)) return null;
		return { box: pieceOf(held).box, way: total, rest: !pointed && !this.settling };
	}
	get canKeep(): boolean { return this.ready && this.moves.length > 0; }
	/** The moves the author has not kept, as unsaved writing. */
	get writing(): WritingBox {
		const { press } = this;
		const pulled = !!press && press.lifted !== 'cancelled' && !isStill(press.way);
		// What is being kept is saved also when the author goes on to something else.
		const count = this.phase === 'saving' || this.phase === 'saved' ? 0 : (this.pending?.moves ?? this.moves).length || Number(pulled);
		return { text: count > 0 ? String(count) : null, settled: null };
	}

	/** A new work is on its way to the Server: leaving the page now may lose it. */
	get keeping(): boolean { return this.saves > 0; }

	// ── In and out ──────────────────────────────────────────

	async begin(workId: string, laid: Laid = { moves: [], before: [] }): Promise<void> {
		if (this.open) return;
		this.workId = workId;
		await this.enter(laid);
	}

	/** Enters once more, with the moves that were to be laid. */
	async again(): Promise<void> {
		if (this.stalled && this.phase === 'on') await this.enter(this.pending ?? { moves: [], before: [] });
	}

	/** `refused` is the place that was taken off these moves, and why. */
	private async enter(laid: Laid, refused: PlacedMove | null = null): Promise<void> {
		const { moves } = laid, epoch = ++this.epoch;
		this.phase = 'entering';
		this.stalled = false;
		this.pending = laid;
		this.quiet();
		try {
			const answer = await this.ask(moves.length ? { moves, draw: 'whole' } : {});
			const whole = answer.svg ? await this.deps.loadPicture(answer.svg) : null;
			if (epoch !== this.epoch) { whole?.release(); return; }
			this.adopt(answer, whole);
			this.pending = null;
			if (!this.canMove) this.say({ kind: 'nothingToMove' });
			else if (refused) this.sayRefused(refused);
		} catch (cause) {
			if (epoch !== this.epoch) return;
			const notice = this.said(cause), last = moves.at(-1);
			// Only the last step was asked for a place that cannot be: what was moved before it stays.
			if (last && 'at' in last && (notice.kind === 'alreadyThere' || notice.kind === 'cannotPlace')) {
				const rest = notice.kind === 'alreadyThere' ? moves.slice(0, -1) as readonly GrabMove[] : laid.before;
				return await this.enter({ moves: rest, before: rest }, last);
			}
			// What may pass keeps the moves for another try.
			this.stalled = notice.kind === 'busy' || notice.kind === 'failed';
			if (!this.stalled) this.pending = null;
			this.say(notice, null, true);
		}
		this.phase = 'on';
	}

	/** Why the last place was not taken, over the picture as it is now. */
	private sayRefused({ about, at }: PlacedMove): void {
		const unit = this.units.find((one) => one.alone && one.alone.lines.join() === about.join());
		const there = !!unit && isAtPlace(heldAfter(null, unit, this.moves), STILL, at as PlaceId);
		this.say({ kind: there ? 'alreadyThere' : 'cannotPlace' }, unit?.id ?? null);
	}

	/** The author signed out: a save still under way tells the next one nothing. */
	forget(): void {
		this.end();
		this.owner = {};
		this.saves = 0;
	}

	/** Puts the saved picture back. A save already sent goes on, but opens nothing. */
	end(): void {
		this.epoch += 1;
		this.asking?.abort();
		this.drawing?.abort();
		this.rest?.();
		this.back?.();
		this.hurry?.();
		this.quiet();
		this.waiting?.tell(undefined);
		this.waiting = this.resting = null;
		this.asking = this.drawing = this.rest = this.back = this.hurry = this.pending = null;
		this.press = null;
		this.hit = null;
		this.saveKey = null;
		this.savedId = this.workId = null;
		this.moves = this.units = this.entered = [];
		this.held = this.pointed = this.chosen = null;
		this.total = STILL;
		this.dragging = this.settling = this.slow = this.stalled = this.listOpen = this.goingBack = false;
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

	toKeep(): { workId: string; laid: Laid } | null {
		const laid = this.pending ?? { moves: this.moves, before: this.moves };
		return this.workId && this.phase !== 'saved' && laid.moves.length ? { workId: this.workId, laid } : null;
	}

	// ── The pointer ─────────────────────────────────────────

	/** The pointer stopped over the picture, or left it. */
	hover(at: GrabPoint | null, reach = 0): void {
		if (this.press) return;
		this.rest?.();
		this.rest = null;
		const resting = this.resting = {};
		if (!at || !this.isOverPointed(at, reach)) this.pointed = null;
		if (!at || !this.ready) return;
		if (this.fresh(at)) { this.point(this.hit!.unit); return; }
		this.rest = this.deps.after(HOVER_REST, () => {
			if (this.ready) void this.pick(at, reach).then((unit) => { if (unit !== undefined && this.ready && this.resting === resting) this.point(unit); }, () => {});
		});
	}

	private point(unit: GrabUnit | null): void {
		this.pointed = unit;
		if (unit && unit.id !== this.noticeUnit) this.hush();
	}

	/** The pointer is still where the pointed thing may be; past that, its glow goes before the next answer. */
	private isOverPointed(at: GrabPoint, reach: number): boolean {
		if (!this.pointed) return false;
		const [left, top, right, bottom] = pieceOf({ unit: this.pointed, together: true }).box;
		return at.x >= left - reach && at.x <= right + reach && at.y >= top - reach && at.y <= bottom + reach;
	}

	/** `onNothing` may be called before this returns: what is here can be known already. */
	down(at: GrabPoint, reach: number, onNothing: (down: boolean) => boolean): boolean {
		if (!this.ready || !this.canMove) return false;
		this.arrive();
		this.rest?.();
		this.rest = null;
		const press: Press = this.press = { way: STILL, start: null, before: null, lifted: 'no', onNothing };
		this.quiet();
		if (this.fresh(at)) this.take(press, this.hit!.unit);
		else void this.pick(at, reach).then((unit) => {
			if (unit !== undefined) this.take(press, unit);
			else if (this.press === press) this.press = null;
		}, (cause) => {
			if (this.press !== press) return;
			this.press = null;
			this.say(this.said(cause));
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
			if (press.lifted !== 'cancelled' && !press.onNothing(press.lifted === 'no')) this.say({ kind: 'nothingHere' });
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
		this.say({ kind: 'full' });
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

	showList(open: boolean, chosen: GrabUnit | null = this.chosen): void {
		this.listOpen = open;
		this.choose(chosen);
	}

	/** Names a thing in the list; it is not moved. */
	choose(unit: GrabUnit | null): void {
		this.chosen = unit;
		this.hush();
	}

	/** What a place would come to for this thing, before it is asked for. */
	reach(unit: GrabUnit, at: PlaceId): ReturnType<typeof placeReach> {
		const next = heldAfter(this.held, unit, this.moves);
		return placeReach(next, next === this.held ? this.total : STILL, at);
	}

	/** The same move with, or without, what lies over the thing. */
	setTogether(together: boolean): void {
		if (!this.ready) return;
		this.arrive();
		if (!this.held || this.held.together === together) return;
		const next = { ...this.held, together };
		this.quiet();
		if (isStill(this.total)) { this.held = next; return; }
		void this.settle(next, bounded(this.total, pieceOf(next)), { held: this.held, total: this.total }, null);
	}

	/** Moves a thing to one of the nine places, without the picture. */
	place(unit: GrabUnit, at: PlaceId): void {
		if (!this.ready || !unit.alone) return;
		this.arrive();
		this.quiet();
		const next = heldAfter(this.held, unit, this.moves);
		if (this.isFull(next)) return;
		if (this.reach(unit, at) === 'stuck') { this.say({ kind: 'cannotPlace' }, unit.id); return; }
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
		this.pending = { moves, before: this.moves };
		const calm = this.hurry = this.deps.after(SLOW, () => { if (epoch === this.epoch && this.settling) this.slow = true; });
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
					this.say({ kind: isAtPlace(next, last, at) ? 'alreadyThere' : 'cannotPlace' }, next.unit.id);
					return;
				}
				const whole = answer.svg ? await this.deps.loadPicture(answer.svg) : null;
				if (epoch !== this.epoch) { whole?.release(); return; }
				this.adopt(answer, whole);
				this.held = next;
				this.total = { dx: last.dx, dy: last.dy };
			}
			// Stopped at the paper's edge, it is not at the place that was asked for.
			this.result = { unit: next.unit, place: at && !isAtPlace(next, this.total, at) ? null : place };
		} catch (cause) {
			if (epoch !== this.epoch) return;
			let notice = this.said(cause);
			// No move at all: the place is where it stood before it was ever moved, or it cannot go toward it.
			if (at && notice.kind === 'alreadyThere') {
				if (!isAtPlace(next, STILL, at)) notice = { kind: 'cannotPlace' };
				else if (before.held === next && !isStill(before.total)) return await this.settle(next, STILL, before, place);
			}
			this.say(notice, next.unit.id);
			this.goBack(before);
		} finally {
			calm();
			if (epoch === this.epoch) {
				this.settling = this.slow = false;
				this.pending = null;
			}
		}
	}

	/** One new work with every move. The author may go on to something else meanwhile; it is saved all the same. */
	async keep(): Promise<void> {
		if (!this.canKeep) return;
		this.arrive();
		const { epoch, owner, moves } = this, workId = this.workId!;
		this.phase = 'saving';
		this.listOpen = false;
		this.quiet();
		const of = JSON.stringify(moves);
		if (this.saveKey?.of !== of) this.saveKey = { of, key: this.deps.newKey() };
		this.saves += 1;
		let item: HistoryItem | null = null, notice: GrabNotice | null = null;
		try {
			item = await this.save(workId, moves, this.saveKey, owner);
		} catch (cause) {
			notice = this.said(cause);
		}
		if (owner !== this.owner) return;
		this.saves -= 1;
		if (epoch !== this.epoch) {
			if (notice) this.deps.onKeepLost(notice);
			else this.deps.onSavedAway();
			return;
		}
		if (notice) {
			// The work kept under this key is in the trash: the next one is another work.
			if (notice.kind === 'keptInTrash') this.saveKey = null;
			this.say(notice, null, true);
			this.phase = 'on';
			return;
		}
		this.savedId = item!.id ?? null;
		this.phase = 'saved';
		this.deps.onSaved(item!);
		if (this.phase === 'saved') this.back = this.deps.after(SHOWN_AT_LATEST, () => this.end());
	}

	/** A question whose answer never came is asked again under the same key, so there is only one work. */
	private async save(workId: string, moves: readonly GrabMove[], under: { key: string }, owner: object): Promise<HistoryItem> {
		let renewed = false;
		for (let attempt = 0; ;) {
			const controller = new AbortController();
			const heard = this.deps.after(SAVE_ANSWER, () => controller.abort());
			try {
				return await saveGrab(this.deps.apiFetch, workId, moves, under.key, controller.signal).finally(heard);
			} catch (cause) {
				if (owner !== this.owner) throw cause;
				if (cause instanceof GrabRefused && cause.code === 'idempotency_conflict' && !renewed) {
					renewed = true;
					under.key = this.deps.newKey();
					continue;
				}
				if (!isUnheard(this.said(cause)) || attempt >= SAVE_WAITS.length) throw cause;
				await new Promise<void>((resolve) => this.deps.after(SAVE_WAITS[attempt], resolve));
				if (owner !== this.owner) throw cause;
				attempt = controller.signal.aborted ? SAVE_WAITS.length : attempt + 1;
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

	private say(notice: GrabNotice, unit: number | null = null, stays = LASTING.has(notice.kind)): void {
		this.quiet();
		this.notice = notice;
		this.noticeUnit = unit;
		this.fading = stays ? null : this.deps.after(NOTICE_SHOWN, () => this.hush());
	}

	/** Takes back what was said about the last step; what is true of the whole picture stays. */
	private hush(): void {
		if (!this.fading) return;
		this.fading();
		this.fading = this.notice = null;
	}

	/** A new step: nothing said before it holds. */
	private quiet(): void {
		this.fading?.();
		this.fading = this.notice = this.result = null;
		this.noticeUnit = null;
	}

	private said(cause: unknown): GrabNotice {
		return cause instanceof GrabRefused ? cause.notice : { kind: 'failed', detail: null, status: 0 };
	}
}
