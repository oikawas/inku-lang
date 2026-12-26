import test from 'node:test';
import assert from 'node:assert/strict';
import { chooseMovement, clusters, findHolds, freedom, makeStage, phrase, type Cycle, type Piece } from './museumStage';

const row={arrangement:{resolved:{recipe:{kind:'grid'}}}},scatter={arrangement:{resolved:{recipe:{kind:'scatter_uniform'}}}};
function piece(source:number,k:number,line=false,size=.05):Piece {
	const x=k*.1;
	return {source,w:size,h:size,mesh:{layerZ:k%5*.1,...(line?{axis:new Float32Array(4)}:{}),
		positions:new Float32Array([x,0,0,x+.05,0,0,x,.05,0])}};
}
const many=(source:number,n:number,line=false,size?:number)=>Array.from({length:n},(_,k)=>piece(source,k+source*100,line,size));
function cycle(beats:number,bars:number,beat=24000):Cycle {
	return {bars,beats_per_bar:beats,beat_samples:beat,length_samples:bars*beats*beat};
}

test('the making of a work chooses its movement',()=>{
	assert.equal(chooseMovement([...many(0,8,true),...many(1,2)],[row,row]),'wave');
	assert.equal(chooseMovement([...many(0,7,true),...many(1,3)],[row,row]),null);
	assert.equal(chooseMovement([...many(0,10),...many(1,10)],[scatter,row]),'scatter');
	assert.equal(chooseMovement([...many(0,9),...many(1,11)],[scatter,row]),'block');
	assert.equal(chooseMovement(many(0,19),[row]),null);
	assert.equal(chooseMovement(many(0,40,false,.3),[row]),null);
	// Marks drawn one by one are neither rows nor scatters.
	const single=Array.from({length:30},(_,k)=>piece(k+2,k));
	assert.equal(chooseMovement(single,single.map(()=>row)),null);
	assert.equal(chooseMovement([...single,...many(0,2)],[scatter,row,...single.map(()=>row)]),'scatter');
});

test('a work without a record of its placing keeps the present movement',()=>{
	for(const old of [{},{arrangement:null},{arrangement:{count:30}}]){
		assert.equal(chooseMovement(many(0,30),[old]),null);
		assert.equal(chooseMovement(many(0,30,true),[old]),null);
	}
	assert.equal(chooseMovement(many(0,30),[{arrangement:{type:'scatter'}}]),'scatter');
});

test('phrases start on bar lines and divide the cycle in every metre',()=>{
	for(const beats of [3,4,5,6,7]) for(const bars of [1,6,7,12,15,60]) for(const wanted of [[4,3,5,2],[2,4,3,5]]){
		const c=cycle(beats,bars),p=phrase(c,wanted);
		assert.equal(p.length%(beats*c.beat_samples),0);
		assert.equal(p.length*p.count,c.length_samples);
		assert.equal(p.beats*c.beat_samples,p.length);
	}
	assert.equal(phrase(cycle(3,7),[2,4,3,5]).count,1);
});

const works={wave:many(0,24,true),scatter:many(0,30),block:[0,1,2].flatMap(s=>many(s,10))};
test('the end of the cycle meets its beginning in every metre and nothing jumps',()=>{
	for(const kind of ['wave','scatter','block'] as const) for(const beats of [3,4,5,6,7]) for(const bars of [7,12]){
		const c=cycle(beats,bars),pieces=works[kind],stage=makeStage(kind,pieces,1,c,[]);
		const p=phrase(c,kind==='wave'?[4,3,5,2]:[2,4,3,5]);
		const near=(a:number,b:number)=>{
			assert.ok(Math.abs(stage.yaw(a)-stage.yaw(b))<.01);
			for(const order of pieces.keys()){
				const x=stage.at(order,a)!,y=stage.at(order,b)!;
				for(const key of ['x','y','z','angle','scale','glow'] as const)
					assert.ok(Math.abs(x[key]-y[key])<.005,`${kind} ${beats} ${bars} ${key}`);
			}
		};
		for(let k=1;k<=p.count;k++) near(k*p.length-1,k*p.length%c.length_samples);
		assert.deepEqual(stage.at(3,1234),stage.at(3,c.length_samples+1234));
	}
});

