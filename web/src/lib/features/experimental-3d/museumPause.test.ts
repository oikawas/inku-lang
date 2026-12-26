import test from 'node:test';
import assert from 'node:assert/strict';
import { pacer } from './museumPause';

test('work gives way after its spell, at once when told to, and stops when nobody waits for it',async()=>{
	const leave=new AbortController(), short=pacer(leave.signal,1e9), long=pacer(leave.signal,0);
	let turns=0;
	const waiting=setInterval(()=>turns++,0);
	try {
		for(let i=0;i<50;i++) await short();
		assert.equal(turns,0);
		const until=performance.now()+30;
		while(performance.now()<until) await long();
		assert.ok(turns>0);
		const before=turns, again=performance.now()+30;
		while(performance.now()<again) await short(true);
		assert.ok(turns>before);
	} finally {clearInterval(waiting);}
	leave.abort();
	await assert.rejects(short());
	await assert.rejects(long(true));
});
