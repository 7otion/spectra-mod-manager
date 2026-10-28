import { ConnectionStore, Model, type Transaction } from '@7otion-tauri/orm';
import { invoke } from '@tauri-apps/api/core';
import { untrack } from 'svelte';

import { listenWhileAlive } from '@/lib/listen.svelte';
import { Mod, ModDependency, type DependencyRow } from '@/lib/models';
import { parseWorkshopId } from '@/lib/steam-links';
import {
	GamesStore,
	LibraryStore,
	SettingsStore,
	UiStateStore,
} from '@/lib/store';
import { UiStateField } from '@/lib/ui-state-field';
import { logError } from '@/lib/utils';

type NexusAccount = {
	user_name: string;
	is_premium: boolean;
};

export type KeyAdoption = 'connected' | 'rejected' | 'unreachable';

export type NexusModDetails = {
	name: string;
	summary: string | null;
	description: string | null;
	version: string | null;
	created_timestamp: number;
	updated_timestamp: number;
	author: string | null;
	uploaded_by: string | null;
	picture_url: string | null;
	tags: string[];
	requirements: NexusRequirement[];
};

export type NexusRequirement = {
	mod_id: number;
	game_id: number;
	mod_name: string;
	external: boolean;
	url: string;
	notes: string;
};

type CheckedMod = {
	mod: Mod;
	details: NexusModDetails;
};

const CHECK_EVERY_MS = 24 * 60 * 60 * 1000;

export class NexusStore extends ConnectionStore {
	readonly #gamesStore = GamesStore.get();
	readonly #libraryStore = LibraryStore.get();
	readonly #settingsStore = SettingsStore.get();
	readonly #uiStateStore = UiStateStore.get();

	#attempt = 0;
	#isKeyChecked = false;
	isChecking = $state(false);
	isConnecting = $state(false);
	ssoUrl = $state<string | null>(null);

	readonly userName = $derived(
		this.#settingsStore.current?.nexus_user_name ?? null
	);
	readonly isConnected = $derived(this.userName !== null);

