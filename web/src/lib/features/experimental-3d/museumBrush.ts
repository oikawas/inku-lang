// The viewer worker emits six vertices per path ring, then two cap
// centres per dash. Each ring interval and each pair of caps use 36 indices.
// A clipped mesh loses its axis. Never guess brush order from triangle soup.
function trace(points:Float32Array, axis?:Float32Array, indices?:Uint32Array|null) {
	if(!axis || !indices || axis.length*3!==points.length*4) return null;
	const ends:number[]=[], rings:number[]=[], caps:number[]=[];
	let start=0, offset=0, length=0;
	const count=points.length/3;
	while(start<count){
		const first=rings.length;
		let ring=start;
		while(indices[offset]===ring){
			const next=ring+6;
			if(next+6>count || ![indices[offset+1],indices[offset+2]].includes(next)) return null;
			length+=Math.hypot(axis[next*4]-axis[ring*4],axis[next*4+1]-axis[ring*4+1]);
			ends.push(length);
			rings.push(next);
			ring=next;
			offset+=36;
		}
		const cap=ring+6;
		if(first===rings.length || indices[offset]!==cap || cap+2>count) return null;
		for(let i=first;i<rings.length;i++) caps.push(cap);
		start=cap+2;
		offset+=36;
	}
	if(offset!==indices.length || !Number.isFinite(length) || length<=0) return null;
	return {axis,ends,rings,caps,length};
}

export function strokeTip(points:Float32Array, axis?:Float32Array, indices?:Uint32Array|null) {
	const traced=trace(points,axis,indices);
	if(!traced) return null;
	const {ends,rings,caps,length}=traced;
	const tip=new Float32Array(21);
	const result={ring:0,cap:0,tip,continuous:caps[0]===caps[caps.length-1]};
	return (fraction:number)=>{
		const distance=length*Math.max(0,Math.min(1,fraction));
		let low=0, high=ends.length-1;
		while(low<high){
			const mid=(low+high)>>1;
			if(ends[mid]<distance) low=mid+1;
			else high=mid;
		}
		const from=low?ends[low-1]:0;
		const t=ends[low]>from?(distance-from)/(ends[low]-from):0;
		result.ring=rings[low];
		result.cap=caps[low];
		for(let i=0;i<18;i++){
			const j=result.ring*3+i;
			tip[i]=points[j-18]*(1-t)+points[j]*t;
		}
		for(let i=0;i<3;i++) tip[18+i]=(tip[i]+tip[i+9])*.5;
		return result;
	};
}

export const COURSE=32;
/** The way of a brush line for one that is shown as its paint alone: points down
 * and to the right of a centre on the canvas plane, each with the length so far. */
export function strokeCourse([x,y]:readonly number[], points:Float32Array, axis?:Float32Array, indices?:Uint32Array|null) {
	const traced=trace(points,axis,indices);
	if(!traced) return null;
	const {ends,rings,length}=traced, course=new Float32Array(3*COURSE);
	let k=0;
	for(let i=0;i<COURSE;i++){
		const at=length*i/(COURSE-1);
		while(k<ends.length-1 && ends[k]<at) k++;
		const from=k?ends[k-1]:0, t=ends[k]>from?(at-from)/(ends[k]-from):0;
		const a=(rings[k]-6)*4, b=rings[k]*4;
		const {axis}=traced;
		course[3*i]=axis[a]*(1-t)+axis[b]*t-x;
		course[3*i+1]=y-axis[a+1]*(1-t)-axis[b+1]*t;
		course[3*i+2]=at;
	}
	return {placed:course,length};
}

// Normalize against actual geometry, independent of padded filter bounds.
export function paintBounds(points:Float32Array){
	let left=Infinity,right=-Infinity,bottom=Infinity,top=-Infinity;
	for(let i=0;i<points.length;i+=3){
		left=Math.min(left,points[i]); right=Math.max(right,points[i]);
		bottom=Math.min(bottom,points[i+1]); top=Math.max(top,points[i+1]);
	}
	return new Float32Array([left,bottom,1/Math.max(.0001,right-left),1/Math.max(.0001,top-bottom)]);
}
