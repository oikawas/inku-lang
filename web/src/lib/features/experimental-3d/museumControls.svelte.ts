import type { OnpuSnapshot } from '../onpu/player';

export type MuseumNotice='stopped'|'preparing'|'switching'|'failed'|'original'|'standard'|null;

/** The bar has one place for news. What stops the visitor comes first. */
export function museumNotice(now:{
	status:OnpuSnapshot['status']; preparing:boolean; switching:boolean; failed:boolean; original:boolean; standard:boolean;
}):MuseumNotice {
	if(now.status==='error' || now.status==='idle') return 'stopped';
	if(now.status==='loading' || now.preparing) return 'preparing';
	if(now.switching) return 'switching';
	if(now.failed) return 'failed';
	if(now.original) return 'original';
	return now.standard?'standard':null;
}

/** The scene on show. Without one the original takes its place, until another
 * scene is made. */
export class Exhibit<S extends {shown:string;dispose():void}> {
	scene=$state.raw<S>();
	unavailable=$state(false);
	/** It has painted its first picture. Until then its canvas is black. */
	painted=$state(false);
	shows(kind:string|undefined) {return !!this.scene && this.scene.shown===kind;}
	show(next:S, painted=false) {
		this.scene?.dispose();
		this.scene=next;
		this.painted=painted;
		this.unavailable=false;
	}
	/** It cannot be drawn any more, or could not be made. */
	lose() {
		this.clear();
		this.unavailable=true;
	}
	clear() {
		this.scene?.dispose();
		this.scene=undefined;
		this.painted=false;
		this.unavailable=false;
	}
}

/** The exhibition's settings window: it is not modal, so the picture under it
 * still hears presses and the exhibition itself still hears Escape. */
export class OptionsWindow {
	open=$state(false);
	/** The window was open when the current run of presses began. */
	#held=false;
	/** A click anywhere in the exhibition. True when it closed the window. */
	press(count:number, outside:boolean) {
		if(count<=1) this.#held=this.open;
		if(!this.open || !outside) return false;
		this.open=false;
		return true;
	}
	/** A double press that began over an open window only closed that window. */
	get doublePressEnds() {return !this.open && !this.#held;}
	/** Escape. True when it is spent on the window and the exhibition goes on. The
	 * browser may refuse to have it held back; the exhibition then ends whole. */
	escape(cancelable:boolean) {
		if(!this.open || !cancelable) return false;
		this.open=false;
		return true;
	}
}

/** Runs `apply` for the value chosen last. Arrow keys pass over values on the way
 * to one: a choice made during a run ends that run, and only the last counts. */
export class LastChoice<T> {
	#wanted!:{value:T};
	#run:AbortController|undefined;
	constructor(private readonly current:()=>T, private readonly apply:(value:T,signal:AbortSignal)=>Promise<void>,
		private readonly same:(a:T,b:T)=>boolean=Object.is) {}
	/** 'later' when a run already under way will take the value up. */
	async choose(value:T):Promise<'done'|'failed'|'later'> {
		this.#wanted={value};
		if(this.#run) {this.#run.abort();return 'later';}
		try {
			for(;;) {
				const now=this.#wanted;
				this.#run=new AbortController();
				let failed=false;
				try {if(!this.same(now.value,this.current())) await this.apply(now.value,this.#run.signal);}
				catch {failed=true;}
				if(now===this.#wanted) return failed?'failed':'done';
			}
		} finally {this.#run=undefined;}
	}
}

/** A signal that also ends with any of `others`, or after `limit` milliseconds.
 * `wait` ends with it, even when the work itself never answers. Call `done` when
 * the work is over. */
export function withinTime(limit:number,...others:AbortSignal[]) {
	const own=new AbortController(), end=()=>own.abort();
	const timer=setTimeout(end,limit);
	for(const other of others){
		if(other.aborted) end();
		other.addEventListener('abort',end,{once:true});
	}
	const {signal}=own;
	return {signal,wait<T>(work:Promise<T>) {
		return new Promise<T>((resolve,reject)=>{
			if(signal.aborted) reject(signal.reason);
			signal.addEventListener('abort',()=>reject(signal.reason),{once:true});
			work.then(resolve,reject);
		});
	},done(){
		clearTimeout(timer);
		for(const other of others) other.removeEventListener('abort',end);
	}};
}