	constructor() {
		super();
		listenWhileAlive<string>('nexus-sso-url', (url) => (this.ssoUrl = url));
		$effect(() => {
			if (this.#isKeyChecked || !this.isConnected) return;
			this.#isKeyChecked = true;
			untrack(() => void this.forgetIfKeyMissing());
		});
		$effect(() => {
			if (
				!this.isConnected ||
				!this.#gamesStore.current ||
				!this.#libraryStore.list.length ||
				!this.#uiStateStore.isLoaded
			)
				return;
			untrack(() => void this.checkUpdates());
		});
	}

	async checkUpdates(force = false): Promise<void> {
		const game = this.#gamesStore.current!;
		if (!this.isConnected || this.isChecking) return;
		const now = Date.now();
		const field = NexusStore.checkedAtField(game.app_id);
		if (!force && now - this.#uiStateStore.get(field) < CHECK_EVERY_MS)
			return;
		this.isChecking = true;
		try {
			const library = await this.#libraryStore.settledList();
			if (this.#gamesStore.currentId !== game.app_id) return;
			const mods = library.filter(
				(mod) =>
					mod.source === 'nexus' &&
					mod.nexus_mod_id !== null &&
					!mod.isMissing
			);
			const checked: CheckedMod[] = [];
			for (const mod of mods) {
				try {
					const details = await this.modDetails(
						game.nexus_domain,
						mod.nexus_mod_id!
					);
					if (details) checked.push({ mod, details });
				} catch (error) {
					logError(error);
				}
			}
			for (const { mod, details } of checked) {
				const isNewer =
					details.version !== null && details.version !== mod.version;
				mod.fill({
					remote_version: isNewer ? details.version : null,
					remote_updated_at: isNewer
						? details.updated_timestamp
						: mod.seen_updated_at,
				});
			}
			await Model.database.transaction(async (tx) => {
				await Mod.updateMany(
					checked.map(({ mod }) => mod),
					tx
				);
				await NexusStore.saveRequirements(checked, tx);
			});
			await this.#uiStateStore.set(field, now);
		} finally {
			this.isChecking = false;
		}
	}

	async applyRequirements(mod: Mod, details: NexusModDetails): Promise<void> {
		await Model.database.transaction((tx) =>
			NexusStore.saveRequirements([{ mod, details }], tx)
		);
	}

	async modDetails(
		domain: string,
		modId: number
	): Promise<NexusModDetails | null> {
		if (!this.isConnected) return null;
		return invoke<NexusModDetails>('nexus_mod_details', {
			domain,
			mod_id: modId,
		});
	}

	async connect(): Promise<boolean> {
		const attempt = ++this.#attempt;
		this.isConnecting = true;
		this.ssoUrl = null;
		try {
			const account = await invoke<NexusAccount>('connect_nexus');
			if (attempt !== this.#attempt) {
				await invoke('disconnect_nexus');
				return false;
			}
			await invoke('set_nxm_handler', { enabled: true });
			await this.#settingsStore.current!.update({
				nexus_user_name: account.user_name,
			});
			return true;
		} finally {
			if (attempt === this.#attempt) {
				this.isConnecting = false;
				this.ssoUrl = null;
			}
		}
	}

	async adopt(apiKey: string): Promise<KeyAdoption> {
		let account: NexusAccount | null;
		try {
			account = await invoke<NexusAccount | null>('adopt_nexus_key', {
				api_key: apiKey,
			});
		} catch (error) {
			logError(error);
			return 'unreachable';
		}
		if (!account) return 'rejected';
		await invoke('set_nxm_handler', { enabled: true });
		await this.#settingsStore.current!.update({
			nexus_user_name: account.user_name,
		});
		return 'connected';
	}

	cancel(): void {
		this.#attempt++;
		this.isConnecting = false;
		this.ssoUrl = null;
	}

	async disconnect(): Promise<void> {
		await invoke('disconnect_nexus');
		await invoke('set_nxm_handler', { enabled: false });
		await this.#settingsStore.current!.update({ nexus_user_name: null });
	}

	private async forgetIfKeyMissing(): Promise<void> {
		try {
			if (await invoke<boolean>('has_nexus_key')) return;
		} catch (error) {
			logError(error);
			return;
		}
		await invoke('set_nxm_handler', { enabled: false });
		await this.#settingsStore.current!.update({ nexus_user_name: null });
	}

	private static checkedAtField(appId: number): UiStateField<number> {
		return UiStateField.number(`nexus.checked_at.${appId}`, 0);
	}

	private static async saveRequirements(
		checked: readonly CheckedMod[],
		tx: Transaction
	): Promise<void> {
		if (!checked.length) return;
		const previous = await ModDependency.query()
			.whereIn(
				'mod_id',
				checked.map(({ mod }) => mod.id)
			)
			.whereIn('origin', ['steam', 'nexus'])
			.toArray(tx);
		await ModDependency.reconcile(
			previous,
			checked.flatMap(({ mod, details }) =>
				details.requirements.flatMap((requirement) =>
					NexusStore.dependencyOf(mod, requirement)
				)
			),
			tx
		);
	}

	private static dependencyOf(
		mod: Mod,
		requirement: NexusRequirement
	): DependencyRow[] {
		const base = {
			mod_id: mod.id,
			required_title: requirement.mod_name,
			optional: false,
			notes: requirement.notes.trim() || null,
		};
		if (!requirement.external)
			return [
				{
					...base,
					required_ref: String(requirement.mod_id),
					origin: 'nexus',
				},
			];
		const workshopId = parseWorkshopId(requirement.url);
		if (workshopId)
			return [{ ...base, required_ref: workshopId, origin: 'steam' }];
		if (!requirement.url) return [];
		return [{ ...base, required_ref: requirement.url, origin: 'nexus' }];
	}
}
