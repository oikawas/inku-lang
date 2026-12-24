/** A drawing as the page shows it: an address for an `<img>`, let go of when it is no longer shown. */
export type GrabPicture = { url: string; release: () => void };

/** Read in full before it is shown, so that nothing blinks when it takes another's place. */
export async function loadPicture(svg: string): Promise<GrabPicture> {
	const url = URL.createObjectURL(new Blob([svg], { type: 'image/svg+xml' }));
	const image = new Image();
	image.src = url;
	try {
		await image.decode();
	} catch (cause) {
		URL.revokeObjectURL(url);
		throw cause;
	}
	// Held on to, the read picture is what an `<img>` of the same address shows.
	return { url, release: () => { URL.revokeObjectURL(url); image.removeAttribute('src'); } };
}
