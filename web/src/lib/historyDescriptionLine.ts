/** What a folded Library description shows: the characters up to the first line
 * break, and whether anything other than blank lines follows it. */
export function descriptionFirstLine(text: string): { firstLine: string; hasMoreLines: boolean } {
	const lineBreak = text.search(/\r?\n/);
	if (lineBreak < 0) return { firstLine: text, hasMoreLines: false };
	return { firstLine: text.slice(0, lineBreak), hasMoreLines: text.slice(lineBreak).trim() !== '' };
}
