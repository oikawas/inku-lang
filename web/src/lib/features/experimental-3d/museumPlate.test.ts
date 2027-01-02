import test from 'node:test';
import assert from 'node:assert/strict';
import { assignRoles } from './museumRoles';
import { bandsOf, beyondPaper, horizonOf, insetOf, markGroups, pastSide, placesOver, posePlate, seenAt } from './museumPlate';
import { mark } from './museumTestMarks';
import { dropUnused } from './museumTiles';

type Marks=ReturnType<typeof mark>[];
const partsOf=(...marks:Marks)=>assignRoles(marks,marks.map(m=>m.look),new Set([9]));
const box=(turn=0)=>({positions:new Float32Array([[-1,-1],[1,-1],[1,1],[-1,1]].flatMap(([x,y])=>
	[x*Math.cos(turn)-y*Math.sin(turn),x*Math.sin(turn)+y*Math.cos(turn),0]))});

test('past a side ground is mirrored, a cut hill goes on, and what stops short leaves nothing',()=>{
	const [hill]=partsOf(mark([-.2,.6,.4,.9],{primitive:'ellipse'}));
	assert.equal(pastSide(hill,true,box(),true),'real');
	assert.equal(pastSide(hill,true,box(),false),'fold','no paint past the paper');
	assert.equal(pastSide(hill,false,box(),true),'none');
	const [band]=partsOf(mark([0,.7,1,1],{primitive:'ellipse'}));
	assert.equal(pastSide(band,true,box(),true),'fold');
	const [block]=partsOf(mark([-.2,.6,.4,.9]));
	assert.equal(pastSide(block,true,box(),true),'fold','a straight square');
	assert.equal(pastSide(block,true,box(.3),true),'real','a slanted one');
	const tiles=partsOf(...[0,1,2,3].map(k=>mark([k/4,.2,k/4+.25,.4],{source:9,primitive:'ellipse'})));
	assert.equal(pastSide(tiles[1],false,box(),true),'fold');
});

test('the horizon is the top of the ground, or else the foot of the sky',()=>{
	assert.deepEqual(horizonOf(partsOf(mark([0,0,1,.5]),mark([0,.75,1,1]))),{horizon:.75,land:true});
	assert.deepEqual(horizonOf(partsOf(mark([0,0,1,.5]))),{horizon:.5,land:true});
	assert.deepEqual(horizonOf(partsOf(mark([0,.4,1,.5]))),{horizon:.62,land:false});
});

test('the gap a place leaves at the sides is cut off',()=>{
	assert.equal(insetOf(partsOf(mark([0,.7,1,1]))),.012);
	assert.equal(insetOf(partsOf(mark([0,.7,1,1],{look:{margin:.03}}),mark([.2,.2,.3,.3],{look:{margin:.04}}))),.052);
});

test('only bands stand before a chosen scenery',()=>{
	const presence={source:-1,mesh:null,look:mark([0,0,1,1]).look};
	assert.deepEqual(bandsOf(partsOf(presence as Marks[number],mark([0,0,1,1],{source:1}),mark([0,.7,1,1],{source:2}),mark([.2,.2,.3,.3],{source:3}))),[2]);
});

test('a thing takes the tint of the places painted later where it lies, and only theirs',()=>{
	const thing=(x:number,source:number)=>mark([x,.3,x+.1,.4],{source,primitive:'circle'}), band=(top:number,source:number)=>mark([0,top,1,top+.3],{source});
	const parts=partsOf(thing(.1,1),band(.2,2),band(.35,3),thing(.5,4),band(.6,5)), over=placesOver(parts);
	assert.deepEqual(parts.map(p=>p.role==='place'),[false,true,true,false,true]);
	assert.deepEqual([0,3].map(order=>over(order).map(p=>p.order)),[[1,2],[]],'not those elsewhere, nor those under it');
	assert.deepEqual(placesOver(partsOf(thing(.1,1),thing(.1,2)))(0),[]);
});

test('a tile that another took the place of is emptied, and one still shown or tinting is not',()=>{
	const tile=()=>({tile:{width:9,height:9} as HTMLCanvasElement}), place=tile(), thing=tile(), whole=tile(), tinted=tile(), plain=tile();
	dropUnused([thing,whole],[tinted]);
	dropUnused([plain,{...plain}],[plain]);
	assert.deepEqual([place,thing,whole,tinted,plain].map(({tile})=>tile.width*tile.height),[81,0,0,81,81]);
});

test('the painting turns its mirrored back, and the ground rises when seen from above',()=>{
	const front=posePlate(0,0,1,.6), rear=posePlate(180,0,1,.6), side=posePlate(90,0,1,.6), above=posePlate(0,30,1,.6);
	assert.deepEqual([front.front,front.rear,front.floor],[1,0,.6]);
	assert.deepEqual([rear.front,rear.rear],[0,1]);
	assert.deepEqual([side.front,side.rear],[0,0]);
	assert.ok(above.floor<.4 && above.floor>.2);
	assert.equal(posePlate(0,30,0,.6).floor,.6,'at the seam the picture is as painted');

	const ahead=seenAt(.75,.8,front,.6,0), behind=seenAt(.75,.8,rear,.6,0), up=seenAt(.75,.8,above,.6,0);
	assert.ok(Math.abs(ahead.x-.25)<1e-9 && Math.abs(ahead.y-.3)<1e-9 && ahead.clear===1);
	assert.ok(Math.abs(behind.x+.25)<1e-9);
	assert.ok(up.y<ahead.y);
	assert.equal(seenAt(.75,.8,side,.6,0).clear,0);
});

test('the marks are found on the paper, in the frame of a fitted work and in an editable picture',()=>{
	type Node={id:string;children:Node[]};
	const g=(id:string,...children:Node[]):Node=>({id,children}), ids=(root:Node)=>markGroups(root).map(m=>m.id);
	const marks=g('layer_10_content',g('mark',g('layer_10_content'))), ground=g('layer_05_ground',g('fibre'));
	assert.deepEqual(ids(g('',ground,marks)),['layer_10_content']);
	const framed=markGroups(g('',ground,g('inku_fitted_frame',marks)));
	assert.equal(framed[0],marks);
	assert.equal(framed.length,1);
	assert.deepEqual(ids(g('',g('inku_artboard',ground,g('inku_fitted_frame',marks),g('inku_fitted_frame',g('layer_20_presence'))))),
		['layer_10_content','layer_20_presence']);
	assert.deepEqual(ids(g('',ground)),[]);
});

test('the paint past the paper is asked for in short sides, also without a saved ratio',()=>{
	const formats=[{id:'square',ratioW:1,ratioH:1},{id:'oban',ratioW:2,ratioH:3},{id:'long',ratioW:10,ratioH:1}];
	const ask=(work:object)=>beyondPaper({score:{},...work},formats);
	assert.equal(ask({render_canvas_aspect_ratio:2}),1.5);
	assert.equal(ask({render_canvas_aspect_ratio:.5,render_canvas_aspect_id:'square'}),1.5);
	assert.equal(ask({score:{canvas:'oban'}}),.75*1.5);
	assert.equal(ask({score:{canvas:{aspect:'oban'}}}),.75*1.5);
	assert.equal(ask({score:{canvas:'square'},render_canvas_aspect_id:'oban'}),.75*1.5);
	assert.equal(ask({score:{canvas:'long'}}),4);
	assert.equal(ask({score:{canvas:'unknown'}}),.75);
});
