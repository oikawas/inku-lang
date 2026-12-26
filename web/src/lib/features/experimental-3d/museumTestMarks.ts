import { GRID as N, type Look, type RoleMark } from './museumRoles';

type Box=[number,number,number,number];
type Mark={
	source?:number; primitive?:string; color?:string; filled?:boolean; opacity?:number; line?:boolean;
	/** The densest the paint gets, 1 for an even coat. */
	paint?:number; thick?:number;
	inside?:(x:number,y:number)=>boolean; look?:Partial<Look>;
};
/** A mark measured on the grid as if painted in a box of the paper. */
export function mark([x0,y0,x1,y1]:Box,{source=0,primitive='square',color='#204080',filled=true,opacity=1,line=false,paint=1,thick=.1,inside=()=>true,look={}}:Mark={}){
	const mask=new Uint8Array(N*N), edge:Box=[0,0,0,0];
	const cols=new Set<number>(), rows=new Set<number>();
	let left=N,top=N,right=-1,bottom=-1,cover=0;
	for(let y=0;y<N;y++) for(let x=0;x<N;x++){
		const u=(x+.5)/N, v=(y+.5)/N;
		if(u<x0 || u>x1 || v<y0 || v>y1 || !inside(u,v)) continue;
		mask[y*N+x]=1; cover+=1/N/N; cols.add(x); rows.add(y);
		left=Math.min(left,x); right=Math.max(right,x); top=Math.min(top,y); bottom=Math.max(bottom,y);
		if(!x) edge[0]+=1/N;
		if(x===N-1) edge[1]+=1/N;
		if(!y) edge[2]+=1/N;
		if(y===N-1) edge[3]+=1/N;
	}
	let crest=1,foot=0;
	for(const x of cols){
		let y=0;
		while(!mask[y*N+x]) y++;
		crest=Math.min(crest,y/N); foot=Math.max(foot,y/N);
	}
	const mid:[number,number]=[(x0+x1)/2,(y0+y1)/2], solid=!line && filled;
	const whole=(x1-x0)*(y1-y0), on=(Math.min(1,x1)-Math.max(0,x0))*(Math.min(1,y1)-Math.max(0,y0));
	const measured:Look={mask,hold:mask,cover,firm:1,edge,acrossX:cols.size>=.95*N,acrossY:rows.size>=.95*N,relief:foot-crest,
		front:solid?cover:0,beyond:whole>0?1-on/whole:0,filling:paint*opacity,density:paint,face:whole,spill:0,width:Math.min(x1-x0,y1-y0),
		margin:0,box:[left/N,top/N,(right+1)/N,(bottom+1)/N],mid,centre:mid,heart:mid,size:[x1-x0,y1-y0,thick],reach:thick/2,...look};
	const mesh:RoleMark['mesh']={primitive:line?'line':primitive,color,filled:solid,opacity,axis:line?new Float32Array(4):undefined};
	return {source,mesh,look:measured};
}
