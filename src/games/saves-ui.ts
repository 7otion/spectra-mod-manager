import type { Component } from 'svelte';

import Saves from '@/pages/saves/saves.svelte';
import SavesSidebar from '@/shell/sidebar/saves-sidebar.svelte';

import TotalWarSaves from './total-war/saves/total-war-saves.svelte';
import TotalWarSavesSidebar from './total-war/saves/total-war-saves-sidebar.svelte';
import { TOTAL_WAR } from './total-war/saves/total-war-saves-store.svelte';

export type SavesUi = {
	page: Component;
	sidebar: Component;
};

const DEFAULT_SAVES_UI: SavesUi = { page: Saves, sidebar: SavesSidebar };

const SAVES_UI: Record<string, SavesUi> = {
	[TOTAL_WAR]: { page: TotalWarSaves, sidebar: TotalWarSavesSidebar },
};

export function savesUiFor(family: string | undefined): SavesUi {
	return (family && SAVES_UI[family]) || DEFAULT_SAVES_UI;
}
