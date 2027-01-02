// The exhibition stands on rules that the app's page owns (routes/+page.svelte:
// the dark room's colours, the shared ghost button, the reset and the body).
// They stay there. The build of the exhibition's own page takes these rules out
// of that file, so there is no second copy to keep.
import { parseCss } from 'svelte/compiler';

export const PAGE_RULES = [
	':global(:root)',
	":global(.exhibit-dark), :global(html[data-theme='dark'])",
	':global(.ghost-btn)',
	':global(.ghost-btn.has-icon)',
	':global(.ghost-btn:hover:not(:disabled))',
	':global(.ghost-btn:disabled)',
	':global(*, *::before, *::after)',
	':global(button:focus-visible), :global(summary:focus-visible), :global(a:focus-visible), :global([tabindex="0"]:focus-visible)',
	':global(html), :global(body)',
	':global(::-webkit-scrollbar)',
	':global(::-webkit-scrollbar-track)',
	':global(::-webkit-scrollbar-thumb)',
	":global(html[data-tooltips='off'] .tooltip-bubble)"
];

/** `:global(x)` is Svelte's; a plain stylesheet says `x`. */
function plain(selector: string) {
	let out = '', at = 0;
	for (;;) {
		const start = selector.indexOf(':global(', at);
		if (start < 0) return out + selector.slice(at);
		let depth = 1, end = start + ':global('.length;
		for (; depth; end++) depth += selector[end] === '(' ? 1 : selector[end] === ')' ? -1 : 0;
		out += selector.slice(at, start) + selector.slice(start + ':global('.length, end - 1);
		at = end;
	}
}

/** Throws when a rule is no longer in the page once, so the build stops rather
 * than drawing the room without it. */
export function pageStyles(page: string, wanted: readonly string[] = PAGE_RULES): string {
	const style = /\n<style>([\s\S]*?)\n<\/style>/.exec(page)?.[1];
	if (style === undefined) throw Error('page style not found');
	const found = new Map<string, string[]>();
	for (const node of parseCss(style).children) {
		if (node.type !== 'Rule') continue;
		const selector = style.slice(node.prelude.start, node.prelude.end).replace(/\s+/g, ' ').trim();
		if (!wanted.includes(selector)) continue;
		found.set(selector, [...(found.get(selector) ?? []), `${plain(selector)} ${style.slice(node.block.start, node.block.end)}`]);
	}
	return wanted.map(selector => {
		const rules = found.get(selector);
		if (rules?.length !== 1) throw Error(`page rule ${rules ? 'repeated' : 'missing'}: ${selector}`);
		return rules[0];
	}).join('\n');
}
