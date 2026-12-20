const key='inku.ddl3d.museum.intro';
let session:boolean|undefined;

export function readMuseumIntro(){
	if(session!==undefined) return session;
	try {return localStorage.getItem(key)!=='off';}
	catch {return true;}
}

export function setMuseumIntro(enabled:boolean){
	try {
		localStorage.setItem(key,enabled?'on':'off');
		session=undefined;
	} catch {session=enabled;}
}

const chamberKey='inku.ddl3d.museum.chamber.v1';
let chamberSession:boolean|undefined;
export function readChamber(){
	if(chamberSession!==undefined) return chamberSession;
	try {return localStorage.getItem(chamberKey)==='on';}
	catch {return false;}
}
export function setChamber(enabled:boolean){
	try {
		localStorage.setItem(chamberKey,enabled?'on':'off');
		chamberSession=undefined;
	} catch {chamberSession=enabled;}
}
