// The user help (docs/help, built into static/help by `npm run help`): the address of the Web
// page in the display language. Pages exist in Japanese and English; any other display language
// opens the English one. The rail's Help button and the About window open it in a new tab.
export const HELP_LANGS = ['ja', 'en'] as const;

export function helpUrl(lang: string): string {
	const page = (HELP_LANGS as readonly string[]).includes(lang) ? lang : 'en';
	return `/help/${page}/web.html`;
}
