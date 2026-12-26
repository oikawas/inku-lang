// Heavy work on the page's own thread gives it a turn every few milliseconds,
// so that the sound and the picture on screen go on.
const SPELL=8;
/** `always` gives the page its turn however short the work was. */
export type Pause=(always?:boolean)=>Promise<void>;

export function pacer(signal:AbortSignal, spell=SPELL):Pause {
	let since=performance.now();
	return async always=>{
		signal.throwIfAborted();
		if(!always && performance.now()-since<spell) return;
		// A message arrives at once also in a hidden tab, where timers are slowed.
		await new Promise<void>(resolve=>{
			const {port1,port2}=new MessageChannel();
			port1.onmessage=()=>{port1.close();resolve();};
			port2.postMessage(null);
		});
		signal.throwIfAborted();
		since=performance.now();
	};
}
