type Painted = {
	sourceIndex:number; relatedSourceIndex?:number; role:string;
	appearance?:{bounds:number[]; objectBox?:number[]; boxedBounds?:number[]};
	color:string; primitive:string; filled:boolean; opacity:number;
};

// Use the registered adapter's solid colour and original canvas coordinates.
// Viewpoint, lighting, background, display size and elapsed time have no vote.
export function scoreMarks(scene:{canvas:[number,number];meshes:Painted[]}, painting:boolean){
	const [w,h]=scene.canvas;
	const grid=(v:number)=>Math.max(0,Math.min(1024,Math.round(1024*v)));
	const marks=[];
	for(const mesh of scene.meshes){
		if(!mesh.appearance || mesh.role==='pair-fill' || (painting && !(mesh.opacity>0)))continue;
		// An object counts as the box it was placed in, and so does its effect on a line.
		const [x,y,bw,bh]=mesh.appearance.objectBox ?? mesh.appearance.boxedBounds ?? mesh.appearance.bounds;
		const left=grid(x/w),right=grid((x+bw)/w),top=grid(y/h),bottom=grid((y+bh)/h);
		if(left>=right || top>=bottom)continue;
		const mark={source:mesh.sourceIndex,related:mesh.relatedSourceIndex??null,
			x:(left+right)>>1,y:(top+bottom)>>1,width:right-left,height:bottom-top};
		if(!painting) {marks.push(mark);continue;}
		const hex=/^#([0-9a-f]{6})$/i.exec(mesh.color);
		const value=hex?parseInt(hex[1],16):0x808080;
		marks.push({mark,rgb:[value>>16,(value>>8)&255,value&255],primitive:mesh.primitive,filled:mesh.filled});
	}
	return marks;
}
