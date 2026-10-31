import { invoke } from '@tauri-apps/api/core';
import { writeText } from '@tauri-apps/plugin-clipboard-manager';
import { createCn } from 'cn/config';
import { toast } from 'svelte-sonner';

import { t } from '@/lib/i18n';
import type { MessageKey } from '@/lib/i18n/message-key';

export const cn = createCn({
	extend: {
		theme: {
			spacing: [
				'titlebar',
				'rail',
				'sidebar',
				'row-compact',
				'row-regular',
				'row-large',
				'row-sep',
				'thumb-compact',
				'thumb-regular',
				'thumb-large',
				'thumb-huge',
			],
			radius: ['shell', 'window'],
		},
		classGroups: {
			'font-size': [{ text: ['3xs', '2xs', 'md', 'title'] }],
			shadow: [{ shadow: ['pop', 'modal', 'card'] }],
			'bg-image': [{ bg: ['fade-black'] }],
		},
	},
});

// eslint-disable-next-line @typescript-eslint/no-explicit-any
export type WithoutChild<T> = T extends { child?: any } ? Omit<T, 'child'> : T;
// eslint-disable-next-line @typescript-eslint/no-explicit-any
export type WithoutChildren<T> = T extends { children?: any }
	? Omit<T, 'children'>
	: T;
export type WithoutChildrenOrChild<T> = WithoutChildren<WithoutChild<T>>;
export type WithElementRef<T, U extends HTMLElement = HTMLElement> = T & {
	ref?: U | null;
};

export type NameKind = 'tag' | 'profile' | 'group' | 'mod' | 'separator';

export function nameError(
	kind: NameKind,
	name: string,
	isTaken: boolean
): MessageKey | null {
	if (!name.trim()) return `names.${kind}.empty`;
	if (isTaken) return `names.${kind}.taken`;
	return null;
}

export function isNameTaken<T>(
	items: readonly T[],
	nameOf: (item: T) => string,
	name: string,
	except?: T
): boolean {
	const wanted = name.trim().toLowerCase();
	return items.some(
		(item) => item !== except && nameOf(item).toLowerCase() === wanted
	);
}

export function copyName(
	name: string,
	isTaken: (name: string) => boolean
): string {
	let copy = t('common.copyName', { name });
	for (let number = 2; isTaken(copy); number++)
		copy = t('common.copyNameNumbered', { name, number });
	return copy;
}

export async function copyToClipboard(
	text: string,
	message: string
): Promise<void> {
	await writeText(text);
	toast.success(message);
}

const REFUSED_ARGUMENT = /^invalid args `[^`]*` for command `[^`]*`: /;
export function toastError(error: unknown): void {
	const message = error instanceof Error ? error.message : String(error);
	toast.error(t('common.error'), {
		description: message.replace(REFUSED_ARGUMENT, ''),
	});
	logError(error);
}

export function logError(error: unknown): void {
	console.error(error);
	const message =
		error instanceof Error ? (error.stack ?? String(error)) : String(error);
	void invoke('log_frontend_error', { message }).catch(console.error);
}
