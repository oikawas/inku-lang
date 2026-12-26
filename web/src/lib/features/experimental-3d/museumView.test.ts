import test from 'node:test';
import assert from 'node:assert/strict';
import { readView, setView, showAs } from './museumView';

const key='inku.ddl3d.museum.view';
function withStorage(storage:Partial<Storage>,run:()=>void){
	const old=Object.getOwnPropertyDescriptor(globalThis,'localStorage');
	Object.defineProperty(globalThis,'localStorage',{configurable:true,value:storage});
	try {run();}
	finally {
		if(old) Object.defineProperty(globalThis,'localStorage',old);
		else Reflect.deleteProperty(globalThis,'localStorage');
	}
}

test('a view is kept per work, the automatic one takes no place, and the oldest go first',()=>{
	const store=new Map<string,string>();
	withStorage({getItem:k=>store.get(k) ?? null,setItem:(k,v)=>{store.set(k,v);}},()=>{
		const kept=()=>(JSON.parse(store.get(key)!) as [string,string][]).map(([id])=>id);
		assert.equal(readView('a'),'auto');
		setView('a','space');
		setView('b','solid');
		assert.deepEqual([readView('a'),readView('b'),readView('c')],['space','solid','auto']);
		setView('b','auto');
		assert.deepEqual(kept(),['a']);
		for(let i=0;i<199;i++) setView(`w${i}`,'solid');
		assert.equal(kept().length,200);
		setView('a','solid');
		setView('new','space');
		assert.equal(kept().length,200);
		assert.deepEqual([readView('w0'),readView('w1'),readView('a')],['auto','solid','solid'],'a new choice counts as the latest');
		setView(null,'space');
		setView('','space');
		assert.equal(readView(null),'auto');
		assert.equal(kept().length,200);
		for(const broken of ['{','{"a":"space"}','[["a","glass"],7]']){
			store.set(key,broken);
			assert.equal(readView('a'),'auto');
		}
	});
});

test('without storage a choice lasts for the session',()=>{
	withStorage({getItem(){throw Error('refused');},setItem(){throw Error('refused');}},()=>{
		setView('a','space');
		assert.equal(readView('a'),'space');
	});
});

test('left open, a picture space that fails gives solids; a choice and a stop are kept',async()=>{
	const run=async(view:'auto'|'solid'|'space',suits:()=>Promise<'solid'|'space'>,broken:string[]=[],stop=new AbortController())=>{
		const made:string[]=[];
		const result=await showAs(view,stop.signal,suits,async shown=>{
			made.push(shown);
			if(broken.includes(shown)) throw Error(shown);
			return shown;
		}).then(({shown})=>shown,error=>error.name==='AbortError'?'stopped':`failed ${error.message}`);
		return [result,...made];
	};
	const space=async()=>'space' as const, solid=async()=>'solid' as const, fails=async():Promise<'space'>=>{throw Error('measure');};
	assert.deepEqual(await run('auto',space),['space','space']);
	assert.deepEqual(await run('auto',solid),['solid','solid']);
	assert.deepEqual(await run('auto',fails),['solid','solid']);
	assert.deepEqual(await run('auto',space,['space']),['solid','space','solid']);
	assert.deepEqual(await run('auto',space,['space','solid']),['failed solid','space','solid']);
	assert.deepEqual(await run('space',fails,['space']),['failed space','space'],'a choice is not replaced');
	assert.deepEqual(await run('solid',fails),['solid','solid']);
	const stop=new AbortController();
	assert.deepEqual(await run('auto',async()=>{stop.abort();throw Error('any');},[],stop),['stopped']);
});
