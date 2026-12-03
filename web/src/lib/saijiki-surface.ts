// The displayed example follows the instruction language, not the UI language.

import type { ResolvedInstructionLang } from './instructionLang';

/** One preview: examples in both languages and the drawing they share. */
export type PreviewEntry = {
	example: string;
	exampleEn: string;
	svg: string;
};

/**
 * Select the example in the language used by the instructions.
 *
 * They do not follow the same language. The effect explains the word to the
 * person looking at it, so it is in the UI language. The example is a fragment
 * of DDL -- `太い線を引く` against `a thick line` -- so it is in the language
 * the DDL is in, which need not be the UI language: the DDL editor offers
 * English words to a Japanese UI whenever the DDL itself is English.
 */
export function localizePreview(
	entry: Pick<PreviewEntry, 'example' | 'exampleEn'>,
	langs: { uiLang: ResolvedInstructionLang; wordLang: ResolvedInstructionLang }
): { example: string } {
	return {
		example: langs.wordLang === 'ja' ? entry.example : entry.exampleEn
	};
}

