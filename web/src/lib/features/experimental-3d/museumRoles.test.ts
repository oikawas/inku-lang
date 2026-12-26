import test from 'node:test';
import assert from 'node:assert/strict';
import { assignRoles, suitedView } from './museumRoles';
import { mark } from './museumTestMarks';

type Marks=ReturnType<typeof mark>[];
const roles=(marks:Marks,rows:number[]=[])=>assignRoles(marks,marks.map(m=>m.look),new Set(rows));
const role=(...of:Parameters<typeof mark>)=>{const [p]=roles([mark(...of)]);return p.kind?`${p.role} ${p.kind}`:p.role;};
const peak=(u:number,v:number)=>v>.2+Math.abs(u-.5);

test('each kind of mark takes its part in the picture',()=>{
	assert.equal(role([0,0,1,.6]),'place ground');
	assert.equal(role([.1,.2,.9,.7],{inside:peak}),'mass');
	assert.equal(role([.1,.2,.9,.7],{inside:peak,filled:false}),'sheet');
	assert.equal(role([.3,.5,.6,1]),'mass','a torso cut by the lower edge');
	assert.equal(role([.3,.5,.6,1],{paint:.3}),'sheet','too thin a paint to be a torso');
	assert.equal(role([.3,.3,.6,.6],{primitive:'circle'}),'solid');
	assert.equal(role([.3,.3,.6,.6],{primitive:'circle',opacity:.5}),'mass');
	assert.equal(role([0,.7,1,.8]),'place across');
	assert.equal(role([.4,0,.47,1]),'place upright');
	assert.equal(role([-.2,.6,.4,.9]),'place cut');
	assert.equal(role([-.02,.6,.4,.9]),'mass','barely past the edge');
	assert.equal(role([.2,.2,.6,.6],{filled:false}),'sheet');
	assert.equal(role([.2,.2,.4,.4],{paint:.4}),'sheet');
	assert.equal(role([.2,.2,.25,.25],{paint:.4}),'sheet','a small loose brush figure');
	assert.equal(role([.2,.2,.6,.6]),'mass');
	assert.equal(role([.2,.2,.3,.3]),'solid');
	assert.equal(role([.2,.2,.6,.22],{line:true}),'line');
	assert.equal(role([0,.5,1,.53],{line:true}),'place streak');
	const presence={source:-1,mesh:null,look:mark([0,0,1,1]).look};
	assert.equal(assignRoles([presence],[presence.look],new Set())[0].kind,'air');
});

test('marks laid side by side are one surface once they fill the picture',()=>{
	const tiles=(count:number)=>Array.from({length:count},(_,k)=>mark([k%4/4,Math.floor(k/4)/4,k%4/4+.25,Math.floor(k/4)/4+.25],{source:3}));
	assert.ok(roles(tiles(16),[3]).every(p=>p.kind==='laid'));
	assert.ok(roles(tiles(16)).every(p=>p.kind!=='laid'),'only marks one instruction set out');
	assert.ok(roles(tiles(4),[3]).every(p=>p.kind==='laid'),'a wide row from edge to edge');
	assert.ok(roles(tiles(3),[3]).every(p=>p.kind!=='laid'));
});

test('a shape inside its like stays a thing with it, on whatever area',()=>{
	const outer=mark([.1,.1,.9,.9],{primitive:'ellipse'}), inner=mark([.2,.2,.8,.8],{primitive:'ellipse'});
	assert.equal(roles([outer])[0].kind,'ground');
	assert.deepEqual(roles([outer,inner]).map(p=>p.role),['mass','mass']);
	assert.equal(roles([outer,mark([.2,.2,.8,.8])])[0].kind,'ground','another shape');
});

test('a work with a place or a large body is shown as a space once solids would break it',()=>{
	const place=mark([0,.9,1,1],{thick:.01});
	const view=(...marks:Marks)=>suitedView(roles([place,...marks],[7]),1);
	assert.equal(view(),'solid','nothing breaks');
	assert.equal(view(mark([.2,.2,.7,.7],{primitive:'ellipse',thick:.2})),'space','a broad face becomes a ball');
	assert.equal(view(mark([.2,.2,.7,.7],{primitive:'ellipse',thick:.05})),'solid');
	assert.equal(view(mark([.2,.2,.7,.7],{thick:.02})),'space','a broad square becomes a board');
	assert.equal(view(mark([.2,.2,.6,.6],{filled:false,opacity:.1})),'space','only a frame is left');
	assert.equal(view(mark([.2,.2,.4,.4],{paint:.4})),'space','gaps close up');
	assert.equal(view(mark([.2,.2,.4,.4],{paint:.4,opacity:.1})),'solid','too faint to matter');
	assert.equal(view(...[0,1,2,3].map(k=>mark([k/4,.2,k/4+.25,.4],{source:7,thick:.01}))),'space','a tiled face becomes a heap');
	const lone=roles([mark([.2,.2,.4,.4],{paint:.4})]);
	assert.equal(suitedView(lone,1),'solid','no place and no large body to keep');
	assert.equal(suitedView(roles([mark([.2,.2,.6,.6],{line:true}),place]),1),'solid','lines do not count');
});

test('a large faint face is worth keeping by itself, an unfilled round is not',()=>{
	const alone=(...of:Parameters<typeof mark>)=>{
		const parts=roles([mark(...of)]);
		assert.equal(parts[0].role,'sheet');
		return suitedView(parts,1);
	};
	assert.equal(alone([.2,.2,.8,.6],{paint:.4}),'space');
	assert.equal(alone([.2,.2,.6,.6],{paint:.4}),'solid','not large enough');
	assert.equal(alone([.2,.2,.8,.8],{primitive:'circle',filled:false,look:{front:.3}}),'solid');
});
