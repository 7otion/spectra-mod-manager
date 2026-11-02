import type { MessageKey } from '@/lib/i18n/message-key';

import { TOTAL_WAR } from './total-war/saves/total-war-saves-store.svelte';

export type GameUi = {
	sortHintKey: MessageKey;
	sortReasonKey: MessageKey;
	schemaHintKey: MessageKey;
	schemaSetupKey: MessageKey;
	hasV1Import: boolean;
};

const DEFAULT_GAME_UI: GameUi = {
	sortHintKey: 'loadOrder.sort.hint',
	sortReasonKey: 'loadOrder.sort.reasonOrder',
	schemaHintKey: 'settings.recordConflicts.description',
	schemaSetupKey: 'schemaSetup.description',
	hasV1Import: false,
};

const GAME_UI: Record<string, GameUi> = {
	[TOTAL_WAR]: {
		sortHintKey: 'loadOrder.sort.totalWar.hint',
		sortReasonKey: 'loadOrder.sort.totalWar.reason',
		schemaHintKey: 'settings.recordConflicts.totalWar.description',
		schemaSetupKey: 'schemaSetup.totalWar.description',
		hasV1Import: true,
	},
};

export function gameUiFor(family: string | undefined): GameUi {
	return (family && GAME_UI[family]) || DEFAULT_GAME_UI;
}
