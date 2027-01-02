import { base } from '$app/paths';
import type { PaintResult } from '../run/current-work';
import { ONPU_WEB_BUILD } from '../onpu/build.generated';
import type { OnpuWorkerReply } from '../onpu/protocol';
import { prepareMuseum } from './museum';
import { exhibitionAudio } from './museumSpace';
import type { MuseumStyle } from './museumStyle';
import type { View } from './museumView';
import { limitMovieDuration } from './movieTiming';
import { releaseBoard } from './relief';
import { skyPhase, type Sky } from './museumSky';
import { exposure, logo, moviePlan, rate, titlePlate, type MovieOptions } from './movieLayout';
import { AudioSample, AudioSampleSource, BufferTarget, CanvasSource, Mp4OutputFormat,
	Output, StreamTarget, canEncodeAudio, canEncodeVideo } from 'mediabunny';

type Source={
	work:PaintResult; viewer:string; music:string; originalScore:string; quietLength:number; cycle:number;
	title:string; description:string; sky:Sky; style:MuseumStyle; view:View;
};

type Picker=(options:{suggestedName:string;types:{description:string;accept:Record<string,string[]>}[]})=>Promise<FileSystemFileHandle>;

// Drive a second synth at encoder speed. Only one half-second chunk is
// outstanding. For a loop, discard the first turn exactly as in steady_cycle_wav.
async function* sound(source:Source,loop:boolean,signal:AbortSignal){
	const root=base+'/'+ONPU_WEB_BUILD.directory;
	const colour=await exhibitionAudio(source.music,source.style);
	signal.throwIfAborted();
	const worker=new Worker(root+'/onpu-worker.js');
	let skip=loop?source.cycle:0, first=true;
	try {
		for(;;){
			signal.throwIfAborted();
			const chunk=await new Promise<Float32Array>((resolve,reject)=>{
				const cancel=()=>reject(signal.reason);
				const done=()=>signal.removeEventListener('abort',cancel);
				signal.addEventListener('abort',cancel,{once:true});
				worker.onerror=()=>{done();reject(Error('synth'));};
				worker.onmessage=({data}:MessageEvent<OnpuWorkerReply>)=>{
					if(data.type==='ready') return;
					done();
					if(data.type==='chunk') {
						colour(data.pcm,data.cyclePosition);
						resolve(data.pcm);
					}
					else reject(Error('synth'));
				};
				worker.postMessage(first?{type:'start',gen:1,chunkFrames:24000,cycleLength:source.cycle,
					wasmUrl:root+'/inku_onpu.wasm',onpu:source.music}:{type:'ack',gen:1,ahead:0});
				first=false;
			});
			const trim=Math.min(skip,chunk.length/2);
			skip-=trim;
			if(trim*2<chunk.length) yield chunk.subarray(trim*2);
		}
	} finally {worker.terminate();}
}

function picker(){
	return (window as Window & {showSaveFilePicker?:Picker}).showSaveFilePicker;
}

export async function checkMovie(options:MovieOptions,cycle:number){
	const {width,height,videoRate,audioRate,bytes}=moviePlan(options,cycle);
	if(!picker() && bytes>400e6) throw Error('size');
	if(!await canEncodeVideo('avc',{width,height,bitrate:videoRate})) throw Error('avc');
	if(options.music && !await canEncodeAudio('aac',{sampleRate:rate,numberOfChannels:2,bitrate:audioRate})) throw Error('aac');
}

