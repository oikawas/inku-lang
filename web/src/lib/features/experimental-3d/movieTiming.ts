// AAC encoders flush whole packets. Limit presentation to the chosen
// interval, preserving decoder priming, packet tables and the media itself.
// Only used on our own non-fragmented MP4's final moov, never imported files.
export function limitMovieDuration(bytes:Uint8Array,seconds:number){
	const view=new DataView(bytes.buffer,bytes.byteOffset,bytes.byteLength);
	const u32=(i:number)=>view.getUint32(i);
	let scale=0;
	function walk(start:number,end:number){
		for(let i=start;i+8<=end;){
			const size=u32(i);
			if(size<8 || i+size>end) throw Error('invalid MP4 metadata');
			const name=String.fromCharCode(...bytes.subarray(i+4,i+8));
			const p=i+8;
			if(name==='moov'||name==='trak'||name==='edts') walk(p,i+size);
			else if(name==='mvhd'||name==='tkhd'||name==='elst'){
				const version=bytes[p];
				if(version>1) throw Error('unexpected MP4 version');
				const extra=version*8;
				const offset=p+(name==='elst'?8:(name==='mvhd'?16:20)+extra);
				if(offset+4+version*4>i+size) throw Error('short MP4 header');
				if(name==='mvhd') scale=u32(offset-4);
				if(!scale) throw Error('missing MP4 time scale');
				// A single edit skips encoder priming. Do not alter compound edits.
				if(name!=='elst'||u32(p+4)===1){
					const ticks=Math.round(seconds*scale);
					if(version===1){
						if(view.getBigUint64(offset)>BigInt(ticks)) view.setBigUint64(offset,BigInt(ticks));
					}else if(u32(offset)>ticks) view.setUint32(offset,ticks);
				}
			}
			i+=size;
		}
	}
	walk(0,bytes.length);
}
