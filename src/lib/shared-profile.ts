import type { ModSource } from '@/lib/models';

export const SHARED_PROFILE_FORMAT = 'spectra-profile';
export const SHARED_PROFILE_VERSION = 1;
export const SHARED_PROFILE_EXTENSION = 'spectra.json';

export type SharedMod = {
	kind: 'mod';
	source: ModSource;
	source_ref: string;
	game_ref: string | null;
	title: string;
	custom_title: string | null;
	tags: string[];
	nexus_mod_id: number | null;
	nexus_file_id: number | null;
	page_url: string | null;
	enabled: boolean;
};

export type SharedSeparator = {
	kind: 'separator';
	title: string;
	background_color: string | null;
	text_color: string | null;
	collapsed: boolean;
};

export type SharedGroupEntry = SharedMod | SharedSeparator;

export type SharedGroup = {
	kind: 'group';
	name: string;
	color: string | null;
	collapsed: boolean;
	entries: SharedGroupEntry[];
};

export type SharedEntry = SharedMod | SharedSeparator | SharedGroup;

export type SharedProfile = {
	format: typeof SHARED_PROFILE_FORMAT;
	version: typeof SHARED_PROFILE_VERSION;
	game_id: number;
	name: string;
	entries: SharedEntry[];
};
