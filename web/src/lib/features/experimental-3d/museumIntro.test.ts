import assert from 'node:assert/strict';
import test from 'node:test';
import { readFileSync } from 'node:fs';
import { historyListDescription } from '../../historyManagerPresentation';
import { readMuseumIntro, setMuseumIntro, readMusic, setMusic } from './museumIntro';

test('Exhibit reads the existing browser preference again at each entry',()=>{
	const old=Object.getOwnPropertyDescriptor(globalThis,'localStorage');
	const store=new Map<string,string>();
	try {
		Object.defineProperty(globalThis,'localStorage',{configurable:true,value:{
			getItem:(key:string)=>store.get(key)??null,setItem:(key:string,value:string)=>store.set(key,value)
		}});
		assert.equal(readMuseumIntro(),true);
		store.set('inku.ddl3d.museum.intro','off');
		assert.equal(readMuseumIntro(),false);
		assert.equal(readMusic(),'off');
		store.set('inku.ddl3d.museum.chamber.v1','on');
		assert.equal(readMusic(),'on');
		setMusic('painting');
		assert.equal(readMusic(),'painting');
		setMusic('unknown');
		assert.equal(readMusic(),'off');
		assert.equal(readMuseumIntro(),false);
		setMuseumIntro(true);
		assert.equal(store.get('inku.ddl3d.museum.intro'),'on');
		setMuseumIntro(false);
		assert.equal(readMuseumIntro(),false);
	} finally {
		if(old) Object.defineProperty(globalThis,'localStorage',old);
		else Reflect.deleteProperty(globalThis,'localStorage');
	}
});

test('every context made for the exhibition or a movie is let go, also when the part is taken away or fails',()=>{
	const read=(name:string)=>readFileSync(new URL(name,import.meta.url),'utf8');
	assert.match(read('./Museum.svelte'),/\{@attach canvas=>\{canvases\.set\(id,canvas\);return \(\)=>\{releaseBoard\(canvas\);/);
	const movie=read('./movie.ts'), tried=movie.indexOf('\ttry {\n\t\tscene=await prepareMuseum(surface,');
	assert.ok(tried>0 && movie.indexOf('releaseBoard(surface)',movie.indexOf('} finally {',tried))>0);
	assert.match(movie,/ctx\.isContextLost\?\.\(\)/,'Safari has none');
});

test('the same description without its leading number goes to the exhibition and movie',()=>{
	const src=readFileSync(new URL('./Museum.svelte',import.meta.url),'utf8');
	assert.ok(src.includes('const description=$derived(historyListDescription(rawDescription))'));
	assert.ok(src.includes('<p>{description}</p>'));
	assert.ok(src.includes('title,description,sky:background'));
	assert.equal(historyListDescription('  #123　川の光 #2'),'川の光 #2');
	assert.equal(historyListDescription('#3\n花\n雨'),'花\n雨');
	assert.equal(historyListDescription('#42'),'');
	assert.equal(historyListDescription('#色 の #7'),'#色 の #7');
});
