import type { SettingsDefaults } from '../../settings-defaults.ts';
import { normalizeBatchLineBreaks, codePointCount } from './batch-lines.ts';
import { numberedBatchLines, type NumberedLine } from './resume.ts';

type Limits = NonNullable<SettingsDefaults['limits']['web_batch']>;
export type BatchTextFile = {
	filename: string;
	encoding: 'UTF-8' | 'Shift_JIS' | null;
	prompt: string;
	characters: number;
	lines: NumberedLine[];
};

export function needsFileBatchConfirmation(file: BatchTextFile, limit: number | undefined): boolean {
	return limit !== undefined && file.lines.length > limit;
}

export class BatchTextFileError extends Error {
	readonly code: 'type' | 'encoding' | 'empty' | 'bytes' | 'characters' | 'line' | 'works';
	readonly actual: number;
	readonly limit: number;
	readonly line?: number;

	constructor(code: BatchTextFileError['code'], actual = 0, limit = 0, line?: number) {
		super(code);
		this.code = code;
		this.actual = actual;
		this.limit = limit;
		this.line = line;
	}
}

export async function readBatchTextFile(
	file: File, limits: Limits, paintable: (text: string) => boolean,
): Promise<BatchTextFile> {
	if (!/\.txt$/i.test(file.name)) throw new BatchTextFileError('type');
	if (file.size > limits.file_bytes) throw new BatchTextFileError('bytes', file.size, limits.file_bytes);
	const bytes = new Uint8Array(await file.arrayBuffer());
	let encoding: BatchTextFile['encoding'] = 'UTF-8';
	let decoded: string;
	try {
		decoded = new TextDecoder('utf-8', { fatal: true }).decode(bytes);
	} catch {
		if (bytes[0] === 0xef && bytes[1] === 0xbb && bytes[2] === 0xbf) throw new BatchTextFileError('encoding');
		encoding = 'Shift_JIS';
		try {
			decoded = new TextDecoder('shift_jis', { fatal: true }).decode(bytes);
		} catch {
			throw new BatchTextFileError('encoding');
		}
	}
	const prompt = normalizeBatchLineBreaks(decoded);
	const characters = codePointCount(prompt);
	if (characters > limits.file_text) throw new BatchTextFileError('characters', characters, limits.file_text);
	for (const [index, text] of prompt.split('\n').entries()) {
		const actual = codePointCount(text);
		if (actual > limits.file_line) throw new BatchTextFileError('line', actual, limits.file_line, index + 1);
	}
	const lines = numberedBatchLines(prompt, paintable);
	if (!lines.length) throw new BatchTextFileError('empty');
	if (lines.length > limits.file_works) throw new BatchTextFileError('works', lines.length, limits.file_works);
	return { filename: file.name, encoding, prompt, characters, lines };
}