test('a crest visits the lines in order, then all of them spring at the bar line',()=>{
	const c=cycle(3,12),stage=makeStage('wave',works.wave,1,c,[]),{length}=phrase(c,[4,3,5,2]);
	const peak=(order:number)=>{
		let best=0,at=0;
		for(let f=Math.round(length*.2);f<length*.49;f+=240){
			const glow=stage.at(order,f)!.glow;
			if(glow>best){best=glow;at=f;}
		}
		return at;
	};
	assert.ok(peak(4)<peak(10) && peak(10)<peak(16));
	assert.ok(stage.at(5,length-1)!.glow<.01 && stage.at(5,length+4800)!.glow>.4);
	assert.equal(makeStage('wave',[...works.wave,piece(1,99)],1,c,[]).at(24,length),undefined);
});

test('scattered marks lose their order for one phrase and find it in the next',()=>{
	const c=cycle(4,12),stage=makeStage('scatter',works.scatter,1,c,[]),{length}=phrase(c,[2,4,3,5]);
	const moved=(phraseIndex:number)=>works.scatter.filter((_,i)=>Math.abs(stage.at(i,phraseIndex*length)!.z)>.05).length;
	assert.deepEqual([moved(0),moved(2),moved(4)],[0,0,0]);
	assert.ok(moved(1)>10 && moved(3)>10);
});

test('marks of one instruction trade depths together',()=>{
	const pieces=works.block.map((p,i)=>({...p,mesh:{...p.mesh!,layerZ:Math.floor(i/10)*.3}}));
	const c=cycle(4,12),stage=makeStage('block',pieces,1,c,[]),{length}=phrase(c,[2,4,3,5]);
	let changed=false;
	for(let f=0;f<c.length_samples;f+=length/8) for(const s of [0,1,2]){
		const first=stage.at(10*s,f)!;
		changed||=Math.abs(first.z)>.1;
		for(let k=1;k<10;k++) assert.deepEqual(stage.at(10*s+k,f),first);
	}
	assert.ok(changed);
	assert.equal(makeStage('block',[...pieces,piece(3,0,false,.5)],1,c,[]).at(30,length/3),undefined);
});

test('overlapping small marks form one unit, large ones none',()=>{
	const at=(x:number,size=.05)=>({...piece(0,0,false,size),mesh:{layerZ:0,positions:new Float32Array([x,0,0,x+.05,.05,0])}});
	const groups=clusters([at(0),at(.01),at(.5),at(0,.5)]);
	assert.equal(groups.get(0),groups.get(1));
	assert.notEqual(groups.get(0),groups.get(2));
	assert.equal(groups.has(3),false);
});

test('the wave adds nothing to a viewpoint that a returning phrase holds still',()=>{
	const c=cycle(4,12),hold=[480000,600000];
	const clock=(f:number)=>f-Math.min(Math.max(f,hold[0]),hold[1])+hold[0];
	const holds=findHolds(f=>({open:1,yaw:clock(f)/1e4,blend:clock(f)/1e6%1}),c.length_samples);
	assert.equal(holds.length,1);
	assert.ok(holds[0][0]<=hold[0] && holds[0][1]>=hold[1] && holds[0][1]-holds[0][0]<130000);
	const stage=makeStage('wave',works.wave,1,c,holds),free=makeStage('wave',works.wave,1,c,[]);
	for(let f=hold[0];f<=hold[1];f+=2400) assert.ok(stage.yaw(f)===0 && free.yaw(f)!==0);
	assert.equal(freedom(holds,hold[0]-96000),1);
	for(let f=0;f<c.length_samples;f+=480) assert.ok(Math.abs(freedom(holds,f+480)-freedom(holds,f))<.02);
	// A short work never turns. Its focus still tells a hold from a pause.
	assert.equal(findHolds(f=>({open:1,yaw:0,blend:f/1e7}),c.length_samples).length,0);
	assert.equal(findHolds(()=>({open:0,yaw:0,blend:0}),c.length_samples).length,0);
});
