import type { ModProblem } from '@/lib/models';
import { LanguageStore } from '@/lib/store';

import type { MessageKey } from './message-key';
import type { MessagePart, MessageValues } from './messages';

let languageStore: LanguageStore | null = null;

function language(): LanguageStore {
	return (languageStore ??= LanguageStore.get());
}

export function t(key: MessageKey, values?: MessageValues): string {
	return language().t(key, values);
}

export function problemText(problem: ModProblem): string {
	return t(`problems.${problem}`);
}

export function messageParts(
	key: MessageKey,
	values?: MessageValues
): MessagePart[] {
	return language().parts(key, values);
}

export function formatSize(bytes: number): string {
	return language().formatSize(bytes);
}

export function formatDate(date: Date, pattern?: string): string {
	return language().formatDate(date, pattern);
}

export function timeAgo(date: Date): string {
	return language().timeAgo(date);
}

export function formatWhen(date: Date): string {
	return language().formatWhen(date);
}
