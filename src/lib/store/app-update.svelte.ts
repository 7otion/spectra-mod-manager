import { Store } from '@7otion-tauri/orm';
import { check, type Update } from '@tauri-apps/plugin-updater';
import { untrack } from 'svelte';

import { t } from '@/lib/i18n';
import { UiStateStore } from '@/lib/store';
import { UiStateField } from '@/lib/ui-state-field';
import { logError } from '@/lib/utils';
import { unixNow } from '@/lib/values';

const CHECK_INTERVAL_SECONDS = 3 * 60 * 60;

export class AppUpdateStore extends Store {
	private static readonly checkedAtField = UiStateField.number(
		'app.update_checked_at',
		0
	);

	readonly #uiStateStore = UiStateStore.get();

	update = $state.raw<Update | null>(null);
	isChecking = $state(false);
	isCheckedThisRun = $state(false);
	isInstalling = $state(false);

	readonly changelog = $derived(AppUpdateStore.changelogOf(this.update));

	constructor() {
		super();
		$effect(() => {
			if (!this.#uiStateStore.isLoaded) return;
			const checkedAt = untrack(() =>
				this.#uiStateStore.get(AppUpdateStore.checkedAtField)
			);
			if (unixNow() - checkedAt < CHECK_INTERVAL_SECONDS) return;
			untrack(() => void this.check().catch(logError));
		});
	}

	async check(): Promise<void> {
		this.isChecking = true;
		try {
			this.update = await check();
			this.isCheckedThisRun = true;
			await this.#uiStateStore.set(
				AppUpdateStore.checkedAtField,
				unixNow()
			);
		} finally {
			this.isChecking = false;
		}
	}

	async install(): Promise<void> {
		this.isInstalling = true;
		try {
			const update = await check();
			this.update = update;
			if (!update) return;
			await update.downloadAndInstall();
		} catch (error) {
			throw new Error(
				t('app.update.failed', {
					reason: AppUpdateStore.reasonOf(error),
				}),
				{ cause: error }
			);
		} finally {
			this.isInstalling = false;
		}
	}

	private static reasonOf(error: unknown): string {
		return String(error)
			.trim()
			.replace(/^`(.*)`$/s, '$1');
	}

	private static changelogOf(update: Update | null): string[] {
		const changelog = update?.rawJson.changelog;
		if (!Array.isArray(changelog)) return [];
		return changelog.filter(
			(item): item is string =>
				typeof item === 'string' && item.trim() !== ''
		);
	}
}