export async function saveMovie(source:Source,options:MovieOptions,signal:AbortSignal,progress:(n:number)=>void){
	const {width,height,fps,step,samples,videoRate,audioRate}=moviePlan(options,source.cycle);
	const pick=picker();
	const name='inku-'+width+'x'+height+'.mp4';
	const handle=pick?await pick.call(window,{suggestedName:name,types:[{description:'MP4',accept:{'video/mp4':['.mp4']}}]}):null;
	signal.throwIfAborted();
	const surface=document.createElement('canvas'), composite=document.createElement('canvas');
	composite.width=width; composite.height=height;
	const ctx=composite.getContext('2d',{alpha:false})!;
	const plate=options.words && (source.title.trim()||source.description.trim())?
		titlePlate(width,height,source.title,source.description):null;
	let scene:Awaited<ReturnType<typeof prepareMuseum>>|undefined, pcm:ReturnType<typeof sound>|undefined;
	let file:FileSystemWritableFileStream|undefined, output:Output|undefined;
	try {
		scene=await prepareMuseum(surface,source.work,source.viewer,source.music,source.originalScore,signal,undefined,source.style,source.view);
		if(options.music) pcm=sound(source,options.loop,signal);
		signal.throwIfAborted();
		file=await handle?.createWritable();
		const target=file?new StreamTarget(new WritableStream({
			write:chunk=>file!.write(chunk)
		}),{chunked:true,chunkSize:4*1024*1024}):new BufferTarget();
		const headers:{position:number;data:Uint8Array<ArrayBuffer>}[]=[];
		output=new Output({format:new Mp4OutputFormat({fastStart:false,onMoov:(data,position)=>{
			const copy=data.slice();
			limitMovieDuration(copy,samples/rate);
			headers.push({data:copy,position});
		}}),target});
		const video=new CanvasSource(composite,{codec:'avc',bitrate:videoRate,keyFrameInterval:2});
		output.addVideoTrack(video,{frameRate:fps});
		const audio=pcm?new AudioSampleSource({codec:'aac',bitrate:audioRate}):null;
		if(audio) output.addAudioTrack(audio);
		await output.start();
		let audioAt=0,last=performance.now();
		for(let at=0;at<samples;at+=step){
			signal.throwIfAborted();
			const end=Math.min(samples,at+step);
			while(audio && pcm && audioAt<end){
				const next=await pcm.next();
				if(next.done) throw Error('synth');
				const data=next.value.subarray(0,2*(samples-audioAt));
				if(!options.loop) for(let i=0;i<data.length;i+=2){
					const gain=exposure(audioAt+i/2,samples,false);
					data[i]*=gain; data[i+1]*=gain;
				}
				const sample=new AudioSample({data,format:'f32',sampleRate:rate,numberOfChannels:2,timestamp:audioAt/rate});
				try {await audio.add(sample);} finally {sample.close();}
				audioAt+=data.length/2;
			}
			scene.draw(at,source.sky,skyPhase(at,source.cycle,rate,source.quietLength),[width,height]);
			ctx.drawImage(surface,0,0);
			if(plate && at<7.5*rate){
				ctx.globalAlpha=Math.min(1,7.5-at/rate);
				ctx.drawImage(plate,0,0);
				ctx.globalAlpha=1;
			}
			logo(ctx,options);
			const light=exposure(at,samples,options.loop);
			if(light<1){
				ctx.fillStyle='rgba(0,0,0,'+(1-light)+')';
				ctx.fillRect(0,0,width,height);
			}
			// Safari's 2D contexts cannot be asked.
			if(ctx.isContextLost?.()) throw Error('surface');
			await video.add(at/rate,(end-at)/rate);
			if(performance.now()-last>100){
				progress(end/samples);
				await new Promise(resolve=>setTimeout(resolve,0));
				last=performance.now();
			}
		}
		signal.throwIfAborted();
		await output.finalize();
		output=undefined;
		signal.throwIfAborted();
		for(const header of headers){
			if(file) await file.write({type:'write',...header});
			else if(target instanceof BufferTarget && target.buffer)
				new Uint8Array(target.buffer).set(header.data,header.position);
		}
		signal.throwIfAborted();
		if(file){
			await file.close();
			file=undefined;
		}else if(target instanceof BufferTarget && target.buffer){
			const a=document.createElement('a');
			const url=URL.createObjectURL(new Blob([target.buffer],{type:'video/mp4'}));
			a.href=url; a.download=name; a.click();
			setTimeout(()=>URL.revokeObjectURL(url),60000);
		}else throw Error('empty');
	} finally {
		await pcm?.return(undefined);
		scene?.dispose();
		releaseBoard(surface);
		composite.width=composite.height=0;
		await output?.cancel().catch(()=>{});
		await file?.abort().catch(()=>{});
	}
}
