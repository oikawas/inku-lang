/** Match Server's _inject_svg_desc, including Python's whitespace handling. */
export function injectSvgDesc(svg: string, description: string): string {
	const cleaned = description
		.replace(/[\x00-\x08\x0b\x0c\x0e-\x1f\ufffe\uffff]/g, '')
		.replace(/^[\x09-\x0d\x1c-\x20\u0085\u00a0\u1680\u2000-\u200a\u2028\u2029\u202f\u205f\u3000]+|[\x09-\x0d\x1c-\x20\u0085\u00a0\u1680\u2000-\u200a\u2028\u2029\u202f\u205f\u3000]+$/g, '');
	if (!cleaned) return svg;
	const escaped = cleaned.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;');
	const desc = `<desc>${escaped}</desc>`;
	const existing = /<desc(?![\p{L}\p{N}_])[^>]*>[\s\S]*?<\/desc>/iu;
	if (existing.test(svg)) return svg.replace(existing, () => desc);
	return svg.replace(/<svg(?![\p{L}\p{N}_])[^>]*>/iu, (tag) => tag + desc);
}
