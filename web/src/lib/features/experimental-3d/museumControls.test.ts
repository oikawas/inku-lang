import assert from 'node:assert/strict';
import test from 'node:test';
import { render } from 'svelte/server';
import '../../../../scripts/svelte-ssr-test-hooks.mjs';
import { readMusic } from './museumIntro';
import { readBackdrop, setBackdrop } from './museumSky';
import { readStyle, setStyle, type MuseumStyle } from './museumStyle';

const { LastChoice, museumNotice, OptionsWindow } = await import('./museumControls.svelte.ts' as string) as typeof import('./museumControls.svelte');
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
	} finally {
		if(old) Object.defineProperty(globalThis,'localStorage',old);
		else Reflect.deleteProperty(globalThis,'localStorage');
	}
});
