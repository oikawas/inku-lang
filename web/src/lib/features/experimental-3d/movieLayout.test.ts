import assert from 'node:assert/strict';
import test from 'node:test';
import {readFileSync} from 'node:fs';
import {exposure,logo,logoBox,moviePlan,rate,tiles,type MovieOptions} from './movieLayout';
import {limitMovieDuration} from './movieTiming';

const options:MovieOptions={aspect:'wide',high:false,loop:false,duration:0,music:true,words:true,logo:'off',corner:'br'};
test('movie timing, duration, framing and bitrate estimates use the same sample clock',()=>{
	const cycle=rate*180;
	assert.deepEqual(moviePlan(options,cycle),{width:1920,height:1080,fps:30,step:1600,samples:cycle,
		videoRate:12000000,audioRate:256000,bytes:275760000});
	const vertical=moviePlan({...options,aspect:'tall',high:true,duration:30,music:false},cycle);
	assert.deepEqual([vertical.width,vertical.height,vertical.step,vertical.samples,vertical.bytes],
		[2160,3840,800,30*rate,225000000]);
	assert.equal(moviePlan({...options,duration:60},cycle).samples,60*rate);
	assert.equal(moviePlan({...options,loop:true,duration:30},cycle).samples,cycle);
	assert.equal(moviePlan({...options,duration:30},rate+1).samples,rate+1);
	assert.equal(exposure(0,cycle,true),1);
	assert.equal(exposure(cycle,cycle,true),1);
	assert.equal(exposure(0,cycle,false),0);
	assert.equal(exposure(rate,cycle,false),1);
	assert.equal(exposure(cycle,cycle,false),0);
});

test('share card mosaic is identical and stays in its corner outside the text on every format',()=>{
	const rust=readFileSync(new URL('../../../../../core/crates/inku-app-logic/src/share_card.rs',import.meta.url),'utf8');
	const table=rust.split('const INKU_LOGO_TILES')[1].split('];')[0];
	assert.deepEqual(tiles,[...table.matchAll(/\((\d), (\d), "(#\w+)"\)/g)].map(([,r,c,color])=>[+r,+c,color]));
	for(const aspect of ['wide','tall','square'] as const) for(const high of [true,false]){
		const {width,height}=moviePlan({...options,aspect,high},rate);
		for(const corner of ['tl','tr','bl','br'] as const){
			const {x,y,side}=logoBox(width,height,corner);
			assert.ok(x>0 && y>0 && x+side<width && y+side<height);
			assert.equal(y+side<height*.14,corner[0]==='t');
			assert.equal(y>height*.86,corner[0]==='b');
			assert.equal(x<width/2,corner[1]==='l');
			for(const mode of ['off','mono','color'] as const){
				const colors:string[]=[];
				const ctx={canvas:{width,height},fillStyle:'',beginPath(){},roundRect(){},fill(){},
					fillRect(){colors.push(ctx.fillStyle);}};
				logo(ctx as unknown as CanvasRenderingContext2D,{...options,corner,logo:mode});
				assert.deepEqual(colors,mode==='off'?[]:tiles.map(t=>mode==='mono'?'#171717':t[2]));
			}
		}
	}
});

test('AAC padding is excluded without changing the encoder delay or raw media',()=>{
	const bytes=new Uint8Array(8+28+8+32+8+28);
	const v=new DataView(bytes.buffer);
	const box=(i:number,size:number,name:string)=>{
		v.setUint32(i,size);bytes.set(new TextEncoder().encode(name),i+4);
	};
	box(0,112,'moov');box(8,28,'mvhd');v.setUint32(28,1000);v.setUint32(32,30036);
	box(36,76,'trak');box(44,32,'tkhd');v.setUint32(72,30036);
	box(76,36,'edts');box(84,28,'elst');v.setUint32(96,1);v.setUint32(100,30036);v.setUint32(104,2112);
	limitMovieDuration(bytes,30);
	assert.deepEqual([32,72,100,104].map(i=>v.getUint32(i)),[30000,30000,30000,2112]);
});
