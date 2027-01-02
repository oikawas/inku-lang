import assert from 'node:assert/strict';
import test from 'node:test';
import { render } from 'svelte/server';
import '../../../../scripts/svelte-ssr-test-hooks.mjs';
import { readMusic } from './museumIntro';
import { readBackdrop, setBackdrop } from './museumSky';
import { readStyle, setStyle, type MuseumStyle } from './museumStyle';

const { Exhibit, LastChoice, museumNotice, OptionsWindow, withinTime } = await import('./museumControls.svelte.ts' as string) as typeof import('./museumControls.svelte');
const { default: MuseumOptions } = await import('./MuseumOptions.svelte' as string);
const { default: MuseumSettings } = await import('../settings/MuseumSettings.svelte' as string);

test('the bar gives one piece of news, what stops the visitor first',()=>{
	const now={status:'idle',preparing:true,switching:true,failed:true,original:true,standard:true} as Parameters<typeof museumNotice>[0];
	assert.equal(museumNotice(now),'stopped');
	assert.equal(museumNotice({...now,status:'error'}),'stopped');
	now.status='playing';
	const said=[];
	for(const over of ['preparing','switching','failed','original','standard'] as const) {
		said.push(museumNotice(now));
		now[over]=false;
	}
	assert.deepEqual([...said,museumNotice(now)],['preparing','switching','failed','original','standard',null]);
	assert.equal(museumNotice({...now,status:'loading'}),'preparing');
});

test('Escape and a press outside spend themselves on the open window',()=>{
	const options=new OptionsWindow();
	assert.equal(options.escape(true),false,'no window: the exhibition ends');
	options.open=true;
	assert.equal(options.escape(true),true);
	assert.equal(options.open,false);
	assert.equal(options.escape(true),false,'the second Escape ends the exhibition');
	options.open=true;
	assert.equal(options.escape(false),false,'an Escape that cannot be held back ends it whole');

	assert.equal(options.press(1,false),false);
	assert.equal(options.open,true,'a press inside leaves it open');
	assert.equal(options.press(1,true),true);
	assert.equal(options.press(2,true),false);
	assert.equal(options.doublePressEnds,false,'the first of the two presses closed the window');
	options.press(1,true);
	options.press(2,true);
	assert.equal(options.doublePressEnds,true);
});

test('only the style chosen last takes effect',async()=>{
	let style:MuseumStyle='quiet';
	const began:string[]=[];
	let release=()=>{};
	const choice=new LastChoice<MuseumStyle>(()=>style,async(next,signal)=>{
		began.push(next);
		await new Promise<void>(done=>{release=done;});
		signal.throwIfAborted();
		if(next==='quiet') throw Error('mix unavailable');
		style=next;
	});
	const first=choice.choose('beat');
	assert.equal(await choice.choose('festival'),'later');
	release();
	await new Promise(done=>setTimeout(done));
	assert.equal(style,'quiet','the value passed over never plays');
	release();
	assert.equal(await first,'done');
	assert.equal(style,'festival');
	assert.deepEqual(began,['beat','festival']);
	const refused=choice.choose('quiet');
	release();
	assert.equal(await refused,'failed');
	assert.equal(style,'festival');
});

test('a change of view and a change of style wait for each other, and a failure keeps what was shown',async()=>{
	type Look={style:string;view:string};
	let now:Look={style:'quiet',view:'solid'}, broken=false;
	const steps:string[]=[];
	const choice=new LastChoice<Look>(()=>now,async(next,signal)=>{
		for(const part of ['style','view'] as const){
			if(next[part]===now[part]) continue;
			await new Promise(done=>setTimeout(done,5));
			signal.throwIfAborted();
			if(part==='view' && broken) throw Error('no scene');
			now={...now,[part]:next[part]};
			steps.push(next[part]);
		}
	},(a,b)=>a.style===b.style && a.view===b.view);
	const first=choice.choose({style:'quiet',view:'space'});
	assert.equal(await choice.choose({style:'beat',view:'space'}),'later');
	assert.equal(await first,'done');
	assert.deepEqual(steps,['beat','space'],'the view is made for the style that is playing');
	assert.equal(await choice.choose({...now}),'done');
	assert.equal(steps.length,2,'the same choice again does nothing');
	broken=true;
	assert.equal(await choice.choose({style:'beat',view:'solid'}),'failed');
	assert.deepEqual(now,{style:'beat',view:'space'});
});

