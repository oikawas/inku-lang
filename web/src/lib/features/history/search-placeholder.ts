// Both search boxes can shrink independently of the viewport. Keep the full
// list in the accessible name and hint even when only the short search prompt fits.
export function searchPlaceholder(input: HTMLInputElement | null, width: number, full: string, short: string): string {
	if (!input || !width) return full;
	const style = getComputedStyle(input);
	const ruler = document.createElement('canvas').getContext('2d');
	if (!ruler) return short;
	ruler.font = `${style.fontWeight} ${style.fontSize} ${style.fontFamily}`;
	const room = width - parseFloat(style.paddingLeft) - parseFloat(style.paddingRight);
	for (const text of [full, short]) {
		if (Math.ceil(ruler.measureText(text).width) <= room) return text;
	}
	return '';
}
