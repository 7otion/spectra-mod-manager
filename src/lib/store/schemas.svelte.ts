import { Store } from '@7otion-tauri/orm';
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { untrack } from 'svelte';
import { toast } from 'svelte-sonner';

import { t } from '@/lib/i18n';
import { toastError, unixNow } from '@/lib/utils';

import { GamesStore } from './games.svelte';
import { LibraryScanStore } from './library';
import { UiStateStore, type UiStateField } from './ui-state.svelte';

export type InstalledSchema = {
	etag: string | null;
	downloaded_at: number;
	size_bytes: number;
};

export type SchemaStatus = {
	supported: boolean;
	installed: InstalledSchema | null;
};

export type SchemaDownloadProgress = { received: number; total: number };

const CHECK_EVERY_MS = 24 * 60 * 60 * 1000;

export class SchemasStore extends Store {
	readonly #gamesStore = GamesStore.get();
	readonly #uiStateStore = UiStateStore.get();

	#statusAppId = $state<number | null>(null);
	status = $state.raw<SchemaStatus | null>(null);
	isInstalling = $state(false);
	isChecking = $state(false);
	downloadProgress = $state.raw<SchemaDownloadProgress | null>(null);

	readonly game = $derived(this.#gamesStore.current);
	readonly isReady = $derived(
		this.game !== null && this.#statusAppId === this.game.app_id
	);
	readonly isSupported = $derived(this.status?.supported ?? false);
	readonly installed = $derived(this.status?.installed ?? null);
	readonly downloadPercent = $derived(
		this.downloadProgress?.total
			? (this.downloadProgress.received / this.downloadProgress.total) *
					100
			: 0
	);
	readonly hasUpdate = $derived(
		this.game !== null &&
			this.installed !== null &&
			this.#uiStateStore.get(SchemasStore.updateField(this.game.app_id))
	);
	readonly shouldOffer = $derived(
		this.isReady &&
			this.isSupported &&
			this.installed === null &&
			this.game?.row?.schema_offered_at === null
	);

	constructor() {
		super();
		$effect(() => {
			const game = this.#gamesStore.current;
			if (!game) return;
			untrack(() => void this.refresh(game.app_id));
		});
		$effect(() => {
			if (
				!this.isReady ||
				!this.installed ||
				!this.#uiStateStore.isLoaded
			)
				return;
			untrack(() => void this.checkUpdate());
		});
	}

	async refresh(appId = this.game?.app_id): Promise<void> {
		if (appId === undefined) return;
		let status: SchemaStatus | null = null;
		try {
			status = await invoke<SchemaStatus>('schema_status', {
				app_id: appId,
			});
		} catch (error) {
			toastError(error);
		}
		if (this.#gamesStore.current?.app_id !== appId) return;
		this.status = status;
		this.#statusAppId = appId;
	}

	async install(): Promise<boolean> {
		const game = this.game;
		if (!game || this.isInstalling) return false;
		this.isInstalling = true;
		const unlisten = await listen<SchemaDownloadProgress>(
			'schema-download-progress',
			(event) => (this.downloadProgress = event.payload)
		);
		try {
			const installed = await invoke<InstalledSchema>('install_schema', {
				app_id: game.app_id,
			});
			await this.#uiStateStore.set(
				SchemasStore.updateField(game.app_id),
				false
			);
			if (this.game?.app_id !== game.app_id) return false;
			this.status = { supported: true, installed };
			await this.markOffered();
			void LibraryScanStore.get().scan();
			return true;
		} finally {
			unlisten();
			this.isInstalling = false;
			this.downloadProgress = null;
		}
	}

	async remove(): Promise<void> {
		const game = this.game;
		if (!game) return;
		await invoke('remove_schema', { app_id: game.app_id });
		await this.#uiStateStore.set(
			SchemasStore.updateField(game.app_id),
			false
		);
		await this.refresh(game.app_id);
		if (this.game?.app_id === game.app_id)
			void LibraryScanStore.get().scan();
	}

	async checkUpdate(force = false): Promise<void> {
		const game = this.game;
		if (!game || !this.installed || this.isChecking || this.isInstalling)
			return;
		const checkedAt = SchemasStore.checkedAtField(game.app_id);
		const now = Date.now();
		if (!force && now - this.#uiStateStore.get(checkedAt) < CHECK_EVERY_MS)
			return;
		this.isChecking = true;
		try {
			const hasUpdate = await invoke<boolean>('check_schema_update', {
				app_id: game.app_id,
			});
			await this.#uiStateStore.set(checkedAt, now);
			await this.#uiStateStore.set(
				SchemasStore.updateField(game.app_id),
				hasUpdate
			);
			if (hasUpdate && (await this.install()))
				toast.success(t('schemaSetup.updated'));
		} catch (error) {
			console.debug('Schema update check failed', error);
		} finally {
			this.isChecking = false;
		}
	}

	async markOffered(): Promise<void> {
		const row = this.game?.row;
		if (!row || row.schema_offered_at !== null) return;
		await row.update({ schema_offered_at: unixNow() });
	}

	private static checkedAtField(appId: number): UiStateField<number> {
		return {
			key: `schemas.checked_at.${appId}`,
			initial: 0,
			is: (value): value is number => typeof value === 'number',
		};
	}

	private static updateField(appId: number): UiStateField<boolean> {
		return {
			key: `schemas.update_available.${appId}`,
			initial: false,
			is: (value): value is boolean => typeof value === 'boolean',
		};
	}
}