test('a scene made after a loss or a first failure is shown again',()=>{
	const gone:string[]=[], made=(shown:string,name:string)=>({shown,dispose(){gone.push(name);}});
	const exhibit=new Exhibit();
	exhibit.lose();
	assert.deepEqual([exhibit.unavailable,exhibit.shows('solid'),exhibit.shows(undefined)],[true,false,false]);
	exhibit.show(made('solid','a'));
	assert.deepEqual([exhibit.unavailable,exhibit.shows('solid'),exhibit.shows('space')],[false,true,false]);
	exhibit.lose();
	assert.deepEqual([exhibit.unavailable,exhibit.shows('solid')],[true,false],'the same view has to be made again');
	exhibit.show(made('solid','b'));
	exhibit.show(made('space','c'));
	assert.deepEqual([exhibit.unavailable,exhibit.shows('space')],[false,true]);
	exhibit.clear();
	assert.equal(exhibit.scene,undefined);
	assert.equal(exhibit.unavailable,false);
	assert.deepEqual(gone,['a','b','c']);
});

test('the original stays until the scene has painted, and comes back when the scene is lost',()=>{
	const exhibit=new Exhibit(), made=()=>({shown:'solid',dispose(){}}), seen=()=>!!exhibit.scene && exhibit.painted;
	exhibit.show(made());
	assert.equal(seen(),false,'its canvas is black as long as no sound comes');
	exhibit.painted=true;
	assert.equal(seen(),true);
	exhibit.lose();
	assert.equal(seen(),false);
	exhibit.show(made());
	assert.equal(seen(),false);
	exhibit.show(made(),true);
	assert.equal(seen(),true,'another view is painted before it takes the place');
	exhibit.clear();
	assert.equal(exhibit.painted,false);
});

test('a style whose music never comes fails in time, and the next choice begins',async()=>{
	let style='quiet';
	const choice=new LastChoice<string>(()=>style,async(next,attempt)=>{
		const {wait,done}=withinTime(5,new AbortController().signal,attempt);
		try {
			await wait(next==='beat'?new Promise(()=>{}):Promise.resolve());
			style=next;
		} finally {done();}
	});
	assert.equal(await choice.choose('beat'),'failed');
	assert.equal(await choice.choose('festival'),'done');
	assert.equal(style,'festival');
});

test('a change that takes too long, or that nobody waits for, ends',async()=>{
	const never=new Promise<void>(()=>{}), exhibition=new AbortController();
	const slow=withinTime(5,exhibition.signal);
	await assert.rejects(slow.wait(never));
	assert.equal(slow.signal.aborted,true);
	const left=withinTime(1000,exhibition.signal), waiting=assert.rejects(left.wait(never));
	exhibition.abort();
	await waiting;
	assert.equal(withinTime(1000,exhibition.signal).signal.aborted,true);
	const quick=withinTime(5,new AbortController().signal);
	assert.equal(await quick.wait(Promise.resolve(7)),7);
	quick.done();
	await new Promise(done=>setTimeout(done,15));
	assert.equal(quick.signal.aborted,false);
});

test('the settings page and the window show the same saved choices under the same keys',()=>{
	const old=Object.getOwnPropertyDescriptor(globalThis,'localStorage');
	const store=new Map([['inku.ddl3d.museum.chamber.v1','painting'],['inku.ddl3d.museum.intro','off']]);
	const chosen=(body:string)=>[
		...body.matchAll(/<input\b[^>]*type="radio"[^>]*>/g)].filter(([input])=>/ checked/.test(input)).map(([input])=>input.match(/value="(\w+)"/)![1]
	).concat(body.match(/<option[^>]*value="(\w+)"[^>]* selected/)![1], / checked/.test(body.match(/<input type="checkbox"[^>]*>/)![0])?'intro':'no intro');
	try {
		Object.defineProperty(globalThis,'localStorage',{configurable:true,value:{
			getItem:(key:string)=>store.get(key)??null,setItem:(key:string,value:string)=>store.set(key,value)
		}});
		setBackdrop('silk');
		setStyle('beat');
		assert.equal(store.get('inku.ddl3d.museum.background'),'silk');
		assert.equal(store.get('inku.ddl3d.museum.style'),'beat');
		const page=render(MuseumSettings,{props:{}}).body;
		const window=render(MuseumOptions,{props:{backdrop:readBackdrop(),style:readStyle(),onBackdrop(){},onStyle(){}}}).body;
		assert.deepEqual(chosen(page),['beat',readMusic(),'silk','no intro']);
		assert.deepEqual(chosen(window),chosen(page));
		const shown=render(MuseumOptions,{props:{view:'space',onView(){},backdrop:readBackdrop(),style:readStyle(),onBackdrop(){},onStyle(){}}}).body;
		assert.deepEqual(chosen(shown),['space',...chosen(page)],'the view is chosen for one work, in the window alone');
	} finally {
		if(old) Object.defineProperty(globalThis,'localStorage',old);
		else Reflect.deleteProperty(globalThis,'localStorage');
	}
});
